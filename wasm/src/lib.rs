mod converter;

use wasm_bindgen::prelude::*;

/// Convert SubRip (SRT) text to WebVTT.
///
/// The return value is a JSON string so the browser receives structured errors,
/// warnings, and feature-loss reporting without needing a shared memory ABI.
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
}
