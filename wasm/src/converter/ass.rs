use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_ass_timestamp;

pub(crate) fn parse_ass(normalized: &str) -> ParsedSubtitles {
    let mut parsed = ParsedSubtitles::default();
    let (script_info, styles) = extract_ass_document_sections(normalized);
    parsed.document.ass_script_info = script_info;
    parsed.document.ass_styles = styles;
    let mut in_events = false;
    let mut fields = default_ass_fields();
    let mut saw_custom_format = false;
    let mut saw_style = false;

    for (index, raw_line) in normalized.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }

        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_events = trimmed.eq_ignore_ascii_case("[events]");
            continue;
        }
        if !in_events {
            if trimmed.to_ascii_lowercase().starts_with("style:") {
                saw_style = true;
            }
            continue;
        }

        let lower = trimmed.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("format:") {
            fields = value
                .split(',')
                .map(|field| field.trim().to_ascii_lowercase())
                .collect();
            saw_custom_format = true;
            continue;
        }
        if !lower.starts_with("dialogue:") {
            continue;
        }

        let payload = &trimmed["Dialogue:".len()..];
        let parts: Vec<&str> = if saw_custom_format {
            payload.splitn(fields.len(), ',').collect()
        } else {
            payload.splitn(default_ass_fields().len(), ',').collect()
        };
        if parts.len() < fields.len() {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The Dialogue event at line {line_number} was skipped because it has too few fields."),
            );
            continue;
        }

        let field_value = |wanted: &str| -> Option<&str> {
            fields
                .iter()
                .position(|field| field == wanted)
                .and_then(|position| parts.get(position))
                .map(|value| value.trim())
        };
        let Some(start_raw) = field_value("start") else {
            continue;
        };
        let Some(end_raw) = field_value("end") else {
            continue;
        };
        let Some(text) = field_value("text") else {
            continue;
        };
        let Some(start_ms) = parse_ass_timestamp(start_raw) else {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The Dialogue event at line {line_number} was skipped because its start time could not be parsed."),
            );
            continue;
        };
        let Some(end_ms) = parse_ass_timestamp(end_raw) else {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The Dialogue event at line {line_number} was skipped because its end time could not be parsed."),
            );
            continue;
        };
        if end_ms <= start_ms {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The Dialogue event at line {line_number} was skipped because its end time is not after its start time."),
            );
            continue;
        }

        let mut alignment = None;
        let canonical = canonicalize_ass_text(text, &mut parsed.advanced_formatting, &mut alignment);
        if canonical.trim().is_empty() {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The Dialogue event at line {line_number} was skipped because it has no visible caption text."),
            );
            continue;
        }
        let owned_field = |wanted: &str| field_value(wanted).filter(|value| !value.is_empty()).map(str::to_string);
        parsed.cues.push(Cue {
            identifier: None,
            start_ms,
            end_ms,
            text: canonical,
            speaker: owned_field("name"),
            alignment,
            ass_layer: owned_field("layer").or_else(|| owned_field("marked")),
            ass_style: owned_field("style"),
            ass_margin_l: owned_field("marginl"),
            ass_margin_r: owned_field("marginr"),
            ass_margin_v: owned_field("marginv"),
            ass_effect: owned_field("effect"),
            ..Cue::default()
        });
    }

    if saw_style {
        parsed.style_definitions += 1;
    }
    parsed
}


fn extract_ass_document_sections(input: &str) -> (Option<String>, Option<String>) {
    enum Section {
        ScriptInfo,
        Styles,
        Other,
    }

    let mut section = Section::Other;
    let mut script_info = Vec::new();
    let mut styles = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = if trimmed.eq_ignore_ascii_case("[script info]") {
                Section::ScriptInfo
            } else if trimmed.eq_ignore_ascii_case("[v4+ styles]") || trimmed.eq_ignore_ascii_case("[v4 styles]") {
                Section::Styles
            } else {
                Section::Other
            };
        }
        match section {
            Section::ScriptInfo => script_info.push(line),
            Section::Styles => styles.push(line),
            Section::Other => {}
        }
    }

    (
        (!script_info.is_empty()).then(|| script_info.join("\n").trim().to_string()),
        (!styles.is_empty()).then(|| styles.join("\n").trim().to_string()),
    )
}

fn default_ass_fields() -> Vec<String> {
    [
        "layer", "start", "end", "style", "name", "marginl", "marginr", "marginv", "effect",
        "text",
    ]
    .iter()
    .map(|field| field.to_string())
    .collect()
}

fn canonicalize_ass_text(text: &str, advanced_formatting: &mut usize, alignment: &mut Option<String>) -> String {
    let mut output = String::with_capacity(text.len());
    let mut open_tags: Vec<char> = Vec::new();
    let mut chars = text.chars().peekable();

    while let Some(character) = chars.next() {
        match character {
            '{' => {
                let mut block = String::new();
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == '}' {
                        closed = true;
                        break;
                    }
                    block.push(inner);
                }
                if !closed {
                    output.push('{');
                    output.push_str(&block);
                    continue;
                }
                apply_ass_override_block(&block, &mut output, &mut open_tags, advanced_formatting, alignment);
            }
            '\\' => {
                match chars.peek().copied() {
                    Some('N') => {
                        chars.next();
                        output.push('\n');
                    }
                    Some('n') => {
                        chars.next();
                        output.push('\n');
                    }
                    Some('h') => {
                        chars.next();
                        output.push(' ');
                    }
                    _ => output.push('\\'),
                }
            }
            _ => output.push(character),
        }
    }

    while let Some(tag) = open_tags.pop() {
        output.push_str("</");
        output.push(tag);
        output.push('>');
    }

    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn apply_ass_override_block(
    block: &str,
    output: &mut String,
    open_tags: &mut Vec<char>,
    advanced_formatting: &mut usize,
    alignment: &mut Option<String>,
) {
    if !block.starts_with('\\') {
        output.push('{');
        output.push_str(block);
        output.push('}');
        return;
    }

    for command in block.split('\\').filter(|command| !command.is_empty()) {
        let lower = command.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("an") {
            if let Ok(code) = value.trim().parse::<u8>() {
                *alignment = Some(match code {
                    1 | 4 | 7 => "start".to_string(),
                    2 | 5 | 8 => "center".to_string(),
                    3 | 6 | 9 => "end".to_string(),
                    _ => {
                        *advanced_formatting += 1;
                        continue;
                    }
                });
                continue;
            }
        }
        if lower.starts_with('i') {
            let value = lower[1..].trim_start_matches(|c: char| c.is_whitespace());
            if value.starts_with('1') || value.is_empty() {
                if !open_tags.contains(&'i') {
                    output.push_str("<i>");
                    open_tags.push('i');
                }
            } else if value.starts_with('0') {
                close_ass_tag('i', output, open_tags);
            } else {
                *advanced_formatting += 1;
            }
        } else if lower.starts_with('b') {
            let value = lower[1..].trim_start_matches(|c: char| c.is_whitespace());
            if value.starts_with('0') {
                close_ass_tag('b', output, open_tags);
            } else if value.is_empty() || value.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                if !open_tags.contains(&'b') {
                    output.push_str("<b>");
                    open_tags.push('b');
                }
            } else {
                *advanced_formatting += 1;
            }
        } else if lower.starts_with('u') {
            let value = lower[1..].trim_start_matches(|c: char| c.is_whitespace());
            if value.starts_with('1') || value.is_empty() {
                if !open_tags.contains(&'u') {
                    output.push_str("<u>");
                    open_tags.push('u');
                }
            } else if value.starts_with('0') {
                close_ass_tag('u', output, open_tags);
            } else {
                *advanced_formatting += 1;
            }
        } else {
            *advanced_formatting += 1;
        }
    }
}

fn close_ass_tag(tag: char, output: &mut String, open_tags: &mut Vec<char>) {
    let Some(position) = open_tags.iter().rposition(|open| *open == tag) else {
        return;
    };
    while open_tags.len() > position {
        if let Some(open) = open_tags.pop() {
            output.push_str("</");
            output.push(open);
            output.push('>');
        }
    }
}
