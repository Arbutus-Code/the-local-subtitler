use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_timestamp;

#[derive(Debug, Clone, Default)]
struct StyleProps {
    bold: bool,
    italic: bool,
    underline: bool,
    unsupported: bool,
    text_align: Option<String>,
}

#[derive(Debug)]
struct ParagraphState {
    start_line: usize,
    start_ms: u64,
    end_ms: u64,
    valid: bool,
    speaker: Option<String>,
    alignment: Option<String>,
    style_reference: Option<String>,
    region: Option<String>,
    text: String,
    active: StyleProps,
    spans: Vec<Vec<char>>,
}

pub(crate) fn parse_ttml(normalized: &str) -> ParsedSubtitles {
    let styles = collect_styles(normalized);
    let mut parsed = ParsedSubtitles::default();
    let (root_open, head) = extract_ttml_document_parts(normalized);
    parsed.document.ttml_root_open = root_open;
    parsed.document.ttml_head = head;
    if !styles.is_empty() {
        parsed.style_definitions += styles.values().filter(|style| style.unsupported).count();
    }

    let mut reader = ttml_reader(normalized);
    let mut current: Option<ParagraphState> = None;
    let mut depth = 0usize;

    loop {
        let position = reader.buffer_position() as usize;
        let event = match reader.read_event() {
            Ok(event) => event,
            Err(_) => {
                let line = normalized[..position.min(normalized.len())].lines().count() + 1;
                push_warning(
                    &mut parsed.warnings,
                    format!("The TTML XML became malformed near line {line}; cues recovered before that point were kept."),
                );
                break;
            }
        };
        match event {
            Event::Start(element) => {
                let name = local_name(element.name().as_ref()).to_string();
                if current.is_none() && name == "p" {
                    let state = paragraph_state(&element, &styles, position, normalized);
                    current = Some(state);
                    depth = 1;
                    continue;
                }
                if let Some(state) = current.as_mut() {
                    depth += 1;
                    if name == "span" {
                        let props = element_style_props(&element, &styles);
                        if props.unsupported {
                            parsed.advanced_formatting += 1;
                        }
                        open_span(state, props);
                    } else if name == "br" {
                        state.text.push('\n');
                    } else if !matches!(name.as_str(), "body" | "div" | "metadata") {
                        parsed.advanced_formatting += 1;
                    }
                }
            }
            Event::Empty(element) => {
                let name = local_name(element.name().as_ref()).to_string();
                if let Some(state) = current.as_mut() {
                    if name == "br" {
                        state.text.push('\n');
                    } else if name == "span" {
                        parsed.advanced_formatting += usize::from(element_style_props(&element, &styles).unsupported);
                    }
                } else if name == "p" {
                    parsed.skipped_blocks += 1;
                }
            }
            Event::End(element) => {
                let name = local_name(element.name().as_ref()).to_string();
                if let Some(mut state) = current.take() {
                    if name == "span" {
                        close_span(&mut state);
                        current = Some(state);
                    } else if name == "p" {
                        finish_paragraph(&mut parsed, state);
                        depth = 0;
                    } else {
                        current = Some(state);
                        depth = depth.saturating_sub(1);
                    }
                }
            }
            Event::Text(text) => {
                if let Some(state) = current.as_mut() {
                    state.text.push_str(&text.xml10_content());
                }
            }
            Event::CData(text) => {
                if let Some(state) = current.as_mut() {
                    state.text.push_str(&text.into_inner());
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(state) = current.as_mut() {
                    if let Ok(Some(character)) = reference.resolve_char_ref() {
                        state.text.push(character);
                    } else {
                        match reference.as_ref() {
                            "lt" => state.text.push('<'),
                            "gt" => state.text.push('>'),
                            "amp" => state.text.push('&'),
                            "apos" => state.text.push('\''),
                            "quot" => state.text.push('"'),
                            _ => {
                                parsed.advanced_formatting += 1;
                                state.text.push('&');
                                state.text.push_str(reference.as_ref());
                                state.text.push(';');
                            }
                        }
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if let Some(state) = current.take() {
        if depth > 0 {
            push_warning(
                &mut parsed.warnings,
                "The final TTML paragraph was not closed cleanly; recoverable cue text was kept.".to_string(),
            );
        }
        finish_paragraph(&mut parsed, state);
    }

    parsed
}


fn extract_ttml_document_parts(input: &str) -> (Option<String>, Option<String>) {
    let root_open = input.find("<tt").and_then(|start| {
        input[start..]
            .find('>')
            .map(|length| input[start..=start + length].to_string())
    });
    let head = input.find("<head").and_then(|start| {
        if let Some(empty_end) = input[start..].find("/>") {
            let open_end = input[start..].find('>')?;
            if empty_end + 1 == open_end {
                return Some(input[start..=start + open_end].to_string());
            }
        }
        input[start..]
            .find("</head>")
            .map(|end| input[start..start + end + "</head>".len()].to_string())
    });
    (root_open, head)
}

fn ttml_reader<'a>(input: &'a str) -> Reader<&'a [u8]> {
    let mut reader = Reader::from_str(input);
    let config = reader.config_mut();
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    config.allow_dangling_amp = true;
    reader
}

fn collect_styles(input: &str) -> HashMap<String, StyleProps> {
    let mut styles = HashMap::new();
    let mut reader = ttml_reader(input);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if local_name(element.name().as_ref()) != "style" {
                    continue;
                }
                let mut id = None;
                let mut props = StyleProps::default();
                read_style_attributes(&element, &mut id, &mut props, &HashMap::new());
                if let Some(id) = id {
                    styles.insert(id, props);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    styles
}

fn paragraph_state(
    element: &quick_xml::events::BytesStart<'_>,
    styles: &HashMap<String, StyleProps>,
    position: usize,
    input: &str,
) -> ParagraphState {
    let mut begin = None;
    let mut end = None;
    let mut dur = None;
    let mut speaker = None;
    let mut style_reference = None;
    let mut region = None;
    for attribute in element.attributes().with_checks(false).flatten() {
        let name = local_name(attribute.key.as_ref());
        let Ok(value) = attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0) else {
            continue;
        };
        match name {
            "begin" => begin = parse_ttml_time(&value),
            "end" => end = parse_ttml_time(&value),
            "dur" => dur = parse_ttml_time(&value),
            "agent" => speaker = Some(value.to_string()),
            "style" => style_reference = Some(value.to_string()),
            "region" => region = Some(value.to_string()),
            _ => {}
        }
    }
    let start_ms = begin.unwrap_or(0);
    let end_ms = end.or_else(|| dur.map(|duration| start_ms.saturating_add(duration))).unwrap_or(0);
    let line = input[..position.min(input.len())].lines().count() + 1;
    let props = element_style_props(element, styles);
    let mut state = ParagraphState {
        start_line: line,
        start_ms,
        end_ms,
        valid: begin.is_some() && (end.is_some() || dur.is_some()) && end_ms > start_ms,
        speaker,
        alignment: props.text_align.clone(),
        style_reference,
        region,
        text: String::new(),
        active: StyleProps::default(),
        spans: Vec::new(),
    };
    if props.bold || props.italic || props.underline {
        open_span(&mut state, props);
    }
    state
}

fn element_style_props(
    element: &quick_xml::events::BytesStart<'_>,
    styles: &HashMap<String, StyleProps>,
) -> StyleProps {
    let mut props = StyleProps::default();
    let mut referenced = Vec::new();
    for attribute in element.attributes().with_checks(false).flatten() {
        let name = local_name(attribute.key.as_ref());
        let Ok(value) = attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0) else {
            continue;
        };
        if name == "style" {
            referenced.extend(value.split_whitespace().map(str::to_string));
            continue;
        }
        apply_style_attribute(name, &value, &mut props);
    }
    let mut merged = StyleProps::default();
    for reference in referenced {
        if let Some(style) = styles.get(&reference) {
            if merged.text_align.is_none() {
                merged.text_align = style.text_align.clone();
            }
            merged.bold |= style.bold;
            merged.italic |= style.italic;
            merged.underline |= style.underline;
            merged.unsupported |= style.unsupported;
        }
    }
    if props.text_align.is_some() {
        merged.text_align = props.text_align.clone();
    }
    merged.bold |= props.bold;
    merged.italic |= props.italic;
    merged.underline |= props.underline;
    merged.unsupported |= props.unsupported;
    merged
}

fn read_style_attributes(
    element: &quick_xml::events::BytesStart<'_>,
    id: &mut Option<String>,
    props: &mut StyleProps,
    _styles: &HashMap<String, StyleProps>,
) {
    for attribute in element.attributes().with_checks(false).flatten() {
        let name = local_name(attribute.key.as_ref());
        let Ok(value) = attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0) else {
            continue;
        };
        if matches!(name, "id" | "xml:id") {
            *id = Some(value.to_string());
        } else {
            apply_style_attribute(name, &value, props);
        }
    }
}

fn apply_style_attribute(name: &str, value: &str, props: &mut StyleProps) {
    let value = value.to_ascii_lowercase();
    match name.to_ascii_lowercase().as_str() {
        "fontstyle" if value.contains("italic") || value.contains("oblique") => props.italic = true,
        "fontweight" if value.contains("bold") || value.parse::<u16>().is_ok_and(|weight| weight >= 600) => props.bold = true,
        "textdecoration" if value.contains("underline") && !value.contains("nounderline") => props.underline = true,
        "fontstyle" | "fontweight" | "textdecoration" => {}
        "textalign" => {
            props.text_align = match value.as_str() {
                "start" | "left" => Some("start".to_string()),
                "center" | "middle" => Some("center".to_string()),
                "end" | "right" => Some("end".to_string()),
                _ => {
                    props.unsupported = true;
                    None
                }
            }
        }
        "color" | "backgroundcolor" | "fontsize" | "fontfamily"
        | "displayalign" | "extent" | "origin" | "position" | "writingmode" | "direction" => {
            props.unsupported = true
        }
        _ => {}
    }
}

fn open_span(state: &mut ParagraphState, props: StyleProps) {
    let mut opened = Vec::new();
    if props.italic && !state.active.italic {
        state.text.push_str("<i>");
        state.active.italic = true;
        opened.push('i');
    }
    if props.bold && !state.active.bold {
        state.text.push_str("<b>");
        state.active.bold = true;
        opened.push('b');
    }
    if props.underline && !state.active.underline {
        state.text.push_str("<u>");
        state.active.underline = true;
        opened.push('u');
    }
    state.spans.push(opened);
}

fn close_span(state: &mut ParagraphState) {
    let Some(opened) = state.spans.pop() else {
        return;
    };
    for tag in opened.iter().rev() {
        state.text.push_str("</");
        state.text.push(*tag);
        state.text.push('>');
        match tag {
            'i' => state.active.italic = false,
            'b' => state.active.bold = false,
            'u' => state.active.underline = false,
            _ => {}
        }
    }
}

fn finish_paragraph(parsed: &mut ParsedSubtitles, mut state: ParagraphState) {
    while !state.spans.is_empty() {
        close_span(&mut state);
    }
    if !state.valid {
        parsed.skipped_blocks += 1;
        push_warning(
            &mut parsed.warnings,
            format!("The TTML paragraph near line {} was skipped because its begin/end timing was missing or invalid.", state.start_line),
        );
        return;
    }
    let text = state
        .text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        parsed.skipped_blocks += 1;
        push_warning(
            &mut parsed.warnings,
            format!("The TTML paragraph near line {} was skipped because it has no caption text.", state.start_line),
        );
        return;
    }
    parsed.cues.push(Cue {
        identifier: None,
        start_ms: state.start_ms,
        end_ms: state.end_ms,
        text,
        speaker: state.speaker,
        alignment: state.alignment,
        ttml_style: state.style_reference,
        ttml_region: state.region,
        ..Cue::default()
    });
}

fn parse_ttml_time(value: &str) -> Option<u64> {
    let value = value.trim();
    if value.contains(':') {
        return parse_timestamp(value);
    }
    let units = [("ms", 1_u64), ("s", 1_000_u64), ("m", 60_000_u64), ("h", 3_600_000_u64)];
    for (suffix, multiplier) in units {
        if let Some(number) = value.strip_suffix(suffix) {
            return parse_decimal_milliseconds(number, multiplier);
        }
    }
    None
}

fn parse_decimal_milliseconds(raw: &str, multiplier: u64) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.chars().all(|character| character.is_ascii_digit() || character == '.') {
        return None;
    }
    let (whole, fraction) = match raw.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (raw, ""),
    };
    if whole.is_empty() || fraction.len() > 3 || (!fraction.is_empty() && !fraction.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let whole = whole.parse::<u64>().ok()?.checked_mul(multiplier)?;
    let mut fraction_digits = fraction.to_string();
    while fraction_digits.len() < 3 {
        fraction_digits.push('0');
    }
    let fraction_ms = if fraction.is_empty() {
        0
    } else {
        fraction_digits.parse::<u64>().ok()?.checked_mul(multiplier)? / 1_000
    };
    whole.checked_add(fraction_ms)
}

fn local_name<'a>(name: &'a str) -> &'a str {
    name.rsplit(':').next().unwrap_or(name)
}
