use serde::Serialize;
use std::collections::HashSet;

pub(crate) const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_TIMESTAMP_MS: u64 = 36_000_000_000_000_000 - 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cue {
    pub identifier: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionSuccess {
    pub ok: bool,
    pub input_format: &'static str,
    pub output_format: &'static str,
    pub output: String,
    pub cue_count: usize,
    pub skipped_blocks: usize,
    pub warning_count: usize,
    pub warnings: Vec<String>,
    pub dropped_features: Vec<String>,
    pub duration_ms: u64,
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
