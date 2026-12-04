use serde::Serialize;

use super::timestamps::parse_timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubtitleFormat {
    Srt,
    Vtt,
    Sbv,
    Ttml,
    Ass,
    Ssa,
}

impl SubtitleFormat {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "srt" | "subrip" => Some(Self::Srt),
            "vtt" | "webvtt" => Some(Self::Vtt),
            "sbv" => Some(Self::Sbv),
            "ttml" | "dfxp" | "xml" => Some(Self::Ttml),
            "ass" => Some(Self::Ass),
            "ssa" => Some(Self::Ssa),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Sbv => "sbv",
            Self::Ttml => "ttml",
            Self::Ass => "ass",
            Self::Ssa => "ssa",
        }
    }

    pub(crate) fn supports_identifiers(self) -> bool {
        matches!(self, Self::Vtt)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectionResult {
    pub ok: bool,
    pub format: Option<&'static str>,
    pub confidence: &'static str,
    pub reason: String,
}

pub(crate) fn detect_format(input: &str, filename: Option<&str>) -> DetectionResult {
    let normalized = input
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let trimmed = normalized.trim_start();
    if trimmed.is_empty() {
        return detection(None, "low", "The input is empty.");
    }

    let extension = filename
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, extension)| extension.to_ascii_lowercase());

    if trimmed.starts_with("WEBVTT")
        && trimmed[6..]
            .chars()
            .next()
            .is_none_or(|character| matches!(character, ' ' | '\t' | '\n'))
    {
        return detection(Some(SubtitleFormat::Vtt), "high", "Found a WEBVTT header.");
    }

    let first_xml = trimmed.chars().take(2_000).collect::<String>().to_ascii_lowercase();
    if first_xml.contains("<tt") && (first_xml.contains("begin=") || normalized.contains("begin=")) {
        return detection(Some(SubtitleFormat::Ttml), "high", "Found a timed TTML <tt> document.");
    }

    let first_text = trimmed.chars().take(2_000).collect::<String>().to_ascii_lowercase();
    if first_text.contains("[script info]") && normalized.to_ascii_lowercase().contains("dialogue:") {
        let format = if first_text.contains("[v4 styles]") || extension.as_deref() == Some("ssa") {
            SubtitleFormat::Ssa
        } else {
            SubtitleFormat::Ass
        };
        return detection(Some(format), "high", "Found SubStation Alpha sections and Dialogue events.");
    }

    let mut arrow_lines = 0usize;
    let mut comma_fraction_arrows = 0usize;
    let mut dot_fraction_arrows = 0usize;
    let mut numbered_arrows = 0usize;
    let mut sbv_lines = 0usize;
    let mut previous_line = "";

    for line in normalized.lines().take(240) {
        let line = line.trim();
        if line.contains("-->") {
            if let Some((start, remainder)) = line.split_once("-->") {
                if let Some(end) = remainder.split_whitespace().next() {
                    if parse_timestamp(start).is_some() && parse_timestamp(end).is_some() {
                        arrow_lines += 1;
                        if start.contains(',') || end.contains(',') {
                            comma_fraction_arrows += 1;
                        }
                        if start.contains('.') || end.contains('.') {
                            dot_fraction_arrows += 1;
                        }
                        if !previous_line.is_empty()
                            && previous_line.chars().all(|character| character.is_ascii_digit())
                        {
                            numbered_arrows += 1;
                        }
                    }
                }
            }
        } else if looks_like_sbv_timing(line) {
            sbv_lines += 1;
        }
        previous_line = line;
    }

    if sbv_lines > 0 && arrow_lines == 0 {
        return detection(
            Some(SubtitleFormat::Sbv),
            if sbv_lines > 1 { "high" } else { "medium" },
            "Found comma-separated SBV timing lines without cue arrows.",
        );
    }

    if arrow_lines > 0 {
        let format = if comma_fraction_arrows > dot_fraction_arrows || numbered_arrows > 0 {
            SubtitleFormat::Srt
        } else if dot_fraction_arrows > 0 {
            SubtitleFormat::Vtt
        } else {
            match extension.as_deref() {
                Some("vtt") => SubtitleFormat::Vtt,
                Some("srt") => SubtitleFormat::Srt,
                _ if numbered_arrows > 0 => SubtitleFormat::Srt,
                _ => SubtitleFormat::Vtt,
            }
        };
        let confidence = if numbered_arrows > 0 || comma_fraction_arrows != dot_fraction_arrows {
            "medium"
        } else {
            "low"
        };
        let reason = if confidence == "low" {
            "Timestamp arrows are present, but SRT and WebVTT look similar without a header or cue numbers."
        } else {
            "Found cue timestamp arrows."
        };
        return detection(Some(format), confidence, reason);
    }

    match extension.as_deref().and_then(SubtitleFormat::parse) {
        Some(format) => detection(
            Some(format),
            "low",
            "No structural signature was clear; using the filename extension as a hint.",
        ),
        None => detection(
            None,
            "low",
            "No supported subtitle structure was recognized. Choose the source format manually.",
        ),
    }
}

fn looks_like_sbv_timing(line: &str) -> bool {
    let Some((start, end)) = line.split_once(',') else {
        return false;
    };
    !end.contains(',')
        && parse_timestamp(start).is_some()
        && parse_timestamp(end).is_some()
        && start.trim().contains(':')
        && end.trim().contains(':')
}

fn detection(format: Option<SubtitleFormat>, confidence: &'static str, reason: &str) -> DetectionResult {
    DetectionResult {
        ok: true,
        format: format.map(SubtitleFormat::as_str),
        confidence,
        reason: reason.to_string(),
    }
}
