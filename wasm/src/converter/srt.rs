use super::blocks::subtitle_blocks;
use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_timing_line;

pub(crate) fn parse_srt(normalized: &str) -> ParsedSubtitles {
    let mut parsed = ParsedSubtitles::default();

    for block in subtitle_blocks(normalized) {
        let start_line = block.start_line;
        let block_lines = block.lines;
        let Some(timing_index) = block_lines.iter().position(|line| line.contains("-->")) else {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The block starting at line {start_line} was skipped because it has no timing line."),
            );
            continue;
        };

        let timing_line = block_lines[timing_index];
        let Some((start_ms, end_ms, has_extra_settings)) = parse_timing_line(timing_line) else {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The block starting at line {start_line} was skipped because its timestamps could not be parsed."),
            );
            continue;
        };

        if end_ms <= start_ms {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The block starting at line {start_line} was skipped because its end time is not after its start time."),
            );
            continue;
        }

        if has_extra_settings {
            parsed.positioning_metadata += 1;
        }

        let mut text_lines: Vec<&str> = Vec::new();
        let identifier = match timing_index {
            0 => None,
            1 => clean_identifier(block_lines[0], &mut parsed.warnings, start_line),
            _ => {
                push_warning(
                    &mut parsed.warnings,
                    format!(
                        "The block starting at line {start_line} had extra text before its timing line; that text was kept inside the cue."
                    ),
                );
                text_lines.extend_from_slice(&block_lines[..timing_index - 1]);
                clean_identifier(block_lines[timing_index - 1], &mut parsed.warnings, start_line)
            }
        };

        text_lines.extend_from_slice(&block_lines[timing_index + 1..]);
        let raw_text = text_lines.join("\n").trim_matches('\n').to_string();
        if raw_text.trim().is_empty() {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The block starting at line {start_line} was skipped because it has no caption text."),
            );
            continue;
        }

        parsed.cues.push(Cue {
            identifier,
            start_ms,
            end_ms,
            text: raw_text,
            ..Cue::default()
        });
    }

    parsed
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
