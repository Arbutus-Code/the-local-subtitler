use super::model::Cue;
use super::timestamps::{format_srt_timestamp, format_vtt_timestamp};

pub(crate) fn serialize_vtt(cues: &[Cue]) -> String {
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

pub(crate) fn serialize_srt(cues: &[Cue]) -> String {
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
