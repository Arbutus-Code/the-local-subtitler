use super::blocks::{normalize_input, subtitle_blocks};
use super::model::{
    duration_ms, enforce_unique_identifiers, normalize_cue_order, push_warning,
    validate_input_size, ConversionSuccess, Cue, SanitizeStats,
};
use super::serialize::serialize_vtt;
use super::text::sanitize_vtt_text;
use super::timestamps::parse_timing_line;

pub fn convert_srt_to_vtt(input: &str) -> Result<ConversionSuccess, String> {
    validate_input_size(input)?;
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err("The input is empty. Paste SRT cues or choose an .srt file.".to_string());
    }

    let mut warnings = Vec::new();
    let mut cues = Vec::new();
    let mut skipped_blocks = 0usize;
    let mut saw_positioning = false;
    let mut sanitize_stats = SanitizeStats::default();

    for block in subtitle_blocks(&normalized) {
        let start_line = block.start_line;
        let block_lines = block.lines;
        let Some(timing_index) = block_lines.iter().position(|line| line.contains("-->")) else {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because it has no timing line."),
            );
            continue;
        };

        let timing_line = block_lines[timing_index];
        let Some((start_ms, end_ms, has_extra_settings)) = parse_timing_line(timing_line) else {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because its timestamps could not be parsed."),
            );
            continue;
        };

        if end_ms <= start_ms {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because its end time is not after its start time."),
            );
            continue;
        }

        if has_extra_settings && !saw_positioning {
            saw_positioning = true;
            push_warning(
                &mut warnings,
                "SRT positioning metadata after one or more end timestamps was dropped."
                    .to_string(),
            );
        }

        let mut text_lines: Vec<&str> = Vec::new();
        let identifier = match timing_index {
            0 => None,
            1 => clean_identifier(block_lines[0], &mut warnings, start_line),
            _ => {
                push_warning(
                    &mut warnings,
                    format!(
                        "The block starting at line {start_line} had extra text before its timing line; that text was kept inside the cue."
                    ),
                );
                text_lines.extend_from_slice(&block_lines[..timing_index - 1]);
                clean_identifier(block_lines[timing_index - 1], &mut warnings, start_line)
            }
        };

        text_lines.extend_from_slice(&block_lines[timing_index + 1..]);
        let raw_text = text_lines.join("\n").trim_matches('\n').to_string();
        if raw_text.trim().is_empty() {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because it has no caption text."),
            );
            continue;
        }

        cues.push(Cue {
            identifier,
            start_ms,
            end_ms,
            text: sanitize_vtt_text(&raw_text, &mut sanitize_stats),
        });
    }

    if cues.is_empty() {
        return Err(
            "No valid SRT cues were found. Expected blocks like: 00:00:01,000 --> 00:00:03,000 followed by caption text."
                .to_string(),
        );
    }

    normalize_cue_order(&mut cues, &mut warnings);
    enforce_unique_identifiers(&mut cues, &mut warnings);

    if sanitize_stats.repaired_tags > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Unbalanced or overlapping markup was normalized ({} tag{}).",
                sanitize_stats.repaired_tags,
                if sanitize_stats.repaired_tags == 1 {
                    ""
                } else {
                    "s"
                }
            ),
        );
    }

    let mut dropped_features = Vec::new();
    if saw_positioning {
        dropped_features.push("SRT cue positioning metadata".to_string());
    }
    if sanitize_stats.stripped_tags > 0 {
        dropped_features.push(format!(
            "Unsupported HTML styling tags ({} tag{})",
            sanitize_stats.stripped_tags,
            if sanitize_stats.stripped_tags == 1 {
                ""
            } else {
                "s"
            }
        ));
    }
    if sanitize_stats.converted_breaks > 0 {
        dropped_features.push(format!(
            "HTML line-break tags converted to line breaks ({})",
            sanitize_stats.converted_breaks
        ));
    }

    let warning_count = warnings.len();

    Ok(ConversionSuccess {
        ok: true,
        input_format: "srt",
        output_format: "vtt",
        output: serialize_vtt(&cues),
        cue_count: cues.len(),
        skipped_blocks,
        warning_count,
        warnings,
        dropped_features,
        duration_ms: duration_ms(&cues),
    })
}

fn clean_identifier(raw: &str, warnings: &mut Vec<String>, start_line: usize) -> Option<String> {
    let identifier = raw.trim();
    if identifier.is_empty() {
        return None;
    }
    if identifier.contains("-->") || identifier.contains('\n') {
        push_warning(
            warnings,
            format!("The block starting at line {start_line} had an invalid cue identifier; the identifier was dropped."),
        );
        return None;
    }
    Some(identifier.to_string())
}
