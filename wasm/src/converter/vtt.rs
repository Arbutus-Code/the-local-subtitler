use super::blocks::{normalize_input, subtitle_blocks};
use super::model::{
    duration_ms, normalize_cue_order, push_warning, validate_input_size, ConversionSuccess, Cue,
    SanitizeStats,
};
use super::serialize::serialize_srt;
use super::text::sanitize_srt_text;
use super::timestamps::parse_timing_line;

pub fn convert_vtt_to_srt(input: &str) -> Result<ConversionSuccess, String> {
    validate_input_size(input)?;
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err("The input is empty. Paste WebVTT cues or choose a .vtt file.".to_string());
    }

    let mut warnings = Vec::new();
    let mut blocks = subtitle_blocks(&normalized);
    if blocks
        .first()
        .and_then(|block| block.lines.first())
        .is_some_and(|line| is_webvtt_header(line))
    {
        blocks.remove(0);
    } else {
        push_warning(
            &mut warnings,
            "The WEBVTT header was missing or malformed; the input was treated as cue data."
                .to_string(),
        );
    }

    let mut cues = Vec::new();
    let mut skipped_blocks = 0usize;
    let mut saw_settings = false;
    let mut skipped_metadata = 0usize;
    let mut sanitize_stats = SanitizeStats::default();

    for block in blocks {
        let start_line = block.start_line;
        let block_lines = block.lines;
        if is_metadata_block(&block_lines) {
            skipped_metadata += 1;
            continue;
        }

        let Some(timing_index) = block_lines.iter().position(|line| line.contains("-->")) else {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because it has no timing line."),
            );
            continue;
        };

        let Some((start_ms, end_ms, has_settings)) = parse_timing_line(block_lines[timing_index])
        else {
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
        saw_settings |= has_settings;

        if timing_index > 1 {
            push_warning(
                &mut warnings,
                format!(
                    "The block starting at line {start_line} had extra lines before its timing line; those lines were ignored."
                ),
            );
        }

        let raw_text = block_lines[timing_index + 1..]
            .join("\n")
            .trim_matches('\n')
            .to_string();
        if raw_text.trim().is_empty() {
            skipped_blocks += 1;
            push_warning(
                &mut warnings,
                format!("The block starting at line {start_line} was skipped because it has no caption text."),
            );
            continue;
        }

        cues.push(Cue {
            identifier: None,
            start_ms,
            end_ms,
            text: sanitize_srt_text(&raw_text, &mut sanitize_stats),
        });
    }

    if cues.is_empty() {
        return Err(
            "No valid WebVTT cues were found. Expected WEBVTT followed by timestamped cue blocks."
                .to_string(),
        );
    }

    normalize_cue_order(&mut cues, &mut warnings);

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
    if saw_settings {
        dropped_features
            .push("WebVTT cue settings such as line, position, size, and align".to_string());
    }
    if skipped_metadata > 0 {
        dropped_features.push(format!(
            "WebVTT metadata blocks ({} block{})",
            skipped_metadata,
            if skipped_metadata == 1 { "" } else { "s" }
        ));
    }
    if sanitize_stats.stripped_tags > 0 {
        dropped_features.push(format!(
            "WebVTT-only markup tags ({} tag{})",
            sanitize_stats.stripped_tags,
            if sanitize_stats.stripped_tags == 1 {
                ""
            } else {
                "s"
            }
        ));
    }

    let warning_count = warnings.len();

    Ok(ConversionSuccess {
        ok: true,
        input_format: "vtt",
        output_format: "srt",
        output: serialize_srt(&cues),
        cue_count: cues.len(),
        skipped_blocks,
        warning_count,
        warnings,
        dropped_features,
        duration_ms: duration_ms(&cues),
    })
}

fn is_webvtt_header(line: &str) -> bool {
    let line = line.trim_start();
    line == "WEBVTT"
        || line
            .strip_prefix("WEBVTT")
            .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('\t'))
}

fn is_metadata_block(lines: &[&str]) -> bool {
    let Some(first_line) = lines.first() else {
        return false;
    };
    let first_line = first_line.trim_start();
    let has_arrow = lines.iter().any(|line| line.contains("-->"));

    !has_arrow
        && (starts_keyword(first_line, "NOTE")
            || is_keyword_line(first_line, "STYLE")
            || is_keyword_line(first_line, "REGION"))
}

fn starts_keyword(line: &str, keyword: &str) -> bool {
    line.starts_with(keyword)
        && line[keyword.len()..]
            .chars()
            .next()
            .is_none_or(|character| matches!(character, ' ' | '\t'))
}

fn is_keyword_line(line: &str, keyword: &str) -> bool {
    line.starts_with(keyword)
        && line[keyword.len()..]
            .trim_matches(|character| matches!(character, ' ' | '\t' | '\x0c'))
            .is_empty()
}
