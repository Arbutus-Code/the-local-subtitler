mod converter;

use wasm_bindgen::prelude::*;

/// Convert subtitle text between supported formats.
///
/// `input_format` may be `auto`, `srt`, `vtt`, `sbv`, `ttml`, `ass`, or `ssa`.
/// `output_format` accepts the same concrete formats except `auto`.
/// The return value is a JSON string so the browser receives structured errors,
/// warnings, and feature-loss reporting without needing a shared memory ABI.
#[wasm_bindgen]
pub fn convert_subtitles(
    input: &str,
    input_format: &str,
    output_format: &str,
    time_shift_ms: i64,
    filename_hint: &str,
) -> String {
    match converter::convert_subtitles(input, input_format, output_format, time_shift_ms, filename_hint) {
        Ok(result) => serde_json::to_string(&result).expect("conversion result must serialize"),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": error
        })
        .to_string(),
    }
}


/// Serialize cue-editor data back into a concrete subtitle format. The browser
/// sends the structured cues originally reported by conversion after timing edits.
#[wasm_bindgen]
pub fn serialize_cues(cues_json: &str, output_format: &str, document_json: Option<String>) -> String {
    match converter::serialize_cues_with_document_json(cues_json, output_format, document_json.as_deref()) {
        Ok(output) => serde_json::json!({"ok":true,"output":output}).to_string(),
        Err(error) => serde_json::json!({"ok":false,"error":error}).to_string(),
    }
}


/// Conservatively repair cue overlaps, sort order, malformed duration edges, and numbering
/// by normalizing the file in its original format.
#[wasm_bindgen]
pub fn repair_timing_subtitles(input: &str, input_format: &str, filename_hint: &str) -> String {
    match converter::repair_timing_subtitles(input, input_format, filename_hint) {
        Ok(result) => serde_json::to_string(&result).expect("timing repair result must serialize"),
        Err(error) => serde_json::json!({"ok":false,"error":error}).to_string(),
    }
}

/// Detect the likely subtitle format using structural signatures first and a
/// filename extension only as a hint.
#[wasm_bindgen]
pub fn detect_subtitle_format(input: &str, filename_hint: &str) -> String {
    serde_json::to_string(&converter::detect_subtitle_format(input, filename_hint))
        .expect("detection result must serialize")
}

/// Normalize a subtitle file without changing its format. This is the repair
/// action used by the browser when the user explicitly asks to clean source text.
#[wasm_bindgen]
pub fn repair_subtitles(input: &str, input_format: &str, filename_hint: &str) -> String {
    match converter::repair_subtitles(input, input_format, filename_hint) {
        Ok(result) => serde_json::to_string(&result).expect("repair result must serialize"),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": error
        })
        .to_string(),
    }
}

/// Convert SubRip (SRT) text to WebVTT. Kept as a small stable boundary for
/// the original converter path.
#[wasm_bindgen]
pub fn convert_srt_to_vtt(input: &str) -> String {
    match converter::convert(input) {
        Ok(result) => serde_json::to_string(&result).expect("conversion result must serialize"),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": error
        })
        .to_string(),
    }
}

/// Convert WebVTT text to SubRip (SRT).
#[wasm_bindgen]
pub fn convert_vtt_to_srt(input: &str) -> String {
    match converter::convert_vtt_to_srt(input) {
        Ok(result) => serde_json::to_string(&result).expect("conversion result must serialize"),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": error
        })
        .to_string(),
    }
}

#[wasm_bindgen]
pub fn converter_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use wasm_bindgen_test::*;

    #[wasm_bindgen_test]
    fn wasm_export_converts_a_basic_cue() {
        let result = convert_srt_to_vtt("1\n00:00:01,000 --> 00:00:02,000\nHello\n");
        assert!(result.contains("\"ok\":true"));
        assert!(result.contains("WEBVTT"));
    }

    #[wasm_bindgen_test]
    fn wasm_export_converts_vtt_back_to_srt() {
        let result = convert_vtt_to_srt("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n");
        assert!(result.contains("\"ok\":true"));
        assert!(result.contains("00:00:01,000"));
    }

    #[wasm_bindgen_test]
    fn wasm_export_detects_sbv() {
        let result = detect_subtitle_format("0:00:01.000,0:00:02.000\nHello\n", "");
        assert!(result.contains("\"format\":\"sbv\""));
    }

    #[wasm_bindgen_test]
    fn wasm_export_converts_ttml_and_shifts_time() {
        let result = convert_subtitles(
            "<tt><body><div><p begin=\"1s\" end=\"2s\">Hello</p></div></body></tt>",
            "ttml",
            "vtt",
            1_000,
            "",
        );
        assert!(result.contains("00:00:02.000 --> 00:00:03.000"));
    }
}
