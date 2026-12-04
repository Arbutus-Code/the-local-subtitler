mod ass;
mod blocks;
mod format;
mod model;
mod sbv;
mod serialize;
mod srt;
mod text;
mod timestamps;
mod ttml;
mod vtt;

use ass::parse_ass;
use blocks::normalize_input;
pub(crate) use format::detect_format;
use format::{DetectionResult, SubtitleFormat};
use model::{
    apply_time_shift, Cue, CueData, duration_ms, enforce_unique_identifiers, normalize_cue_order, push_warning,
    validate_input_size, ConversionSuccess, DocumentData, MAX_TIMESTAMP_MS,
};
use sbv::parse_sbv;
use serialize::serialize_target_with_document;
use srt::parse_srt;
use ttml::parse_ttml;
use vtt::parse_vtt;


pub fn repair_subtitles(
    input: &str,
    input_format_name: &str,
    filename_hint: &str,
) -> Result<ConversionSuccess, String> {
    let concrete = if input_format_name.eq_ignore_ascii_case("auto") {
        detect_format(input, non_empty(filename_hint))
            .format
            .and_then(SubtitleFormat::parse)
            .ok_or_else(|| {
                "The source format could not be identified confidently. Choose it manually before repairing.".to_string()
            })?
    } else {
        SubtitleFormat::parse(input_format_name)
            .ok_or_else(|| format!("Unsupported source format '{input_format_name}'."))?
    };
    convert_subtitles(input, concrete.as_str(), concrete.as_str(), 0, filename_hint)
}


pub fn repair_timing_subtitles(
    input: &str,
    input_format_name: &str,
    filename_hint: &str,
) -> Result<ConversionSuccess, String> {
    let concrete = if input_format_name.eq_ignore_ascii_case("auto") {
        detect_format(input, non_empty(filename_hint))
            .format
            .and_then(SubtitleFormat::parse)
            .ok_or_else(|| "Choose the source format manually before repairing timing.".to_string())?
    } else {
        SubtitleFormat::parse(input_format_name)
            .ok_or_else(|| format!("Unsupported source format '{input_format_name}'."))?
    };
    let mut result = convert_subtitles(input, concrete.as_str(), concrete.as_str(), 0, filename_hint)?;
    let mut cues: Vec<Cue> = result.cues.iter().cloned().map(Cue::from).collect();
    let original = cues.len();
    let mut overlaps_fixed = 0usize;
    for index in 0..cues.len().saturating_sub(1) {
        if cues[index].end_ms > cues[index + 1].start_ms {
            cues[index].end_ms = cues[index + 1].start_ms;
            overlaps_fixed += 1;
        }
    }
    cues.retain(|cue| cue.end_ms > cue.start_ms);
    let zeroed = original - cues.len();
    if overlaps_fixed > 0 || zeroed > 0 {
        result.output = serialize_target_with_document(&cues, concrete, Some(&result.document)).output;
        result.cues = cues.iter().map(CueData::from).collect();
        result.cue_count = cues.len();
        result.duration_ms = duration_ms(&cues);
        result.warnings.push(format!(
            "Timing repair trimmed {} overlapping cue{}{}.",
            overlaps_fixed,
            if overlaps_fixed == 1 { "" } else { "s" },
            if zeroed > 0 { format!(" and removed {zeroed} cue{} left without duration", if zeroed == 1 { "" } else { "s" }) } else { String::new() }
        ));
        result.warning_count = result.warnings.len();
    }
    Ok(result)
}

pub fn convert_subtitles(
    input: &str,
    input_format_name: &str,
    output_format_name: &str,
    time_shift_ms: i64,
    filename_hint: &str,
) -> Result<ConversionSuccess, String> {
    validate_input_size(input)?;
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err("The input is empty. Paste subtitle cues or choose a subtitle file.".to_string());
    }

    let input_format = if input_format_name.eq_ignore_ascii_case("auto") {
        let detection = detect_format(&normalized, non_empty(filename_hint));
        detection.format.and_then(SubtitleFormat::parse).ok_or_else(|| {
            "The source format could not be identified confidently. Choose it manually before converting.".to_string()
        })?
    } else {
        SubtitleFormat::parse(input_format_name).ok_or_else(|| {
            format!("Unsupported source format '{input_format_name}'.")
        })?
    };
    let output_format = SubtitleFormat::parse(output_format_name).ok_or_else(|| {
        format!("Unsupported target format '{output_format_name}'.")
    })?;

    let mut parsed = match input_format {
        SubtitleFormat::Srt => parse_srt(&normalized),
        SubtitleFormat::Vtt => parse_vtt(&normalized),
        SubtitleFormat::Sbv => parse_sbv(&normalized),
        SubtitleFormat::Ttml => parse_ttml(&normalized),
        SubtitleFormat::Ass | SubtitleFormat::Ssa => parse_ass(&normalized),
    };

    if parsed.cues.is_empty() {
        return Err(no_valid_cues_error(input_format));
    }

    parsed.document.format = Some(input_format.as_str().to_string());
    let mut warnings = std::mem::take(&mut parsed.warnings);
    normalize_cue_order(&mut parsed.cues, &mut warnings);
    enforce_unique_identifiers(&mut parsed.cues, &mut warnings);
    apply_time_shift(&mut parsed.cues, &mut warnings, time_shift_ms);
    if parsed.cues.is_empty() {
        return Err("Every cue moved before zero after the time shift. Use a smaller negative shift.".to_string());
    }

    let serialization = serialize_target_with_document(&parsed.cues, output_format, Some(&parsed.document));
    let sanitize_stats = serialization.sanitize_stats;
    if sanitize_stats.repaired_tags > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Unbalanced or overlapping markup was normalized ({} tag{}).",
                sanitize_stats.repaired_tags,
                if sanitize_stats.repaired_tags == 1 { "" } else { "s" }
            ),
        );
    }

    let mut dropped_features = Vec::new();
    if parsed.positioning_metadata > 0 {
        dropped_features.push(match input_format {
            SubtitleFormat::Srt => "SRT cue positioning metadata".to_string(),
            _ => "Source cue positioning metadata".to_string(),
        });
    }
    let untranslated_vtt_settings = parsed.cues.iter().filter(|cue| {
        cue.vtt_settings.as_deref().is_some_and(|settings| {
            settings.split_whitespace().any(|setting| !setting.starts_with("align:"))
        })
    }).count();
    if untranslated_vtt_settings > 0 && output_format != SubtitleFormat::Vtt {
        dropped_features.push(format!(
            "WebVTT cue settings such as line, position, and size ({} cue{})",
            untranslated_vtt_settings,
            if untranslated_vtt_settings == 1 { "" } else { "s" }
        ));
    }
    if parsed.metadata_blocks > 0 && output_format != SubtitleFormat::Vtt {
        dropped_features.push(format!(
            "WebVTT metadata blocks ({} block{})",
            parsed.metadata_blocks,
            if parsed.metadata_blocks == 1 { "" } else { "s" }
        ));
    }
    if parsed.style_definitions > 0 && input_format != output_format {
        let label = match input_format {
            SubtitleFormat::Ass | SubtitleFormat::Ssa => "ASS/SSA styling definitions",
            SubtitleFormat::Ttml => "TTML style definitions",
            _ => "Source style definitions",
        };
        dropped_features.push(format!(
            "{} ({} section{})",
            label,
            parsed.style_definitions,
            if parsed.style_definitions == 1 { "" } else { "s" }
        ));
    }
    if parsed.advanced_formatting > 0 {
        dropped_features.push(match input_format {
            SubtitleFormat::Ass | SubtitleFormat::Ssa => format!(
                "ASS/SSA styling, positioning, effects, or drawing commands ({} occurrence{})",
                parsed.advanced_formatting,
                if parsed.advanced_formatting == 1 { "" } else { "s" }
            ),
            SubtitleFormat::Ttml => format!(
                "TTML styling or layout metadata beyond bold, italic, and underline ({} occurrence{})",
                parsed.advanced_formatting,
                if parsed.advanced_formatting == 1 { "" } else { "s" }
            ),
            _ => format!(
                "Source formatting metadata ({} occurrence{})",
                parsed.advanced_formatting,
                if parsed.advanced_formatting == 1 { "" } else { "s" }
            ),
        });
    }

    let speaker_count = parsed.cues.iter().filter(|cue| cue.speaker.is_some()).count();
    if speaker_count > 0 && matches!(output_format, SubtitleFormat::Srt | SubtitleFormat::Sbv) {
        dropped_features.push(format!(
            "Speaker identity ({} cue{})",
            speaker_count,
            if speaker_count == 1 { "" } else { "s" }
        ));
    }
    let alignment_count = parsed.cues.iter().filter(|cue| cue.alignment.is_some()).count();
    if alignment_count > 0 && matches!(output_format, SubtitleFormat::Srt | SubtitleFormat::Sbv) {
        dropped_features.push(format!(
            "Cue alignment metadata ({} cue{})",
            alignment_count,
            if alignment_count == 1 { "" } else { "s" }
        ));
    }

    let identifier_count = parsed.cues.iter().filter(|cue| cue.identifier.is_some()).count();
    if identifier_count > 0 && !output_format.supports_identifiers() {
        dropped_features.push(format!(
            "Cue identifiers ({} identifier{})",
            identifier_count,
            if identifier_count == 1 { "" } else { "s" }
        ));
    }

    if sanitize_stats.stripped_tags > 0 {
        let label = match output_format {
            SubtitleFormat::Vtt => "Unsupported HTML styling tags",
            SubtitleFormat::Srt if input_format == SubtitleFormat::Vtt => "WebVTT-only markup tags",
            SubtitleFormat::Srt => "Unsupported markup tags",
            SubtitleFormat::Sbv => "Markup tags not represented in SBV plain text",
            SubtitleFormat::Ttml => "Markup not represented in TTML output",
            SubtitleFormat::Ass | SubtitleFormat::Ssa => "Markup not represented in ASS/SSA output",
        };
        dropped_features.push(format!(
            "{} ({} tag{})",
            label,
            sanitize_stats.stripped_tags,
            if sanitize_stats.stripped_tags == 1 { "" } else { "s" }
        ));
    }
    if sanitize_stats.converted_breaks > 0 {
        dropped_features.push(format!(
            "HTML line-break tags converted to line breaks ({})",
            sanitize_stats.converted_breaks
        ));
    }
    if serialization.rounded_to_centiseconds > 0 {
        dropped_features.push(format!(
            "Millisecond precision rounded to ASS/SSA centiseconds ({} cue{})",
            serialization.rounded_to_centiseconds,
            if serialization.rounded_to_centiseconds == 1 { "" } else { "s" }
        ));
    }

    let warning_count = warnings.len();
    Ok(ConversionSuccess {
        ok: true,
        input_format: input_format.as_str(),
        output_format: output_format.as_str(),
        output: serialization.output,
        cues: parsed.cues.iter().map(CueData::from).collect(),
        cue_count: parsed.cues.len(),
        skipped_blocks: parsed.skipped_blocks,
        warning_count,
        warnings,
        dropped_features,
        duration_ms: duration_ms(&parsed.cues),
        document: parsed.document.clone(),
    })
}


pub fn serialize_cues_with_document_json(
    cues_json: &str,
    output_format_name: &str,
    document_json: Option<&str>,
) -> Result<String, String> {
    let output_format = SubtitleFormat::parse(output_format_name)
        .ok_or_else(|| format!("Unsupported target format '{output_format_name}'."))?;
    let raw: serde_json::Value = serde_json::from_str(cues_json)
        .map_err(|_| "The cue editor produced invalid cue data.".to_string())?;
    let rows = raw.as_array().filter(|rows| !rows.is_empty())
        .ok_or_else(|| "There are no cues to serialize.".to_string())?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        let identifier = row.get("identifier").and_then(|value| value.as_str()).map(str::to_string);
        let start_ms = row.get("startMs").and_then(|value| value.as_u64());
        let end_ms = row.get("endMs").and_then(|value| value.as_u64());
        let text = row.get("text").and_then(|value| value.as_str());
        let (Some(start_ms), Some(end_ms), Some(text)) = (start_ms, end_ms, text) else {
            return Err("The cue editor produced invalid cue data.".to_string());
        };
        let optional_string = |name: &str| row.get(name).and_then(|value| value.as_str()).map(str::to_string);
        data.push(CueData {
            identifier,
            start_ms,
            end_ms,
            text: text.to_string(),
            speaker: optional_string("speaker"),
            alignment: optional_string("alignment"),
            vtt_settings: optional_string("vttSettings"),
            ass_layer: optional_string("assLayer"),
            ass_style: optional_string("assStyle"),
            ass_margin_l: optional_string("assMarginL"),
            ass_margin_r: optional_string("assMarginR"),
            ass_margin_v: optional_string("assMarginV"),
            ass_effect: optional_string("assEffect"),
            ttml_style: optional_string("ttmlStyle"),
            ttml_region: optional_string("ttmlRegion"),
        });
    }
    let cues: Vec<Cue> = data.into_iter().map(Cue::from).collect();
    if cues.iter().any(|cue| cue.end_ms <= cue.start_ms || cue.end_ms > MAX_TIMESTAMP_MS) {
        return Err("Every cue must end after it starts.".to_string());
    }
    let document = document_json
        .map(|json| serde_json::from_str::<DocumentData>(json)
            .map_err(|_| "The cue editor produced invalid document metadata.".to_string()))
        .transpose()?;
    Ok(serialize_target_with_document(&cues, output_format, document.as_ref()).output)
}

pub fn detect_subtitle_format(input: &str, filename_hint: &str) -> DetectionResult {
    detect_format(input, non_empty(filename_hint))
}

pub fn convert(input: &str) -> Result<ConversionSuccess, String> {
    convert_subtitles(input, "srt", "vtt", 0, "")
}

pub fn convert_vtt_to_srt(input: &str) -> Result<ConversionSuccess, String> {
    convert_subtitles(input, "vtt", "srt", 0, "")
}

fn non_empty(value: &str) -> Option<&str> {
    (!value.trim().is_empty()).then_some(value)
}

fn no_valid_cues_error(format: SubtitleFormat) -> String {
    match format {
        SubtitleFormat::Srt => "No valid SRT cues were found. Expected blocks like: 00:00:01,000 --> 00:00:03,000 followed by caption text.".to_string(),
        SubtitleFormat::Vtt => "No valid WebVTT cues were found. Expected WEBVTT followed by timestamped cue blocks.".to_string(),
        SubtitleFormat::Sbv => "No valid SBV cues were found. Expected lines like: 0:00:01.000,0:00:03.000 followed by caption text.".to_string(),
        SubtitleFormat::Ttml => "No valid TTML cues were found. Expected timed <p begin=\"…\" end=\"…\"> elements.".to_string(),
        SubtitleFormat::Ass => "No valid ASS Dialogue cues were found.".to_string(),
        SubtitleFormat::Ssa => "No valid SSA Dialogue cues were found.".to_string(),
    }
}

#[cfg(test)]
mod tests;
