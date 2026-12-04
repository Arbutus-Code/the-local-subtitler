use html_escape::decode_html_entities;

use super::model::SanitizeStats;
use super::timestamps::parse_timestamp;

pub(crate) fn sanitize_vtt_text(text: &str, stats: &mut SanitizeStats) -> String {
    let mut output = String::with_capacity(text.len());
    let mut open_tags: Vec<char> = Vec::new();
    let mut index = 0;

    while index < text.len() {
        let character = text[index..].chars().next().expect("index is within input");
        match character {
            '&' => {
                if let Some((entity_length, decoded)) = decoded_entity(&text[index..]) {
                    append_decoded_vtt_text(&decoded, &mut output);
                    index += entity_length;
                } else {
                    output.push_str("&amp;");
                    index += character.len_utf8();
                }
            }
            '<' => {
                let tail = &text[index + 1..];
                if let Some(relative_end) = tail.find('>') {
                    if relative_end <= 160 {
                        let raw_tag = &tail[..relative_end];
                        match classify_vtt_tag(raw_tag) {
                            VttTagAction::Start(tag) => {
                                output.push('<');
                                output.push(tag);
                                output.push('>');
                                open_tags.push(tag);
                            }
                            VttTagAction::End(tag) => {
                                close_vtt_tag(tag, &mut open_tags, &mut output, stats);
                            }
                            VttTagAction::Strip => {
                                stats.stripped_tags += 1;
                            }
                            VttTagAction::Newline => {
                                stats.converted_breaks += 1;
                                output.push('\n');
                            }
                            VttTagAction::Escape => {
                                append_escaped_vtt_tag(raw_tag, &mut output);
                            }
                        }
                        index += relative_end + 2;
                    } else {
                        output.push_str("&lt;");
                        index += character.len_utf8();
                    }
                } else {
                    output.push_str("&lt;");
                    index += character.len_utf8();
                }
            }
            _ => {
                append_vtt_character(character, &mut output);
                index += character.len_utf8();
            }
        }
    }

    while let Some(tag) = open_tags.pop() {
        output.push_str("</");
        output.push(tag);
        output.push('>');
        stats.repaired_tags += 1;
    }

    collapse_blank_lines(&output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VttTagAction {
    Start(char),
    End(char),
    Strip,
    Newline,
    Escape,
}

fn classify_vtt_tag(raw_tag: &str) -> VttTagAction {
    let Some((name, closing, self_closing)) = tag_parts(raw_tag) else {
        return VttTagAction::Escape;
    };

    if name == "br" {
        return if closing {
            VttTagAction::Strip
        } else {
            VttTagAction::Newline
        };
    }
    if self_closing {
        return VttTagAction::Strip;
    }

    let mapped = match name.as_str() {
        "b" | "strong" => Some('b'),
        "i" | "em" => Some('i'),
        "u" => Some('u'),
        _ => None,
    };
    if let Some(tag) = mapped {
        return if closing {
            VttTagAction::End(tag)
        } else {
            VttTagAction::Start(tag)
        };
    }

    match name.as_str() {
        "font" | "span" | "div" | "p" | "s" | "strike" | "c" | "v" | "lang" | "ruby" | "rt" => {
            VttTagAction::Strip
        }
        _ => VttTagAction::Escape,
    }
}

fn close_vtt_tag(
    tag: char,
    open_tags: &mut Vec<char>,
    output: &mut String,
    stats: &mut SanitizeStats,
) {
    let Some(position) = open_tags.iter().rposition(|open| *open == tag) else {
        stats.stripped_tags += 1;
        return;
    };

    while open_tags.len() > position {
        if let Some(open) = open_tags.pop() {
            output.push_str("</");
            output.push(open);
            output.push('>');
            if open != tag {
                stats.repaired_tags += 1;
            }
        }
    }
}

fn append_vtt_character(character: char, output: &mut String) {
    match character {
        '&' => output.push_str("&amp;"),
        '<' => output.push_str("&lt;"),
        '>' if output.ends_with("--") => output.push_str("&gt;"),
        _ => output.push(character),
    }
}

fn append_decoded_vtt_text(decoded: &str, output: &mut String) {
    for character in decoded.chars() {
        append_vtt_character(character, output);
    }
}

fn append_escaped_vtt_tag(raw_tag: &str, output: &mut String) {
    output.push_str("&lt;");
    for character in raw_tag.chars() {
        append_vtt_character(character, output);
    }
    output.push_str("&gt;");
}

pub(crate) fn sanitize_srt_text(text: &str, stats: &mut SanitizeStats) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;

    while index < text.len() {
        let character = text[index..].chars().next().expect("index is within input");
        match character {
            '&' => {
                if let Some((entity_length, decoded)) = decoded_entity(&text[index..]) {
                    output.push_str(&decoded);
                    index += entity_length;
                } else {
                    output.push('&');
                    index += character.len_utf8();
                }
            }
            '<' => {
                let tail = &text[index + 1..];
                if let Some(relative_end) = tail.find('>') {
                    let raw_tag = &tail[..relative_end];
                    match classify_srt_tag(raw_tag) {
                        SrtTagAction::Preserve(tag, closing) => {
                            output.push('<');
                            if closing {
                                output.push('/');
                            }
                            output.push(tag);
                            output.push('>');
                        }
                        SrtTagAction::Newline => {
                            stats.converted_breaks += 1;
                            output.push('\n');
                        }
                        SrtTagAction::Strip => {
                            stats.stripped_tags += 1;
                        }
                        SrtTagAction::Literal => {
                            output.push('<');
                            output.push_str(raw_tag);
                            output.push('>');
                        }
                    }
                    index += relative_end + 2;
                } else {
                    output.push('<');
                    index += character.len_utf8();
                }
            }
            _ => {
                output.push(character);
                index += character.len_utf8();
            }
        }
    }

    collapse_blank_lines(&output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SrtTagAction {
    Preserve(char, bool),
    Newline,
    Strip,
    Literal,
}

fn classify_srt_tag(raw_tag: &str) -> SrtTagAction {
    let trimmed = raw_tag.trim();
    if !trimmed.is_empty()
        && !trimmed.contains(char::is_whitespace)
        && parse_timestamp(trimmed).is_some()
    {
        return SrtTagAction::Strip;
    }

    let Some((name, closing, self_closing)) = tag_parts(raw_tag) else {
        return SrtTagAction::Literal;
    };

    if name == "br" {
        return if closing {
            SrtTagAction::Strip
        } else {
            SrtTagAction::Newline
        };
    }
    if self_closing {
        return SrtTagAction::Strip;
    }

    let mapped = match name.as_str() {
        "b" | "strong" => Some('b'),
        "i" | "em" => Some('i'),
        "u" => Some('u'),
        _ => None,
    };
    if let Some(tag) = mapped {
        return SrtTagAction::Preserve(tag, closing);
    }

    match name.as_str() {
        "font" | "span" | "div" | "p" | "s" | "strike" | "c" | "v" | "lang" | "ruby" | "rt" => {
            SrtTagAction::Strip
        }
        _ => SrtTagAction::Literal,
    }
}

fn tag_parts(raw_tag: &str) -> Option<(String, bool, bool)> {
    let trimmed = raw_tag.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
        return None;
    }

    let mut body = trimmed;
    let closing = body.starts_with('/');
    if closing {
        body = &body[1..];
    }
    body = body.trim_start();
    if body.is_empty() {
        return None;
    }

    let self_closing = body.ends_with('/');
    let name_end = body
        .find(|character: char| character.is_whitespace() || matches!(character, '/' | '.'))
        .unwrap_or(body.len());
    let name = body[..name_end].to_ascii_lowercase();
    if name.is_empty() {
        return None;
    }
    Some((name, closing, self_closing))
}

fn decoded_entity(text: &str) -> Option<(usize, String)> {
    if !text.starts_with('&') {
        return None;
    }
    let semicolon = text.find(';')?;
    if semicolon > 64 {
        return None;
    }
    let entity = &text[..=semicolon];
    let decoded = decode_html_entities(entity);
    if decoded == entity {
        return None;
    }
    Some((semicolon + 1, decoded.into_owned()))
}

fn collapse_blank_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn sanitize_plain_text(text: &str, stats: &mut SanitizeStats) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;

    while index < text.len() {
        let character = text[index..].chars().next().expect("index is within input");
        match character {
            '&' => {
                if let Some((entity_length, decoded)) = decoded_entity(&text[index..]) {
                    output.push_str(&decoded);
                    index += entity_length;
                } else {
                    output.push('&');
                    index += character.len_utf8();
                }
            }
            '<' => {
                let tail = &text[index + 1..];
                if let Some(relative_end) = tail.find('>') {
                    let raw_tag = &tail[..relative_end];
                    match classify_srt_tag(raw_tag) {
                        SrtTagAction::Preserve(_, _) => {
                            stats.stripped_tags += 1;
                        }
                        SrtTagAction::Newline => {
                            stats.converted_breaks += 1;
                            output.push('\n');
                        }
                        SrtTagAction::Strip => {
                            stats.stripped_tags += 1;
                        }
                        SrtTagAction::Literal => {
                            output.push('<');
                            output.push_str(raw_tag);
                            output.push('>');
                        }
                    }
                    index += relative_end + 2;
                } else {
                    output.push('<');
                    index += character.len_utf8();
                }
            }
            _ => {
                output.push(character);
                index += character.len_utf8();
            }
        }
    }

    collapse_blank_lines(&output)
}

pub(crate) fn canonical_to_ttml_fragment(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("<i>") {
            output.push_str("<span tts:fontStyle=\"italic\">");
            index += 3;
        } else if rest.starts_with("<b>") {
            output.push_str("<span tts:fontWeight=\"bold\">");
            index += 3;
        } else if rest.starts_with("<u>") {
            output.push_str("<span tts:textDecoration=\"underline\">");
            index += 3;
        } else if rest.starts_with("</i>") || rest.starts_with("</b>") || rest.starts_with("</u>") {
            output.push_str("</span>");
            index += 4;
        } else {
            let character = rest.chars().next().expect("index is within input");
            if character == '\n' {
                output.push_str("<br/>");
            } else {
                output.push(character);
            }
            index += character.len_utf8();
        }
    }
    output
}

pub(crate) fn canonical_to_ass_text(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("<i>") {
            output.push_str("{\\i1}");
            index += 3;
        } else if rest.starts_with("</i>") {
            output.push_str("{\\i0}");
            index += 4;
        } else if rest.starts_with("<b>") {
            output.push_str("{\\b1}");
            index += 3;
        } else if rest.starts_with("</b>") {
            output.push_str("{\\b0}");
            index += 4;
        } else if rest.starts_with("<u>") {
            output.push_str("{\\u1}");
            index += 3;
        } else if rest.starts_with("</u>") {
            output.push_str("{\\u0}");
            index += 4;
        } else {
            let character = rest.chars().next().expect("index is within input");
            match character {
                '\n' => output.push_str("\\N"),
                '{' | '}' => {}
                _ => output.push(character),
            }
            index += character.len_utf8();
        }
    }
    output
}
