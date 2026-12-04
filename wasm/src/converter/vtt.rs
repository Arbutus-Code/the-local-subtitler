use super::blocks::subtitle_blocks;
use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_timestamp;

pub(crate) fn parse_vtt(normalized: &str) -> ParsedSubtitles {
    let mut parsed = ParsedSubtitles::default();
    let mut blocks = subtitle_blocks(normalized);
    if blocks
        .first()
        .and_then(|block| block.lines.first())
        .is_some_and(|line| is_webvtt_header(line))
    {
        let header = blocks.remove(0);
        parsed.document.vtt_header = Some(header.lines.join("\n"));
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
            parsed.document.vtt_metadata_blocks.push(block_lines.join("\n"));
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

        let Some((start_ms, end_ms, vtt_settings)) = parse_vtt_timing_line(block_lines[timing_index]) else {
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
        if vtt_settings.is_some() {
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

        let (speaker, text) = extract_vtt_voice(&raw_text);
        parsed.cues.push(Cue {
            identifier,
            start_ms,
            end_ms,
            text,
            speaker,
            alignment: vtt_settings.as_deref().and_then(parse_vtt_alignment),
            vtt_settings,
            ..Cue::default()
        });
    }

    parsed
}

fn parse_vtt_timing_line(line: &str) -> Option<(u64, u64, Option<String>)> {
    let (start_raw, remainder) = line.split_once("-->")?;
    let remainder = remainder.trim_start_matches(|character| matches!(character, ' ' | '\t' | '\x0c'));
    let end_length = remainder
        .find(|character: char| matches!(character, ' ' | '\t' | '\x0c'))
        .unwrap_or(remainder.len());
    if end_length == 0 {
        return None;
    }
    let end_raw = &remainder[..end_length];
    let settings = remainder[end_length..]
        .trim_matches(|character| matches!(character, ' ' | '\t' | '\x0c'));
    let start_ms = parse_timestamp(start_raw)?;
    let end_ms = parse_timestamp(end_raw)?;
    Some((start_ms, end_ms, (!settings.is_empty()).then(|| settings.to_string())))
}

fn parse_vtt_alignment(settings: &str) -> Option<String> {
    settings.split_whitespace().find_map(|setting| {
        setting.strip_prefix("align:").and_then(|value| match value {
            "start" | "left" => Some("start".to_string()),
            "center" | "middle" => Some("center".to_string()),
            "end" | "right" => Some("end".to_string()),
            _ => None,
        })
    })
}

fn extract_vtt_voice(text: &str) -> (Option<String>, String) {
    let trimmed = text.trim_start();
    if !trimmed.to_ascii_lowercase().starts_with("<v") {
        return (None, text.to_string());
    }
    let Some(open_end) = trimmed.find('>') else {
        return (None, text.to_string());
    };
    if open_end > 160 || !trimmed[open_end + 1..].trim_end().ends_with("</v>") {
        return (None, text.to_string());
    }
    let annotation_raw = trimmed[2..open_end].trim();
    let annotation = annotation_raw
        .split_once(char::is_whitespace)
        .map(|(_, speaker)| speaker.trim())
        .unwrap_or(annotation_raw)
        .trim_matches(|character| matches!(character, '<' | '>' | '&'));
    let inner_start = open_end + 1;
    let inner_end = trimmed.len().saturating_sub(4);
    let inner = trimmed[inner_start..inner_end].trim_end_matches("</v>").trim_matches('\n');
    if inner.trim().is_empty() {
        return (None, text.to_string());
    }
    ((!annotation.is_empty()).then(|| annotation.to_string()), inner.to_string())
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
