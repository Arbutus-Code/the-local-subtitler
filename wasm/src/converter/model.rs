use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(crate) const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_TIMESTAMP_MS: u64 = 36_000_000_000_000_000 - 1;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cue {
    pub identifier: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
    /// Canonical lightweight cue markup. The parsers preserve only text, line
    /// breaks, and simple HTML-like b/i/u tags; serializers translate or drop
    /// that markup according to the target format's capabilities.
    pub text: String,
    /// Canonical speaker identity translated across formats that support it.
    pub speaker: Option<String>,
    /// Canonical horizontal alignment: start, center, or end.
    pub alignment: Option<String>,
    /// Raw WebVTT cue settings preserved for same-format output.
    pub vtt_settings: Option<String>,
    pub ass_layer: Option<String>,
    pub ass_style: Option<String>,
    pub ass_margin_l: Option<String>,
    pub ass_margin_r: Option<String>,
    pub ass_margin_v: Option<String>,
    pub ass_effect: Option<String>,
    pub ttml_style: Option<String>,
    pub ttml_region: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct ParsedSubtitles {
    pub cues: Vec<Cue>,
    pub warnings: Vec<String>,
    pub skipped_blocks: usize,
    pub positioning_metadata: usize,
    pub cue_settings: usize,
    pub metadata_blocks: usize,
    pub advanced_formatting: usize,
    pub style_definitions: usize,
    pub document: DocumentData,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentData {
    pub format: Option<String>,
    pub vtt_header: Option<String>,
    #[serde(default)]
    pub vtt_metadata_blocks: Vec<String>,
    pub ass_script_info: Option<String>,
    pub ass_styles: Option<String>,
    pub ttml_root_open: Option<String>,
    pub ttml_head: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CueData {
    pub identifier: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub speaker: Option<String>,
    pub alignment: Option<String>,
    pub vtt_settings: Option<String>,
    pub ass_layer: Option<String>,
    pub ass_style: Option<String>,
    pub ass_margin_l: Option<String>,
    pub ass_margin_r: Option<String>,
    pub ass_margin_v: Option<String>,
    pub ass_effect: Option<String>,
    pub ttml_style: Option<String>,
    pub ttml_region: Option<String>,
}

impl From<&Cue> for CueData {
    fn from(cue: &Cue) -> Self {
        Self {
            identifier: cue.identifier.clone(),
            start_ms: cue.start_ms,
            end_ms: cue.end_ms,
            text: cue.text.clone(),
            speaker: cue.speaker.clone(),
            alignment: cue.alignment.clone(),
            vtt_settings: cue.vtt_settings.clone(),
            ass_layer: cue.ass_layer.clone(),
            ass_style: cue.ass_style.clone(),
            ass_margin_l: cue.ass_margin_l.clone(),
            ass_margin_r: cue.ass_margin_r.clone(),
            ass_margin_v: cue.ass_margin_v.clone(),
            ass_effect: cue.ass_effect.clone(),
            ttml_style: cue.ttml_style.clone(),
            ttml_region: cue.ttml_region.clone(),
        }
    }
}

impl From<CueData> for Cue {
    fn from(cue: CueData) -> Self {
        Self {
            identifier: cue.identifier,
            start_ms: cue.start_ms,
            end_ms: cue.end_ms,
            text: cue.text,
            speaker: cue.speaker,
            alignment: cue.alignment,
            vtt_settings: cue.vtt_settings,
            ass_layer: cue.ass_layer,
            ass_style: cue.ass_style,
            ass_margin_l: cue.ass_margin_l,
            ass_margin_r: cue.ass_margin_r,
            ass_margin_v: cue.ass_margin_v,
            ass_effect: cue.ass_effect,
            ttml_style: cue.ttml_style,
            ttml_region: cue.ttml_region,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionSuccess {
    pub ok: bool,
    pub input_format: &'static str,
    pub output_format: &'static str,
    pub output: String,
    pub cues: Vec<CueData>,
    pub cue_count: usize,
    pub skipped_blocks: usize,
    pub warning_count: usize,
    pub warnings: Vec<String>,
    pub dropped_features: Vec<String>,
    pub duration_ms: u64,
    pub document: DocumentData,
}

#[derive(Default)]
pub(crate) struct SanitizeStats {
    pub stripped_tags: usize,
    pub converted_breaks: usize,
    pub repaired_tags: usize,
}

pub(crate) fn validate_input_size(input: &str) -> Result<(), String> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "The input is larger than the {} MiB local conversion limit.",
            MAX_INPUT_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

pub(crate) fn push_warning(warnings: &mut Vec<String>, warning: String) {
    const MAX_WARNINGS: usize = 24;
    if warnings.len() < MAX_WARNINGS {
        warnings.push(warning);
    } else if warnings.len() == MAX_WARNINGS {
        warnings
            .push("Additional warnings were suppressed to keep this report readable.".to_string());
    }
}

pub(crate) fn normalize_cue_order(cues: &mut [Cue], warnings: &mut Vec<String>) {
    let input_was_out_of_order = cues
        .windows(2)
        .any(|pair| pair[0].start_ms > pair[1].start_ms);

    if input_was_out_of_order {
        cues.sort_by_key(|cue| cue.start_ms);
        push_warning(
            warnings,
            "Cue order was normalized by start time because the input was not ordered.".to_string(),
        );
    }

    if cues
        .windows(2)
        .any(|pair| pair[0].end_ms > pair[1].start_ms)
    {
        push_warning(
            warnings,
            "Some cues overlap; their original timing was preserved.".to_string(),
        );
    }
}

pub(crate) fn enforce_unique_identifiers(cues: &mut [Cue], warnings: &mut Vec<String>) {
    let mut seen = HashSet::new();
    let mut dropped = 0usize;

    for cue in cues {
        let duplicate = cue
            .identifier
            .as_ref()
            .is_some_and(|identifier| !seen.insert(identifier.clone()));
        if duplicate {
            cue.identifier = None;
            dropped += 1;
        }
    }

    if dropped > 0 {
        push_warning(
            warnings,
            format!(
                "Duplicate cue identifiers were dropped after their first use ({} identifier{}).",
                dropped,
                if dropped == 1 { "" } else { "s" }
            ),
        );
    }
}

pub(crate) fn apply_time_shift(cues: &mut Vec<Cue>, warnings: &mut Vec<String>, shift_ms: i64) {
    if shift_ms == 0 || cues.is_empty() {
        return;
    }

    if shift_ms > 0 {
        let shift = shift_ms as u64;
        let mut overflowed = 0usize;
        for cue in cues.iter_mut() {
            match (cue.start_ms.checked_add(shift), cue.end_ms.checked_add(shift)) {
                (Some(start), Some(end)) if start <= MAX_TIMESTAMP_MS && end <= MAX_TIMESTAMP_MS => {
                    cue.start_ms = start;
                    cue.end_ms = end;
                }
                _ => {
                    overflowed += 1;
                    cue.start_ms = 0;
                    cue.end_ms = 0;
                }
            }
        }
        if overflowed > 0 {
            cues.retain(|cue| cue.end_ms <= MAX_TIMESTAMP_MS && cue.end_ms > cue.start_ms);
            push_warning(
                warnings,
                format!("{} cue{} could not be shifted forward without exceeding the timestamp limit and were dropped.", overflowed, if overflowed == 1 { "" } else { "s" }),
            );
        }
        return;
    }

    let shift = shift_ms.unsigned_abs();
    let original_len = cues.len();
    let mut clamped = 0usize;
    for cue in cues.iter_mut() {
        if cue.end_ms <= shift {
            cue.start_ms = 0;
            cue.end_ms = 0;
        } else {
            if cue.start_ms < shift {
                cue.start_ms = 0;
                clamped += 1;
            } else {
                cue.start_ms -= shift;
            }
            cue.end_ms -= shift;
        }
    }
    cues.retain(|cue| cue.end_ms > cue.start_ms);
    let dropped = original_len - cues.len();
    if dropped > 0 {
        push_warning(
            warnings,
            format!("{} cue{} moved entirely before zero and were dropped.", dropped, if dropped == 1 { "" } else { "s" }),
        );
    }
    if clamped > 0 {
        push_warning(
            warnings,
            format!("{} cue{} crossed zero and start at 00:00:00.000 instead.", clamped, if clamped == 1 { "" } else { "s" }),
        );
    }
}

pub(crate) fn duration_ms(cues: &[Cue]) -> u64 {
    cues.iter()
        .map(|cue| cue.end_ms)
        .max()
        .unwrap_or_default()
        .saturating_sub(
            cues.iter()
                .map(|cue| cue.start_ms)
                .min()
                .unwrap_or_default(),
        )
}
