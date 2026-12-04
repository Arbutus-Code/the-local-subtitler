use super::blocks::subtitle_blocks;
use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_timing_line;

pub(crate) fn parse_vtt(normalized: &str) -> ParsedSubtitles {
    let mut parsed = ParsedSubtitles::default();
    let mut blocks = subtitle_blocks(normalized);
    if blocks
        .first()
        .and_then(|block| block.lines.first())
        .is_some_and(|line| is_webvtt_header(line))
    {
        blocks.remove(0);
    } else {
        push_warning(
            &mut parsed.warnings,
            "The WEBVTT header was missing or malformed; the input was treated as cue data."
                .to_string(),
        );
    }

    for block in blocks {
        let start_line = block.start_line;
        let block_lines = block.lines;
        if is_metadata_block(&block_lines) {
            parsed.metadata_blocks += 1;
            continue;
        }

        let Some(timing_index) = block_lines.iter().position(|line| line.contains("-->")) else {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The block starting at line {start_line} was skipped because it has no timing line."),
            );
            continue;
        };

        let Some((start_ms, end_ms, has_settings)) = parse_timing_line(block_lines[timing_index])
        else {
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
        if has_settings {
            parsed.cue_settings += 1;
        }

        if timing_index > 1 {
            push_warning(
                &mut parsed.warnings,
                format!(
                    "The block starting at line {start_line} had extra lines before its timing line; those lines were ignored."
                ),
            );
        }

        let identifier = if timing_index == 1 {
            let identifier = block_lines[0].trim();
            (!identifier.is_empty() && !identifier.contains("-->")).then(|| identifier.to_string())
        } else {
            None
        };

        let raw_text = block_lines[timing_index + 1..]
            .join("\n")
            .trim_matches('\n')
            .to_string();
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
        });
    }

    parsed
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
