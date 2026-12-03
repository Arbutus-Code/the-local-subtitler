use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cue {
    identifier: Option<String>,
    start_ms: u64,
    end_ms: u64,
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionSuccess {
    pub ok: bool,
    pub input_format: &'static str,
    pub output_format: &'static str,
    pub output: String,
    pub cue_count: usize,
    pub warning_count: usize,
    pub warnings: Vec<String>,
    pub dropped_features: Vec<String>,
    pub duration_ms: u64,
}

#[derive(Default)]
struct SanitizeStats {
    stripped_tags: usize,
    converted_breaks: usize,
}

pub fn convert(input: &str) -> Result<ConversionSuccess, String> {
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err("The input is empty. Paste SRT cues or choose an .srt file.".to_string());
    }

    let mut warnings = Vec::new();
    let mut cues = Vec::new();
    let mut saw_positioning = false;
    let mut sanitize_stats = SanitizeStats::default();

    for (block_index, block) in subtitle_blocks(&normalized).iter().enumerate() {
        let display_block = block_index + 1;
        let Some(timing_index) = block.iter().position(|line| line.contains("-->")) else {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because it has no timing line."),
            );
            continue;
        };

        let timing_line = block[timing_index];
        let Some((start_ms, end_ms, has_extra_settings)) = parse_timing_line(timing_line) else {
            push_warning(
                &mut warnings,
                format!(
                    "Block {display_block} was skipped because its timestamps could not be parsed."
                ),
            );
            continue;
        };

        if end_ms <= start_ms {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because its end time is not after its start time."),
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
            1 => clean_identifier(block[0], &mut warnings, display_block),
            _ => {
                push_warning(
                    &mut warnings,
                    format!(
                        "Block {display_block} had extra text before its timing line; that text was kept inside the cue."
                    ),
                );
                text_lines.extend_from_slice(&block[..timing_index - 1]);
                clean_identifier(block[timing_index - 1], &mut warnings, display_block)
            }
        };

        text_lines.extend_from_slice(&block[timing_index + 1..]);
        let raw_text = text_lines.join("\n").trim_matches('\n').to_string();
        if raw_text.trim().is_empty() {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because it has no caption text."),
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

    if cues
        .windows(2)
        .any(|pair| pair[0].end_ms > pair[1].start_ms)
    {
        push_warning(
            &mut warnings,
            "Some cues overlap or are out of order; their original timing was preserved."
                .to_string(),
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

    let duration_ms = cues
        .iter()
        .map(|cue| cue.end_ms)
        .max()
        .unwrap_or_default()
        .saturating_sub(
            cues.iter()
                .map(|cue| cue.start_ms)
                .min()
                .unwrap_or_default(),
        );

    let output = serialize_vtt(&cues);
    let warning_count = warnings.len();

    Ok(ConversionSuccess {
        ok: true,
        input_format: "srt",
        output_format: "vtt",
        output,
        cue_count: cues.len(),
        warning_count,
        warnings,
        dropped_features,
        duration_ms,
    })
}

fn normalize_input(input: &str) -> String {
    input
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn subtitle_blocks(input: &str) -> Vec<Vec<&str>> {
    let mut blocks = Vec::new();
    let mut current = Vec::new();

    for line in input.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(current);
                current = Vec::new();
            }
        } else {
            current.push(line);
        }
    }

    if !current.is_empty() {
        blocks.push(current);
    }

    blocks
}

fn parse_timing_line(line: &str) -> Option<(u64, u64, bool)> {
    let (start_raw, remainder) = line.split_once("-->")?;
    let mut end_parts = remainder.split_whitespace();
    let end_raw = end_parts.next()?;
    let has_extra_settings = end_parts.next().is_some();
    let start_ms = parse_timestamp(start_raw)?;
    let end_ms = parse_timestamp(end_raw)?;
    Some((start_ms, end_ms, has_extra_settings))
}

fn parse_timestamp(raw: &str) -> Option<u64> {
    let normalized = raw.trim().replace(',', ".");
    let (time_part, fraction_part) = match normalized.split_once('.') {
        Some((time, fraction)) => (time, fraction),
        None => (normalized.as_str(), ""),
    };

    let parts: Vec<&str> = time_part.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [minutes, seconds] => (
            0_u64,
            minutes.parse::<u64>().ok()?,
            seconds.parse::<u64>().ok()?,
        ),
        [hours, minutes, seconds] => (
            hours.parse::<u64>().ok()?,
            minutes.parse::<u64>().ok()?,
            seconds.parse::<u64>().ok()?,
        ),
        _ => return None,
    };

    if minutes >= 60 || seconds >= 60 {
        return None;
    }

    let milliseconds = if fraction_part.is_empty() {
        0
    } else {
        if !fraction_part
            .chars()
            .all(|character| character.is_ascii_digit())
        {
            return None;
        }
        let mut digits = fraction_part.chars().take(3).collect::<String>();
        while digits.len() < 3 {
            digits.push('0');
        }
        digits.parse::<u64>().ok()?
    };

    Some((hours * 3_600_000) + (minutes * 60_000) + (seconds * 1_000) + milliseconds)
}

fn clean_identifier(raw: &str, warnings: &mut Vec<String>, block_index: usize) -> Option<String> {
    let identifier = raw.trim();
    if identifier.is_empty() {
        return None;
    }
    if identifier.contains("-->") || identifier.contains('\n') {
        push_warning(
            warnings,
            format!(
                "Block {block_index} had an invalid cue identifier; the identifier was dropped."
            ),
        );
        return None;
    }
    Some(identifier.to_string())
}

fn serialize_vtt(cues: &[Cue]) -> String {
    let mut output = String::from("WEBVTT\n\n");
    for cue in cues {
        if let Some(identifier) = &cue.identifier {
            output.push_str(identifier);
            output.push('\n');
        }
        output.push_str(&format_vtt_timestamp(cue.start_ms));
        output.push_str(" --> ");
        output.push_str(&format_vtt_timestamp(cue.end_ms));
        output.push('\n');
        output.push_str(cue.text.trim_end());
        output.push_str("\n\n");
    }
    while output.ends_with("\n\n\n") {
        output.pop();
    }
    output
}

fn format_vtt_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let milliseconds = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{milliseconds:03}")
}

fn sanitize_vtt_text(text: &str, stats: &mut SanitizeStats) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;

    while index < text.len() {
        let character = text[index..].chars().next().expect("index is within input");
        match character {
            '&' => {
                if let Some(entity_length) = valid_entity_length(&text[index..]) {
                    output.push_str(&text[index..index + entity_length]);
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
                        match classify_tag(raw_tag) {
                            TagAction::Preserve => {
                                output.push('<');
                                output.push_str(raw_tag.trim());
                                output.push('>');
                            }
                            TagAction::Strip => {
                                stats.stripped_tags += 1;
                            }
                            TagAction::Newline => {
                                stats.converted_breaks += 1;
                                output.push('\n');
                            }
                            TagAction::Escape => {
                                output.push_str("&lt;");
                                output.push_str(&raw_tag.replace('&', "&amp;"));
                                output.push_str("&gt;");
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
                output.push(character);
                index += character.len_utf8();
            }
        }
    }

    output
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TagAction {
    Preserve,
    Strip,
    Newline,
    Escape,
}

fn classify_tag(raw_tag: &str) -> TagAction {
    let trimmed = raw_tag.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
        return TagAction::Escape;
    }

    let without_slash = trimmed.strip_prefix('/').unwrap_or(trimmed);
    let name_end = without_slash
        .find(|character: char| character.is_whitespace() || character == '/')
        .unwrap_or(without_slash.len());
    let name = without_slash[..name_end].to_ascii_lowercase();

    match name.as_str() {
        "b" | "i" | "u" | "c" | "v" | "lang" | "ruby" | "rt" => TagAction::Preserve,
        "br" => TagAction::Newline,
        "font" | "span" | "div" | "p" | "em" | "strong" | "s" | "strike" => TagAction::Strip,
        _ => TagAction::Escape,
    }
}

fn valid_entity_length(text: &str) -> Option<usize> {
    if !text.starts_with('&') {
        return None;
    }
    let semicolon = text.find(';')?;
    if !(2..=32).contains(&semicolon) {
        return None;
    }
    let entity = &text[1..semicolon];
    let valid = if let Some(number) = entity.strip_prefix('#') {
        if let Some(hex) = number
            .strip_prefix('x')
            .or_else(|| number.strip_prefix('X'))
        {
            !hex.is_empty() && hex.chars().all(|character| character.is_ascii_hexdigit())
        } else {
            !number.is_empty() && number.chars().all(|character| character.is_ascii_digit())
        }
    } else {
        matches!(entity, "amp" | "lt" | "gt" | "quot" | "apos" | "nbsp")
    };
    valid.then_some(semicolon + 1)
}

fn push_warning(warnings: &mut Vec<String>, warning: String) {
    const MAX_WARNINGS: usize = 24;
    if warnings.len() < MAX_WARNINGS {
        warnings.push(warning);
    } else if warnings.len() == MAX_WARNINGS {
        warnings
            .push("Additional warnings were suppressed to keep this report readable.".to_string());
    }
}

pub fn convert_vtt_to_srt(input: &str) -> Result<ConversionSuccess, String> {
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err("The input is empty. Paste WebVTT cues or choose a .vtt file.".to_string());
    }

    let mut warnings = Vec::new();
    let mut blocks = subtitle_blocks(&normalized);
    if blocks
        .first()
        .and_then(|block| block.first())
        .is_some_and(|line| line.trim_start().starts_with("WEBVTT"))
    {
        blocks.remove(0);
    } else {
        push_warning(
            &mut warnings,
            "The WEBVTT header was missing; the input was treated as cue data.".to_string(),
        );
    }

    let mut cues = Vec::new();
    let mut saw_settings = false;
    let mut stripped_tags = 0usize;
    let mut skipped_metadata = 0usize;

    for (block_index, block) in blocks.iter().enumerate() {
        let display_block = block_index + 1;
        let first_line = block.first().copied().unwrap_or_default().trim_start();
        if first_line.starts_with("NOTE") || first_line == "STYLE" || first_line == "REGION" {
            skipped_metadata += 1;
            continue;
        }

        let Some(timing_index) = block.iter().position(|line| line.contains("-->")) else {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because it has no timing line."),
            );
            continue;
        };

        let Some((start_ms, end_ms, has_settings)) = parse_timing_line(block[timing_index]) else {
            push_warning(
                &mut warnings,
                format!(
                    "Block {display_block} was skipped because its timestamps could not be parsed."
                ),
            );
            continue;
        };

        if end_ms <= start_ms {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because its end time is not after its start time."),
            );
            continue;
        }
        saw_settings |= has_settings;

        let mut text_lines: Vec<&str> = Vec::new();
        if timing_index > 1 {
            text_lines.extend_from_slice(&block[..timing_index - 1]);
        }
        text_lines.extend_from_slice(&block[timing_index + 1..]);
        let raw_text = text_lines.join("\n").trim_matches('\n').to_string();
        if raw_text.trim().is_empty() {
            push_warning(
                &mut warnings,
                format!("Block {display_block} was skipped because it has no caption text."),
            );
            continue;
        }

        cues.push(Cue {
            identifier: None,
            start_ms,
            end_ms,
            text: sanitize_srt_text(&raw_text, &mut stripped_tags),
        });
    }

    if cues.is_empty() {
        return Err(
            "No valid WebVTT cues were found. Expected WEBVTT followed by timestamped cue blocks."
                .to_string(),
        );
    }

    if cues
        .windows(2)
        .any(|pair| pair[0].end_ms > pair[1].start_ms)
    {
        push_warning(
            &mut warnings,
            "Some cues overlap or are out of order; their original timing was preserved."
                .to_string(),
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
    if stripped_tags > 0 {
        dropped_features.push(format!(
            "WebVTT voice, class, ruby, or timestamp tags ({} tag{})",
            stripped_tags,
            if stripped_tags == 1 { "" } else { "s" }
        ));
    }

    let duration_ms = cues
        .iter()
        .map(|cue| cue.end_ms)
        .max()
        .unwrap_or_default()
        .saturating_sub(
            cues.iter()
                .map(|cue| cue.start_ms)
                .min()
                .unwrap_or_default(),
        );
    let warning_count = warnings.len();

    Ok(ConversionSuccess {
        ok: true,
        input_format: "vtt",
        output_format: "srt",
        output: serialize_srt(&cues),
        cue_count: cues.len(),
        warning_count,
        warnings,
        dropped_features,
        duration_ms,
    })
}

fn serialize_srt(cues: &[Cue]) -> String {
    let mut output = String::new();
    for (index, cue) in cues.iter().enumerate() {
        output.push_str(&(index + 1).to_string());
        output.push('\n');
        output.push_str(&format_srt_timestamp(cue.start_ms));
        output.push_str(" --> ");
        output.push_str(&format_srt_timestamp(cue.end_ms));
        output.push('\n');
        output.push_str(cue.text.trim_end());
        output.push_str("\n\n");
    }
    output
}

fn format_srt_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let milliseconds = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{milliseconds:03}")
}

fn sanitize_srt_text(text: &str, stripped_tags: &mut usize) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let character = text[index..].chars().next().expect("index is within input");
        match character {
            '&' => {
                if let Some(entity_length) = valid_entity_length(&text[index..]) {
                    let entity = &text[index..index + entity_length];
                    output.push_str(&decode_entity(entity));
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
                    if is_simple_srt_tag(raw_tag) {
                        output.push('<');
                        output.push_str(raw_tag.trim());
                        output.push('>');
                    } else {
                        *stripped_tags += 1;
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
    output
}

fn is_simple_srt_tag(raw_tag: &str) -> bool {
    let trimmed = raw_tag.trim();
    let without_slash = trimmed.strip_prefix('/').unwrap_or(trimmed);
    matches!(without_slash.to_ascii_lowercase().as_str(), "b" | "i" | "u")
}

fn decode_entity(entity: &str) -> String {
    match entity {
        "&amp;" => return "&".to_string(),
        "&lt;" => return "<".to_string(),
        "&gt;" => return ">".to_string(),
        "&quot;" => return "\"".to_string(),
        "&apos;" => return "'".to_string(),
        "&nbsp;" => return " ".to_string(),
        _ => {}
    }

    let body = entity
        .strip_prefix("&#")
        .and_then(|value| value.strip_suffix(';'));
    if let Some(number) = body {
        let value = if let Some(hex) = number
            .strip_prefix('x')
            .or_else(|| number.strip_prefix('X'))
        {
            u32::from_str_radix(hex, 16).ok()
        } else {
            number.parse::<u32>().ok()
        };
        if let Some(character) = value.and_then(char::from_u32) {
            return character.to_string();
        }
    }
    entity.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert_ok(input: &str) -> ConversionSuccess {
        convert(input).expect("fixture should convert")
    }

    #[test]
    fn converts_two_basic_srt_cues() {
        let result = convert_ok(
            "1\n00:00:01,000 --> 00:00:03,500\nHello\n\n2\n00:00:04,000 --> 00:00:06,250\nWorld\n",
        );
        assert_eq!(result.cue_count, 2);
        assert_eq!(
            result.output,
            "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n2\n00:00:04.000 --> 00:00:06.250\nWorld\n\n"
        );
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn accepts_bom_crlf_and_missing_cue_numbers() {
        let result = convert_ok("\u{feff}00:00:01,000 --> 00:00:02,000\r\nOne\r\n\r\n00:00:03,000 --> 00:00:04,000\r\nTwo\r\n");
        assert_eq!(result.cue_count, 2);
        assert!(result.output.contains("00:00:01.000 --> 00:00:02.000\nOne"));
    }

    #[test]
    fn parses_short_fractional_seconds_correctly() {
        assert_eq!(parse_timestamp("00:00:01,5"), Some(1_500));
        assert_eq!(parse_timestamp("00:00:01,05"), Some(1_050));
        assert_eq!(parse_timestamp("00:00:01,005"), Some(1_005));
    }

    #[test]
    fn skips_malformed_blocks_but_converts_valid_cues() {
        let result = convert_ok("not a cue\n\n1\n00:00:01,000 --> 00:00:02,000\nValid\n");
        assert_eq!(result.cue_count, 1);
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.contains("no timing line")));
    }

    #[test]
    fn rejects_reverse_or_zero_duration_cues() {
        let error = convert("1\n00:00:02,000 --> 00:00:01,000\nBroken\n").unwrap_err();
        assert!(error.contains("No valid SRT cues"));
    }

    #[test]
    fn preserves_supported_simple_formatting() {
        let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<i>Hello</i> <b>world</b>\n");
        assert!(result.output.contains("<i>Hello</i> <b>world</b>"));
    }

    #[test]
    fn strips_unsupported_font_tags_and_reports_feature_loss() {
        let result =
            convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<font color=\"red\">Hello</font>\n");
        assert!(result.output.contains("Hello"));
        assert!(!result.output.contains("font"));
        assert!(result
            .dropped_features
            .iter()
            .any(|feature| feature.contains("HTML styling")));
    }

    #[test]
    fn escapes_insecure_text_without_double_escaping_entities() {
        let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nFish & chips &amp; 2 < 3\n");
        assert!(result.output.contains("Fish &amp; chips &amp; 2 &lt; 3"));
        assert!(!result.output.contains("&amp;amp;"));
    }

    #[test]
    fn reports_positioning_metadata() {
        let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000 X1:10 X2:20\nHello\n");
        assert!(result
            .dropped_features
            .iter()
            .any(|feature| feature.contains("positioning")));
    }

    #[test]
    fn detects_overlapping_cues_without_reordering() {
        let result = convert_ok(
            "1\n00:00:01,000 --> 00:00:04,000\nOne\n\n2\n00:00:03,000 --> 00:00:05,000\nTwo\n",
        );
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.contains("overlap")));
        assert!(result.output.find("One").unwrap() < result.output.find("Two").unwrap());
    }

    #[test]
    fn converts_html_breaks_to_real_line_breaks() {
        let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nOne<br>Two\n");
        assert!(result.output.contains("One\nTwo"));
    }

    #[test]
    fn keeps_unknown_angle_bracket_text_visible() {
        let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<laughs> softly\n");
        assert!(result.output.contains("&lt;laughs&gt; softly"));
    }
    #[test]
    fn converts_vtt_to_numbered_srt() {
        let result = convert_vtt_to_srt("WEBVTT\n\nintro\n00:00:01.000 --> 00:00:03.500\nHello\n\n00:00:04.000 --> 00:00:05.000\nWorld\n")
            .expect("vtt fixture should convert");
        assert_eq!(result.cue_count, 2);
        assert!(result
            .output
            .starts_with("1\n00:00:01,000 --> 00:00:03,500\nHello"));
        assert!(result
            .output
            .contains("2\n00:00:04,000 --> 00:00:05,000\nWorld"));
    }

    #[test]
    fn strips_vtt_specific_markup_and_reports_it() {
        let result = convert_vtt_to_srt("WEBVTT\n\n00:00:01.000 --> 00:00:03.000 line:80% align:center\n<v Speaker><c.note>Hello</c></v> &amp; &#39;goodbye&#39;\n")
            .expect("vtt fixture should convert");
        assert!(result.output.contains("Hello & 'goodbye'"));
        assert!(!result.output.contains("<v"));
        assert!(result
            .dropped_features
            .iter()
            .any(|feature| feature.contains("cue settings")));
        assert!(result
            .dropped_features
            .iter()
            .any(|feature| feature.contains("voice")));
    }
    #[test]
    fn converts_known_good_srt_fixture() {
        let result = convert(include_str!("../../fixtures/known-good.srt"))
            .expect("known-good SRT fixture should convert");
        assert_eq!(result.cue_count, 10);
        assert!(result.output.starts_with("WEBVTT"));
        assert!(result.output.contains("00:00:30.500"));
    }

    #[test]
    fn converts_known_good_vtt_fixture() {
        let result = convert_vtt_to_srt(include_str!("../../fixtures/known-good.vtt"))
            .expect("known-good VTT fixture should convert");
        assert_eq!(result.cue_count, 10);
        assert!(!result.output.contains("WEBVTT"));
        assert!(result.output.contains("00:00:30,500"));
    }
}
