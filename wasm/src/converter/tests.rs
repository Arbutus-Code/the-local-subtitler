use std::collections::HashSet;

use super::model::{ConversionSuccess, MAX_INPUT_BYTES};
use super::timestamps::parse_timestamp;
use super::{convert, convert_subtitles, convert_vtt_to_srt, detect_subtitle_format, serialize_cues_with_document_json};

fn convert_ok(input: &str) -> ConversionSuccess {
    let result = convert(input).expect("fixture should convert");
    assert_valid_vtt_shape(&result.output);
    result
}

fn convert_vtt_ok(input: &str) -> ConversionSuccess {
    convert_vtt_to_srt(input).expect("vtt fixture should convert")
}

fn assert_valid_vtt_shape(output: &str) {
    let body = output
        .strip_prefix("WEBVTT\n\n")
        .expect("output has a WebVTT header");
    let mut previous_start = 0_u64;
    let mut identifiers = HashSet::new();

    for raw_block in body.split("\n\n").filter(|block| !block.trim().is_empty()) {
        let lines: Vec<&str> = raw_block.lines().collect();
        let timing_index = lines
            .iter()
            .position(|line| line.contains("-->"))
            .expect("each output block has a timing line");
        assert!(
            timing_index <= 1,
            "output blocks have at most one identifier line"
        );

        if timing_index == 1 {
            assert!(
                identifiers.insert(lines[0].to_string()),
                "duplicate cue identifier"
            );
        }

        let timing_parts: Vec<&str> = lines[timing_index].split_whitespace().collect();
        assert_eq!(
            timing_parts.len(),
            3,
            "output timing lines carry no settings"
        );
        let start = parse_timestamp(timing_parts[0]).expect("valid output start");
        let end = parse_timestamp(timing_parts[2]).expect("valid output end");
        assert!(end > start, "output cue end is after its start");
        assert!(
            start >= previous_start,
            "output cues are ordered by start time"
        );
        previous_start = start;

        for payload_line in &lines[timing_index + 1..] {
            assert!(
                !payload_line.contains("-->"),
                "payload contains a raw cue arrow"
            );
        }
    }
}

#[test]
fn converts_two_basic_srt_cues() {
    let result = convert_ok(
        "1\n00:00:01,000 --> 00:00:03,500\nHello\n\n2\n00:00:04,000 --> 00:00:06,250\nWorld\n",
    );
    assert_eq!(result.cue_count, 2);
    assert_eq!(result.skipped_blocks, 0);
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
    assert_eq!(result.skipped_blocks, 1);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("no timing line")));
}

#[test]
fn counts_each_kind_of_skipped_block() {
    let result = convert_ok(
        "stray\n\n1\n00:00:0x,000 --> 00:00:02,000\nBad time\n\n2\n00:00:02,000 --> 00:00:01,000\nReverse\n\n3\n00:00:01,000 --> 00:00:02,000\n\n4\n00:00:03,000 --> 00:00:04,000\nValid\n",
    );
    assert_eq!(result.cue_count, 1);
    assert_eq!(result.skipped_blocks, 4);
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
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<font color=\"red\">Hello</font>\n");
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
fn decodes_full_html_entities_before_safe_vtt_output() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n&copy; &lrm; &#169; &#xA9;\n");
    assert!(result.output.contains("© ‎ © ©"));
}

#[test]
fn escapes_cue_arrows_in_vtt_payloads() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nbefore --> after\n");
    assert!(result.output.contains("before --&gt; after"));
}

#[test]
fn repairs_unclosed_simple_markup() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<i><b>Hello\n");
    assert!(result.output.contains("<i><b>Hello</b></i>"));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("markup was normalized")));
}

#[test]
fn normalizes_overlapping_simple_markup_into_valid_nesting() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<i><b>Hello</i> there</b>\n");
    assert!(result.output.contains("<i><b>Hello</b></i> there"));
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
fn detects_overlapping_cues_without_reordering_ordered_cues() {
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
fn normalizes_out_of_order_cues_by_start_time() {
    let result = convert_ok(
        "1\n00:00:05,000 --> 00:00:06,000\nLate\n\n2\n00:00:01,000 --> 00:00:02,000\nEarly\n",
    );
    assert!(result.output.find("Early").unwrap() < result.output.find("Late").unwrap());
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("order was normalized")));
}

#[test]
fn drops_duplicate_identifiers_after_first_use() {
    let result = convert_ok(
        "1\n00:00:01,000 --> 00:00:02,000\nOne\n\n1\n00:00:03,000 --> 00:00:04,000\nTwo\n",
    );
    assert_eq!(result.output.lines().filter(|line| *line == "1").count(), 1);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("Duplicate cue identifiers")));
}

#[test]
fn converts_html_breaks_to_real_line_breaks() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nOne<br>Two<br/>\n");
    assert!(result.output.contains("One\nTwo"));
}

#[test]
fn keeps_unknown_angle_bracket_text_visible() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\n<laughs> softly\n");
    assert!(result.output.contains("&lt;laughs&gt; softly"));
}

#[test]
fn recovers_numbered_srt_cues_when_blank_lines_are_missing() {
    let result = convert_ok(
        "1\n00:00:01,000 --> 00:00:02,000\nOne\n2\n00:00:03,000 --> 00:00:04,000\nTwo\n",
    );
    assert_eq!(result.cue_count, 2);
    assert!(result.output.contains("One"));
    assert!(result.output.contains("Two"));
}

#[test]
fn recovers_unnumbered_srt_cues_when_blank_lines_are_missing() {
    let result =
        convert_ok("00:00:01,000 --> 00:00:02,000\nOne\n00:00:03,000 --> 00:00:04,000\nTwo\n");
    assert_eq!(result.cue_count, 2);
}

#[test]
fn separates_a_malformed_cue_that_starts_without_a_blank_line() {
    let result = convert_ok(
        "1\n00:00:01,000 --> 00:00:02,000\nOne\n2\n00:00:0x,000 --> 00:00:04,000\nBad\n3\n00:00:05,000 --> 00:00:06,000\nThree\n",
    );
    assert_eq!(result.cue_count, 2);
    assert_eq!(result.skipped_blocks, 1);
    assert!(result.output.contains("One"));
    assert!(result.output.contains("Three"));
    assert!(!result.output.contains("Bad"));
}

#[test]
fn rejects_instead_of_truncating_fractions_longer_than_milliseconds() {
    let error = convert("1\n00:00:01,000 --> 00:00:02,0001\nBroken\n").unwrap_err();
    assert!(error.contains("No valid SRT cues"));
}

#[test]
fn rejects_absurdly_large_timestamps() {
    let error =
        convert("1\n99999999999:00:00,000 --> 99999999999:00:01,000\nBroken\n").unwrap_err();
    assert!(error.contains("No valid SRT cues"));
}

#[test]
fn rejects_vertical_tab_timestamp_whitespace() {
    let error = convert("1\n\u{000b}00:00:01,000 --> 00:00:02,000\nBroken\n").unwrap_err();
    assert!(error.contains("No valid SRT cues"));
}

#[test]
fn rejects_input_above_the_local_size_limit() {
    let input = "a".repeat(MAX_INPUT_BYTES + 1);
    let error = convert(&input).unwrap_err();
    assert!(error.contains("local conversion limit"));
}

#[test]
fn converts_vtt_to_numbered_srt() {
    let result = convert_vtt_ok("WEBVTT\n\nintro\n00:00:01.000 --> 00:00:03.500\nHello\n\n00:00:04.000 --> 00:00:05.000\nWorld\n");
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
    let result = convert_vtt_ok("WEBVTT\n\n00:00:01.000 --> 00:00:03.000 line:80% align:center\n<v Speaker><c.note>Hello</c></v> &amp; &#39;goodbye&#39;\n");
    assert!(result.output.contains("Hello & 'goodbye'"));
    assert!(!result.output.contains("<v"));
    assert!(result
        .dropped_features
        .iter()
        .any(|feature| feature.contains("cue settings")));
    assert!(result
        .dropped_features
        .iter()
        .any(|feature| feature.contains("WebVTT-only markup")));
}

#[test]
fn decodes_named_vtt_entities_to_unicode_for_srt() {
    let result =
        convert_vtt_ok("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n&copy; &lrm; &#169; &#xA9;\n");
    assert!(result.output.contains("© ‎ © ©"));
}

#[test]
fn converts_nonstandard_vtt_breaks_to_srt_line_breaks() {
    let result = convert_vtt_ok("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOne<br>Two\n");
    assert!(result.output.contains("One\nTwo"));
    assert!(!result.output.contains("OneTwo"));
}

#[test]
fn skips_real_vtt_metadata_without_counting_it_as_malformed() {
    let result = convert_vtt_ok(
        "WEBVTT\n\nNOTE comment\nmore\n\nSTYLE\n::cue { color: red }\n\nREGION\nid:fred\n\n00:00:01.000 --> 00:00:02.000\nHello\n",
    );
    assert_eq!(result.cue_count, 1);
    assert_eq!(result.skipped_blocks, 0);
    assert!(result
        .dropped_features
        .iter()
        .any(|feature| feature.contains("metadata blocks (3 blocks)")));
}

#[test]
fn does_not_treat_note_like_words_as_metadata() {
    let result = convert_vtt_ok("WEBVTT\n\nNOTEBOOK\n\n00:00:01.000 --> 00:00:02.000\nHello\n");
    assert_eq!(result.skipped_blocks, 1);
    assert!(result
        .dropped_features
        .iter()
        .all(|feature| !feature.contains("metadata blocks")));
}

#[test]
fn does_not_treat_notes_containing_arrows_as_metadata() {
    let result = convert_vtt_ok("WEBVTT\n\nNOTE a --> b\n\n00:00:01.000 --> 00:00:02.000\nHello\n");
    assert_eq!(result.skipped_blocks, 1);
}

#[test]
fn accepts_vtt_header_metadata_lines() {
    let result = convert_vtt_ok("WEBVTT - file metadata\nKind: captions\nLanguage: en\n\n00:00:01.000 --> 00:00:02.000\nHello\n");
    assert_eq!(result.cue_count, 1);
    assert!(!result.output.contains("Kind: captions"));
}

#[test]
fn recovers_vtt_cues_when_blank_lines_are_missing() {
    let result = convert_vtt_ok(
        "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOne\n00:00:03.000 --> 00:00:04.000\nTwo\n",
    );
    assert_eq!(result.cue_count, 2);
    assert!(result.output.contains("One"));
    assert!(result.output.contains("Two"));
}

#[test]
fn accepts_real_world_non_padded_vtt_timestamps() {
    let result = convert_vtt_ok("WEBVTT\n\n0:0:1.0 --> 0:0:2.50\nHello\n");
    assert!(result.output.contains("00:00:01,000 --> 00:00:02,500"));
}

#[test]
fn normalizes_out_of_order_vtt_cues_by_start_time() {
    let result = convert_vtt_ok(
        "WEBVTT\n\n00:00:05.000 --> 00:00:06.000\nLate\n\n00:00:01.000 --> 00:00:02.000\nEarly\n",
    );
    assert!(result.output.find("Early").unwrap() < result.output.find("Late").unwrap());
}

#[test]
fn vtt_output_round_trips_hostile_text_back_to_srt() {
    let source = "1\n00:00:01,000 --> 00:00:02,000\n2 < 3 & 4 > 3 and --> here ©\n";
    let vtt = convert_ok(source).output;
    let round_tripped = convert_vtt_ok(&vtt);
    assert!(round_tripped
        .output
        .contains("2 < 3 & 4 > 3 and --> here ©"));
}

#[test]
fn repeated_breaks_do_not_create_blank_lines_inside_vtt_cues() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nOne<br><br>Two\n");
    assert!(result.output.contains("One\nTwo"));
    assert!(!result.output.contains("One\n\nTwo"));
}

#[test]
fn malformed_adversarial_inputs_do_not_panic() {
    let pieces = [
        "WEBVTT",
        "NOTE",
        "STYLE",
        "REGION",
        "-->",
        "00:00:01,000",
        "00:00:02.000",
        "<i>",
        "</i>",
        "<script>",
        "&amp;",
        "&copy;",
        "\0",
        "\u{feff}",
        "\r",
        "\n",
        "99999999999:00:00,000",
        "text",
        "1",
        " ",
    ];
    let mut state = 0x9e3779b9_u32;

    for _ in 0..240 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let mut input = String::new();
        for index in 0..24 {
            input.push_str(pieces[(state as usize + index * 7) % pieces.len()]);
            input.push(if index % 3 == 0 { '\n' } else { ' ' });
        }
        let _ = convert(&input);
        let _ = convert_vtt_to_srt(&input);
    }
}

#[test]
fn null_characters_are_replaced_before_conversion() {
    let result = convert_ok("1\n00:00:01,000 --> 00:00:02,000\nBefore\0after\n");
    assert!(result.output.contains("Before�after"));
    assert!(!result.output.contains('\0'));
}

#[test]
fn converts_known_good_srt_fixture() {
    let result = convert(include_str!("../../../fixtures/known-good.srt"))
        .expect("known-good SRT fixture should convert");
    assert_valid_vtt_shape(&result.output);
    assert_eq!(result.cue_count, 10);
    assert!(result.output.starts_with("WEBVTT"));
    assert!(result.output.contains("00:00:30.500"));
}

#[test]
fn converts_known_good_vtt_fixture() {
    let result = convert_vtt_to_srt(include_str!("../../../fixtures/known-good.vtt"))
        .expect("known-good VTT fixture should convert");
    assert_eq!(result.cue_count, 10);
    assert!(!result.output.contains("WEBVTT"));
    assert!(result.output.contains("00:00:30,500"));
}


fn convert_between(input: &str, input_format: &str, output_format: &str) -> ConversionSuccess {
    convert_subtitles(input, input_format, output_format, 0, "").expect("format fixture should convert")
}

#[test]
fn detects_structural_formats_before_filename_hints() {
    assert_eq!(detect_subtitle_format("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHi\n", "wrong.srt").format, Some("vtt"));
    assert_eq!(detect_subtitle_format("1\n00:00:01,000 --> 00:00:02,000\nHi\n", "").format, Some("srt"));
    assert_eq!(detect_subtitle_format("0:00:01.000,0:00:02.000\nHi\n", "").format, Some("sbv"));
    assert_eq!(detect_subtitle_format("<tt><body><div><p begin=\"1s\" end=\"2s\">Hi</p></div></body></tt>", "").format, Some("ttml"));
    assert_eq!(detect_subtitle_format("[Script Info]\nTitle: x\n\n[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi\n", "").format, Some("ass"));
}

#[test]
fn converts_sbv_to_vtt_and_back() {
    let input = "0:00:01.000,0:00:02.500\nHello <i>there</i>\n\n0:00:04.000,0:00:05.000\nWorld\n";
    let vtt = convert_between(input, "sbv", "vtt");
    assert_eq!(vtt.cue_count, 2);
    assert!(vtt.output.contains("00:00:01.000 --> 00:00:02.500\nHello <i>there</i>"));
    let sbv = convert_between(input, "sbv", "sbv");
    assert!(sbv.output.contains("0:00:01.000,0:00:02.500\nHello there"));
    assert!(sbv.dropped_features.iter().any(|feature| feature.contains("SBV plain text")));
}

#[test]
fn recovers_sbv_cues_when_blank_lines_are_missing() {
    let result = convert_between(
        "0:00:01.000,0:00:02.000\nOne\n0:00:03.000,0:00:04.000\nTwo\n",
        "sbv",
        "srt",
    );
    assert_eq!(result.cue_count, 2);
    assert!(result.output.contains("One"));
    assert!(result.output.contains("Two"));
}

#[test]
fn converts_ttml_to_srt_with_simple_style_and_breaks() {
    let input = r#"<?xml version="1.0"?><tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling"><body><div><p begin="00:00:01.000" end="00:00:03.500">Hello <span tts:fontStyle="italic">there</span><br/>World &amp; friends</p><p begin="4s" end="5.5s">Offset times</p></div></body></tt>"#;
    let result = convert_between(input, "ttml", "srt");
    assert_eq!(result.cue_count, 2);
    assert!(result.output.contains("00:00:01,000 --> 00:00:03,500"));
    assert!(result.output.contains("Hello <i>there</i>\nWorld & friends"));
    assert!(result.output.contains("00:00:04,000 --> 00:00:05,500"));
}

#[test]
fn converts_ttml_referenced_styles_to_ttml_output() {
    let input = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling"><head><styling><style xml:id="em" tts:fontStyle="italic"/></styling></head><body><div><p begin="1s" end="2s"><span style="em">Hello</span></p></div></body></tt>"#;
    let result = convert_between(input, "ttml", "ttml");
    assert_eq!(result.cue_count, 1);
    assert!(result.output.contains("<span tts:fontStyle=\"italic\">Hello</span>"));
}

#[test]
fn converts_ass_to_vtt_preserving_simple_override_markup() {
    let input = "[Script Info]\nTitle: x\nScriptType: v4.00+\n\n[V4+ Styles]\nStyle: Default,Arial,20,0,0,0,0,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello {\\i1}there{\\i0}\\NWorld\n";
    let result = convert_between(input, "ass", "vtt");
    assert_eq!(result.cue_count, 1);
    assert!(result.output.contains("Hello <i>there</i>\nWorld"));
    assert!(result.dropped_features.iter().any(|feature| feature.contains("ASS/SSA styling")));
}

#[test]
fn converts_vtt_to_ass_and_reports_centisecond_rounding() {
    let result = convert_between("WEBVTT\n\n00:00:01.005 --> 00:00:02.505\n<b>Hello</b>\n", "vtt", "ass");
    assert!(result.output.contains("Dialogue: 0,0:00:01.01,0:00:02.51,Default,,0,0,0,,{\\b1}Hello{\\b0}"));
    assert!(result.dropped_features.iter().any(|feature| feature.contains("centisecond")));
}

#[test]
fn converts_vtt_to_ssa_event_shape() {
    let result = convert_between("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n", "vtt", "ssa");
    assert!(result.output.contains("ScriptType: v4.00\n"));
    assert!(result.output.contains("Dialogue: Marked=0,0:00:01.00,0:00:02.00"));
}

#[test]
fn shifts_cues_later_and_earlier_with_zero_clamping() {
    let input = "1\n00:00:01,000 --> 00:00:02,500\nHello\n";
    let later = convert_subtitles(input, "srt", "vtt", 1_250, "").expect("shift later");
    assert!(later.output.contains("00:00:02.250 --> 00:00:03.750"));
    let earlier = convert_subtitles(input, "srt", "vtt", -1_500, "").expect("shift earlier");
    assert!(earlier.output.contains("00:00:00.000 --> 00:00:01.000"));
    assert!(earlier.warnings.iter().any(|warning| warning.contains("crossed zero")));
}

#[test]
fn drops_cues_that_shift_entirely_before_zero() {
    let input = "1\n00:00:00,500 --> 00:00:01,000\nGone\n\n2\n00:00:03,000 --> 00:00:04,000\nKept\n";
    let result = convert_subtitles(input, "srt", "vtt", -2_000, "").expect("shift backward");
    assert_eq!(result.cue_count, 1);
    assert!(result.output.contains("Kept"));
    assert!(!result.output.contains("Gone"));
    assert!(result.warnings.iter().any(|warning| warning.contains("moved entirely before zero")));
}


#[test]
fn converts_known_good_sbv_fixture() {
    let result = convert_between(include_str!("../../../fixtures/known-good.sbv"), "sbv", "vtt");
    assert_eq!(result.cue_count, 5);
    assert!(result.output.contains("00:00:30.500 --> 00:00:33.000"));
    assert!(result.output.contains("Then a <i>voice</i> becomes a waveform."));
}

#[test]
fn converts_known_good_ttml_fixture() {
    let result = convert_between(include_str!("../../../fixtures/known-good.ttml"), "ttml", "srt");
    assert_eq!(result.cue_count, 5);
    assert!(result.output.contains("00:00:30,500 --> 00:00:33,000"));
    assert!(result.output.contains("Then a <i>voice</i> becomes a waveform."));
    assert!(result.output.contains("Timing turns that motion\ninto structured lines."));
}

#[test]
fn converts_known_good_ass_fixture() {
    let result = convert_between(include_str!("../../../fixtures/known-good.ass"), "ass", "vtt");
    assert_eq!(result.cue_count, 5);
    assert!(result.output.contains("00:00:30.500 --> 00:00:33.000"));
    assert!(result.output.contains("Then a <i>voice</i> becomes a waveform."));
    assert!(result.output.contains("<b>Accessible captions</b> carry the meaning forward."));
}


#[test]
fn generated_ttml_is_well_formed_xml() {
    let result = convert_between(include_str!("../../../fixtures/known-good.sbv"), "sbv", "ttml");
    let mut reader = quick_xml::Reader::from_str(&result.output);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(error) => panic!("generated TTML is not well-formed: {error}"),
        }
    }
}

#[test]
fn malformed_sbv_lines_are_skipped_with_warnings() {
    let result = convert_between("stray text\n0:00:01.000,0:00:02.000\nValid\n\n0:00:03.000,not-a-time\nBad\n", "sbv", "srt");
    assert_eq!(result.cue_count, 1);
    assert!(result.skipped_blocks >= 1);
    assert!(result.warnings.iter().any(|warning| warning.contains("non-timing")));
}

#[test]
fn malformed_ttml_keeps_cues_recovered_before_the_error() {
    let input = "<tt><body><div><p begin=\"1s\" end=\"2s\">Recovered</p><p begin=\"3s\" end=\"4s\">Broken";
    let result = convert_between(input, "ttml", "vtt");
    assert_eq!(result.cue_count, 2);
    assert!(result.warnings.iter().any(|warning| warning.contains("not closed cleanly") || warning.contains("malformed")));
}

#[test]
fn malformed_ass_dialogue_rows_are_skipped() {
    let input = "[Script Info]\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,bad,0:00:02.00,Default,,0,0,0,,Broken\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Valid\n";
    let result = convert_between(input, "ass", "srt");
    assert_eq!(result.cue_count, 1);
    assert_eq!(result.skipped_blocks, 1);
    assert!(result.output.contains("Valid"));
}

#[test]
fn vtt_voice_and_cue_settings_survive_same_format_output() {
    let input = "WEBVTT\n\ncue-one\n00:00:01.000 --> 00:00:03.000 line:80% position:10% align:end\n<v Ana>Hello there</v>\n";
    let result = convert_between(input, "vtt", "vtt");
    assert!(result.output.contains("line:80% position:10% align:end"));
    assert!(result.output.contains("<v Ana>Hello there</v>"));
    assert!(!result.dropped_features.iter().any(|feature| feature.contains("cue settings")));
}

#[test]
fn vtt_speaker_and_alignment_translate_to_ass() {
    let input = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000 align:end\n<v Ana>Hello there</v>\n";
    let result = convert_between(input, "vtt", "ass");
    assert!(result.output.contains(",Ana,"), "{}", result.output);
    assert!(result.output.contains("{\\an3}Hello there"), "{}", result.output);
}

#[test]
fn ass_event_metadata_and_alignment_survive_ass_output() {
    let input = "[Script Info]\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 2,0:00:01.00,0:00:03.00,Signs,Mara,15,20,30,Scroll up;25;30;40,{\\an7}Hello\n";
    let result = convert_between(input, "ass", "ass");
    assert!(result.output.contains("Dialogue: 2,0:00:01.00,0:00:03.00,Signs,Mara,15,20,30,Scroll up;25;30;40,{\\an1}Hello"), "{}", result.output);
}

#[test]
fn ass_speaker_and_alignment_translate_to_vtt() {
    let input = "[Script Info]\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Default,Mara,0,0,0,,{\\an8}Hello\n";
    let result = convert_between(input, "ass", "vtt");
    assert!(result.output.contains("align:center"));
    assert!(result.output.contains("<v Mara>Hello</v>"), "{}", result.output);
}

#[test]
fn ttml_agent_and_text_alignment_translate_to_vtt() {
    let input = "<tt xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\"><body><div><p begin=\"1s\" end=\"3s\" ttm:agent=\"Ana\" tts:textAlign=\"right\">Hello</p></div></body></tt>";
    let result = convert_between(input, "ttml", "vtt");
    assert!(result.output.contains("align:end"), "{}", result.output);
    assert!(result.output.contains("<v Ana>Hello</v>"), "{}", result.output);
}

#[test]
fn speaker_and_alignment_loss_is_reported_for_plain_formats() {
    let input = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000 align:center\n<v Ana>Hello</v>\n";
    let result = convert_between(input, "vtt", "srt");
    assert!(result.dropped_features.iter().any(|feature| feature.contains("Speaker identity")));
    assert!(result.dropped_features.iter().any(|feature| feature.contains("Cue alignment")));
}


#[test]
fn cue_editor_serialization_preserves_fidelity_metadata() {
    let cues = r#"[{"identifier":"cue-one","startMs":1000,"endMs":3000,"text":"Hello","speaker":"Ana","alignment":"end","vttSettings":"line:80% position:10% align:end","assLayer":"2","assStyle":"Signs","assMarginL":"15","assMarginR":"20","assMarginV":"30","assEffect":"fx"}]"#;
    let vtt = serialize_cues_with_document_json(cues, "vtt", None).expect("serialize vtt cues");
    assert!(vtt.contains("line:80% position:10% align:end"), "{vtt}");
    assert!(vtt.contains("<v Ana>Hello</v>"), "{vtt}");
    let ass = serialize_cues_with_document_json(cues, "ass", None).expect("serialize ass cues");
    assert!(ass.contains("Dialogue: 2,0:00:01.00,0:00:03.00,Signs,Ana,15,20,30,fx,{\\an3}Hello"), "{ass}");
}


#[test]
fn ttml_referenced_text_alignment_translates_to_vtt() {
    let input = r#"<tt xmlns:tts="http://www.w3.org/ns/ttml#styling"><head><styling><style xml:id="centered" tts:textAlign="center"/></styling></head><body><div><p begin="1s" end="3s" style="centered">Hello</p></div></body></tt>"#;
    let result = convert_between(input, "ttml", "vtt");
    assert!(result.output.contains("align:center"), "{}", result.output);
}

#[test]
fn vtt_header_and_metadata_blocks_survive_same_format_output() {
    let input = "WEBVTT - archived capture\n\nNOTE generated by a trusted encoder\nkeep this provenance\n\nSTYLE\n::cue { color: lime; }\n\ncue-one\n00:00:01.000 --> 00:00:03.000 line:80%\nHello\n";
    let result = convert_between(input, "vtt", "vtt");
    assert!(result.output.starts_with("WEBVTT - archived capture"), "{}", result.output);
    assert!(result.output.contains("NOTE generated by a trusted encoder\nkeep this provenance"), "{}", result.output);
    assert!(result.output.contains("STYLE\n::cue { color: lime; }"), "{}", result.output);
    assert!(result.output.contains("cue-one\n00:00:01.000 --> 00:00:03.000 line:80%"), "{}", result.output);
    assert!(!result.dropped_features.iter().any(|feature| feature.contains("metadata blocks")));
}

#[test]
fn ass_script_info_and_style_tables_survive_same_format_output() {
    let input = "[Script Info]\nTitle: Important archival capture\nScriptType: v4.00+\nWrapStyle: 0\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Signs,Helvetica,24,&H00FFFF00,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,8,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Signs,Mara,15,20,30,,Hello\n";
    let result = convert_between(input, "ass", "ass");
    assert!(result.output.contains("Title: Important archival capture"), "{}", result.output);
    assert!(result.output.contains("Style: Signs,Helvetica,24"), "{}", result.output);
    assert!(result.output.contains("Dialogue: 0,0:00:01.00,0:00:03.00,Signs,Mara,15,20,30,,Hello"), "{}", result.output);
    assert!(!result.dropped_features.iter().any(|feature| feature.contains("styling definitions")));
}

#[test]
fn ttml_head_styles_and_cue_references_survive_same_format_output() {
    let input = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><head><styling><style xml:id="em" tts:fontStyle="italic" tts:textAlign="center"/></styling><layout><region xml:id="lower" tts:origin="10% 80%"/></layout></head><body><div><p begin="1s" end="3s" style="em" region="lower" ttm:agent="Ana">Hello</p></div></body></tt>"#;
    let result = convert_between(input, "ttml", "ttml");
    assert!(result.output.contains("<style xml:id=\"em\""), "{}", result.output);
    assert!(result.output.contains("<region xml:id=\"lower\""), "{}", result.output);
    assert!(result.output.contains("style=\"em\""), "{}", result.output);
    assert!(result.output.contains("region=\"lower\""), "{}", result.output);
    assert!(result.output.contains("tts:textAlign=\"center\""), "{}", result.output);
}

#[test]
fn document_metadata_survives_cue_editor_serialization() {
    let input = "WEBVTT - archived capture\n\nNOTE provenance\n\n00:00:01.000 --> 00:00:03.000 line:80%\nHello\n";
    let converted = convert_between(input, "vtt", "vtt");
    let document = serde_json::to_string(&converted.document).expect("document json");
    let cues = r#"[{"identifier":null,"startMs":1000,"endMs":3000,"text":"Edited","vttSettings":"line:80%"}]"#;
    let output = super::serialize_cues_with_document_json(cues, "vtt", Some(&document)).expect("serialize with document");
    assert!(output.starts_with("WEBVTT - archived capture"), "{output}");
    assert!(output.contains("NOTE provenance"), "{output}");
    assert!(output.contains("Edited"), "{output}");
}
