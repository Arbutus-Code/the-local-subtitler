use super::format::SubtitleFormat;
use super::model::{Cue, SanitizeStats};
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

pub(crate) fn serialize_target(cues: &[Cue], target: SubtitleFormat) -> SerializationOutcome {
    match target {
        SubtitleFormat::Vtt => serialize_vtt_target(cues),
        SubtitleFormat::Srt => serialize_srt_target(cues),
        SubtitleFormat::Sbv => serialize_sbv_target(cues),
        SubtitleFormat::Ttml => serialize_ttml_target(cues),
        SubtitleFormat::Ass => serialize_ass_target(cues, false),
        SubtitleFormat::Ssa => serialize_ass_target(cues, true),
    }
}

fn serialize_vtt_target(cues: &[Cue]) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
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
        output.push_str(sanitize_vtt_text(&cue.text, &mut stats).trim_end());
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

fn serialize_ttml_target(cues: &[Cue]) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let mut output = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\">\n  <body>\n    <div>\n",
    );
    for cue in cues {
        let sanitized = sanitize_vtt_text(&cue.text, &mut stats);
        output.push_str("      <p begin=\"");
        output.push_str(&format_vtt_timestamp(cue.start_ms));
        output.push_str("\" end=\"");
        output.push_str(&format_vtt_timestamp(cue.end_ms));
        output.push_str("\">");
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

fn serialize_ass_target(cues: &[Cue], legacy_ssa: bool) -> SerializationOutcome {
    let mut stats = SanitizeStats::default();
    let rounded = cues
        .iter()
        .filter(|cue| cue.start_ms % 10 != 0 || cue.end_ms % 10 != 0)
        .count();
    let mut output = String::new();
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

    for cue in cues {
        let sanitized = sanitize_srt_text(&cue.text, &mut stats);
        if legacy_ssa {
            output.push_str("Dialogue: Marked=0,");
        } else {
            output.push_str("Dialogue: 0,");
        }
        output.push_str(&format_ass_timestamp(cue.start_ms));
        output.push(',');
        output.push_str(&format_ass_timestamp(cue.end_ms));
        output.push_str(",Default,,0,0,0,,");
        output.push_str(&canonical_to_ass_text(sanitized.trim_end()));
        output.push('\n');
    }

    SerializationOutcome {
        output,
        sanitize_stats: stats,
        rounded_to_centiseconds: rounded,
    }
}
