use super::format::SubtitleFormat;
use super::model::{Cue, DocumentData, SanitizeStats};
use super::text::{
    canonical_to_ass_text, canonical_to_ttml_fragment, sanitize_plain_text, sanitize_srt_text,
    sanitize_vtt_text,
};
use super::timestamps::{
    format_ass_timestamp, format_sbv_timestamp, format_srt_timestamp, format_vtt_timestamp,
};

pub(crate) struct SerializationOutcome {
    pub output: String,
    pub sanitize_stats: SanitizeStats,
    pub rounded_to_centiseconds: usize,
}

pub(crate) fn serialize_target_with_document(
    cues: &[Cue],
    target: SubtitleFormat,
    document: Option<&DocumentData>,
) -> SerializationOutcome {
    match target {
        SubtitleFormat::Vtt => serialize_vtt_target(cues, matching_document(document, target)),
        SubtitleFormat::Srt => serialize_srt_target(cues),
        SubtitleFormat::Sbv => serialize_sbv_target(cues),
        SubtitleFormat::Ttml => serialize_ttml_target(cues, matching_document(document, target)),
        SubtitleFormat::Ass => serialize_ass_target(cues, false, matching_document(document, target)),
        SubtitleFormat::Ssa => serialize_ass_target(cues, true, matching_document(document, target)),
    }
}

fn matching_document<'a>(document: Option<&'a DocumentData>, target: SubtitleFormat) -> Option<&'a DocumentData> {
    document.filter(|document| document.format.as_deref() == Some(target.as_str()))
}

fn serialize_vtt_target(cues: &[Cue], document: Option<&DocumentData>) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let mut output = document
        .and_then(|document| document.vtt_header.as_deref())
        .unwrap_or("WEBVTT")
        .trim_end()
        .to_string();
    output.push_str("\n\n");
    if let Some(document) = document {
        for block in &document.vtt_metadata_blocks {
            output.push_str(block.trim_end());
            output.push_str("\n\n");
        }
    }
    for cue in cues {
        if let Some(identifier) = &cue.identifier {
            output.push_str(identifier);
            output.push('\n');
        }
        output.push_str(&format_vtt_timestamp(cue.start_ms));
        output.push_str(" --> ");
        output.push_str(&format_vtt_timestamp(cue.end_ms));
        if let Some(settings) = compose_vtt_settings(cue) {
            output.push(' ');
            output.push_str(&settings);
        }
        output.push('\n');
        let sanitized = sanitize_vtt_text(&cue.text, &mut stats);
        if let Some(speaker) = cue.speaker.as_deref().and_then(sanitize_vtt_speaker) {
            output.push_str("<v ");
            output.push_str(&speaker);
            output.push('>');
            output.push_str(sanitized.trim_end());
            output.push_str("</v>");
        } else {
            output.push_str(sanitized.trim_end());
        }
        output.push_str("\n\n");
    }
    while output.ends_with("\n\n\n") {
        output.pop();
    }
    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: 0,
    }
}

fn serialize_srt_target(cues: &[Cue]) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let mut output = String::new();
    for (index, cue) in cues.iter().enumerate() {
        output.push_str(&(index + 1).to_string());
        output.push('\n');
        output.push_str(&format_srt_timestamp(cue.start_ms));
        output.push_str(" --> ");
        output.push_str(&format_srt_timestamp(cue.end_ms));
        output.push('\n');
        output.push_str(sanitize_srt_text(&cue.text, &mut stats).trim_end());
        output.push_str("\n\n");
    }
    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: 0,
    }
}

fn serialize_sbv_target(cues: &[Cue]) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let mut output = String::new();
    for cue in cues {
        output.push_str(&format_sbv_timestamp(cue.start_ms));
        output.push(',');
        output.push_str(&format_sbv_timestamp(cue.end_ms));
        output.push('\n');
        output.push_str(sanitize_plain_text(&cue.text, &mut stats).trim_end());
        output.push_str("\n\n");
    }
    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: 0,
    }
}

fn serialize_ttml_target(cues: &[Cue], document: Option<&DocumentData>) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let default_root = "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\">";
    let root_open = document
        .and_then(|document| document.ttml_root_open.as_deref())
        .filter(|root| root.contains("xmlns:tts") && root.contains("xmlns:ttm"))
        .unwrap_or(default_root);
    let mut output = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    output.push_str(root_open);
    output.push('\n');
    if let Some(head) = document.and_then(|document| document.ttml_head.as_deref()) {
        output.push_str(head.trim());
        output.push('\n');
    }
    output.push_str("  <body>\n    <div>\n");
    for cue in cues {
        let sanitized = sanitize_vtt_text(&cue.text, &mut stats);
        output.push_str("      <p begin=\"");
        output.push_str(&format_vtt_timestamp(cue.start_ms));
        output.push_str("\" end=\"");
        output.push_str(&format_vtt_timestamp(cue.end_ms));
        output.push('\"');
        if let Some(speaker) = &cue.speaker {
            output.push_str(" ttm:agent=\"");
            output.push_str(&escape_xml_attribute(speaker));
            output.push('\"');
        }
        if let Some(alignment) = &cue.alignment {
            output.push_str(" tts:textAlign=\"");
            output.push_str(&escape_xml_attribute(alignment));
            output.push('\"');
        }
        if let Some(style) = &cue.ttml_style {
            output.push_str(" style=\"");
            output.push_str(&escape_xml_attribute(style));
            output.push('\"');
        }
        if let Some(region) = &cue.ttml_region {
            output.push_str(" region=\"");
            output.push_str(&escape_xml_attribute(region));
            output.push('\"');
        }
        output.push_str(">");
        output.push_str(&canonical_to_ttml_fragment(sanitized.trim_end()));
        output.push_str("</p>\n");
    }
    output.push_str("    </div>\n  </body>\n</tt>\n");
    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: 0,
    }
}

fn serialize_ass_target(cues: &[Cue], legacy_ssa: bool, document: Option<&DocumentData>) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let rounded = cues
        .iter()
        .filter(|cue| cue.start_ms % 10 != 0 || cue.end_ms % 10 != 0)
        .count();
    let mut output = String::new();
    let preserved_sections = document.and_then(|document| {
        Some((document.ass_script_info.as_deref()?, document.ass_styles.as_deref()?))
    });
    if let Some((script_info, styles)) = preserved_sections {
        output.push_str(script_info.trim_end());
        output.push_str("\n\n");
        output.push_str(styles.trim_end());
        output.push_str("\n\n[Events]\n");
        output.push_str(if legacy_ssa {
            "Format: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
        } else {
            "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
        });
    } else {
        output.push_str("[Script Info]\n");
        output.push_str("Title: The Local Subtitler conversion\n");
        if legacy_ssa {
            output.push_str("ScriptType: v4.00\n\n[V4 Styles]\n");
            output.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\n");
            output.push_str("Style: Default,Arial,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,1,2,0,2,10,10,10,0,0\n\n[Events]\n");
            output.push_str("Format: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
        } else {
            output.push_str("ScriptType: v4.00+\n\n[V4+ Styles]\n");
            output.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
            output.push_str("Style: Default,Arial,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\n");
            output.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
        }
    }

    for cue in cues {
        let sanitized = sanitize_srt_text(&cue.text, &mut stats);
        output.push_str("Dialogue: ");
        if legacy_ssa {
            output.push_str("Marked=");
        }
        output.push_str(&ass_field(cue.ass_layer.as_deref().unwrap_or("0")));
        output.push(',');
        output.push_str(&format_ass_timestamp(cue.start_ms));
        output.push(',');
        output.push_str(&format_ass_timestamp(cue.end_ms));
        output.push(',');
        output.push_str(&ass_field(cue.ass_style.as_deref().unwrap_or("Default")));
        output.push(',');
        output.push_str(&ass_field(cue.speaker.as_deref().unwrap_or("")));
        output.push(',');
        output.push_str(&ass_field(cue.ass_margin_l.as_deref().unwrap_or("0")));
        output.push(',');
        output.push_str(&ass_field(cue.ass_margin_r.as_deref().unwrap_or("0")));
        output.push(',');
        output.push_str(&ass_field(cue.ass_margin_v.as_deref().unwrap_or("0")));
        output.push(',');
        output.push_str(&ass_field(cue.ass_effect.as_deref().unwrap_or("")));
        output.push(',');
        if let Some(code) = cue.alignment.as_deref().and_then(ass_alignment_code) {
            output.push_str("{\\an");
            output.push_str(&code.to_string());
            output.push('}');
        }
        output.push_str(&canonical_to_ass_text(sanitized.trim_end()));
        output.push('\n');
    }

    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: rounded,
    }
}
fn compose_vtt_settings(cue: &Cue) -> Option<String> {
    let mut saw_alignment = false;
    let mut settings: Vec<String> = cue
        .vtt_settings
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|setting| {
            if setting.starts_with("align:") {
                saw_alignment = true;
                return cue.alignment.as_ref().map(|alignment| format!("align:{alignment}"));
            }
            Some(setting.to_string())
        })
        .collect();
    if let Some(alignment) = &cue.alignment {
        if !saw_alignment {
            settings.push(format!("align:{alignment}"));
        }
    }
    (!settings.is_empty()).then(|| settings.join(" "))
}

fn sanitize_vtt_speaker(speaker: &str) -> Option<String> {
    let cleaned: String = speaker
        .chars()
        .filter(|character| !matches!(character, '<' | '>' | '&' | '\n' | '\r'))
        .collect();
    let cleaned = cleaned.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_string())
}

fn escape_xml_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('\"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn ass_field(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, ',' | '\n' | '\r'))
        .collect()
}

fn ass_alignment_code(alignment: &str) -> Option<u8> {
    match alignment {
        "start" => Some(1),
        "center" => Some(2),
        "end" => Some(3),
        _ => None,
    }
}
