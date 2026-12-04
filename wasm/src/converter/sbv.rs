use super::model::{push_warning, Cue, ParsedSubtitles};
use super::timestamps::parse_timestamp;

pub(crate) fn parse_sbv(normalized: &str) -> ParsedSubtitles {
    let mut parsed = ParsedSubtitles::default();
    let mut timing: Option<(usize, u64, u64)> = None;
    let mut text_lines: Vec<&str> = Vec::new();
    let mut stray_lines = 0usize;

    fn flush(
        parsed: &mut ParsedSubtitles,
        timing: &mut Option<(usize, u64, u64)>,
        text_lines: &mut Vec<&str>,
    ) {
        let Some((start_line, start_ms, end_ms)) = timing.take() else {
            return;
        };
        if end_ms <= start_ms {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The SBV cue starting at line {start_line} was skipped because its end time is not after its start time."),
            );
            text_lines.clear();
            return;
        }
        let raw_text = text_lines.join("\n").trim_matches('\n').to_string();
        text_lines.clear();
        if raw_text.trim().is_empty() {
            parsed.skipped_blocks += 1;
            push_warning(
                &mut parsed.warnings,
                format!("The SBV cue starting at line {start_line} was skipped because it has no caption text."),
            );
            return;
        }
        parsed.cues.push(Cue {
            identifier: None,
            start_ms,
            end_ms,
            text: raw_text,
            ..Cue::default()
        });
    }

    for (index, line) in normalized.lines().enumerate() {
        let line_number = index + 1;
        if line.trim().is_empty() {
            flush(&mut parsed, &mut timing, &mut text_lines);
            continue;
        }

        if let Some((start_ms, end_ms)) = parse_sbv_timing_line(line) {
            flush(&mut parsed, &mut timing, &mut text_lines);
            timing = Some((line_number, start_ms, end_ms));
            continue;
        }

        if timing.is_some() {
            text_lines.push(line);
        } else {
            stray_lines += 1;
        }
    }
    flush(&mut parsed, &mut timing, &mut text_lines);

    if stray_lines > 0 {
        parsed.skipped_blocks += 1;
        push_warning(
            &mut parsed.warnings,
            format!("{} non-timing line{} before the first SBV cue were skipped.", stray_lines, if stray_lines == 1 { "" } else { "s" }),
        );
    }

    parsed
}

fn parse_sbv_timing_line(line: &str) -> Option<(u64, u64)> {
    let line = line.trim();
    if line.contains("-->") {
        return None;
    }
    let (start, end) = line.split_once(',')?;
    if end.contains(',') {
        return None;
    }
    let start_ms = parse_timestamp(start)?;
    let end_ms = parse_timestamp(end)?;
    (start.trim().contains(':') && end.trim().contains(':')).then_some((start_ms, end_ms))
}
