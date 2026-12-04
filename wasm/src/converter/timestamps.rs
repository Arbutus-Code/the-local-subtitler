use super::model::MAX_TIMESTAMP_MS;

pub(crate) fn parse_timing_line(line: &str) -> Option<(u64, u64, bool)> {
    let (start_raw, remainder) = line.split_once("-->")?;
    let mut end_parts = remainder
        .split(is_timing_whitespace)
        .filter(|part| !part.is_empty());
    let end_raw = end_parts.next()?;
    let has_extra_settings = end_parts.next().is_some();
    let start_ms = parse_timestamp(start_raw)?;
    let end_ms = parse_timestamp(end_raw)?;
    Some((start_ms, end_ms, has_extra_settings))
}

pub(crate) fn parse_timestamp(raw: &str) -> Option<u64> {
    let normalized = trim_timing_whitespace(raw).replace(',', ".");
    let (time_part, fraction_part) = match normalized.split_once('.') {
        Some((time, fraction)) => (time, fraction),
        None => (normalized.as_str(), ""),
    };

    if fraction_part.len() > 3
        || (!fraction_part.is_empty()
            && !fraction_part
                .chars()
                .all(|character| character.is_ascii_digit()))
    {
        return None;
    }

    let parts: Vec<&str> = time_part.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [minutes, seconds] => (0_u64, parse_digits(minutes, 2)?, parse_digits(seconds, 2)?),
        [hours, minutes, seconds] => (
            parse_digits(hours, 10)?,
            parse_digits(minutes, 2)?,
            parse_digits(seconds, 2)?,
        ),
        _ => return None,
    };

    if minutes >= 60 || seconds >= 60 {
        return None;
    }

    let milliseconds = if fraction_part.is_empty() {
        0
    } else {
        let mut digits = fraction_part.chars().collect::<String>();
        while digits.len() < 3 {
            digits.push('0');
        }
        digits.parse::<u64>().ok()?
    };

    let total = hours
        .checked_mul(3_600_000)?
        .checked_add(minutes.checked_mul(60_000)?)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(milliseconds)?;

    (total <= MAX_TIMESTAMP_MS).then_some(total)
}

fn parse_digits(raw: &str, maximum_length: usize) -> Option<u64> {
    if raw.is_empty()
        || raw.len() > maximum_length
        || !raw.chars().all(|character| character.is_ascii_digit())
    {
        return None;
    }
    raw.parse::<u64>().ok()
}

fn trim_timing_whitespace(raw: &str) -> &str {
    raw.trim_matches(is_timing_whitespace)
}

fn is_timing_whitespace(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\x0c')
}

pub(crate) fn looks_like_timing_line(line: &str) -> bool {
    let Some((start_raw, remainder)) = line.split_once("-->") else {
        return false;
    };
    let Some(end_raw) = remainder
        .split(is_timing_whitespace)
        .find(|part| !part.is_empty())
    else {
        return false;
    };
    looks_like_timestamp(start_raw) && looks_like_timestamp(end_raw)
}

fn looks_like_timestamp(raw: &str) -> bool {
    let trimmed = trim_timing_whitespace(raw);
    trimmed
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit())
        && trimmed.contains(':')
        && trimmed.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, ':' | '.' | ',')
        })
}

pub(crate) fn format_vtt_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let milliseconds = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{milliseconds:03}")
}

pub(crate) fn format_srt_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let milliseconds = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{milliseconds:03}")
}

pub(crate) fn parse_ass_timestamp(raw: &str) -> Option<u64> {
    let normalized = raw.trim_matches(|character| matches!(character, ' ' | '\t' | '\x0c'));
    let (time_part, fraction_part) = normalized.split_once('.')?;
    if fraction_part.is_empty()
        || fraction_part.len() > 2
        || !fraction_part.chars().all(|character| character.is_ascii_digit())
    {
        return None;
    }
    let parts: Vec<&str> = time_part.split(':').collect();
    let [hours_raw, minutes_raw, seconds_raw] = parts.as_slice() else {
        return None;
    };
    if hours_raw.is_empty()
        || hours_raw.len() > 10
        || !hours_raw.chars().all(|character| character.is_ascii_digit())
    {
        return None;
    }
    let hours = hours_raw.parse::<u64>().ok()?;
    let minutes = parse_digits(minutes_raw, 2)?;
    let seconds = parse_digits(seconds_raw, 2)?;
    if minutes >= 60 || seconds >= 60 {
        return None;
    }
    let fraction_ms = if fraction_part.len() == 1 {
        fraction_part.parse::<u64>().ok()? * 100
    } else {
        fraction_part.parse::<u64>().ok()? * 10
    };
    let total = hours
        .checked_mul(3_600_000)?
        .checked_add(minutes.checked_mul(60_000)?)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(fraction_ms)?;
    (total <= MAX_TIMESTAMP_MS).then_some(total)
}

pub(crate) fn format_sbv_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let milliseconds = ms % 1_000;
    format!("{hours}:{minutes:02}:{seconds:02}.{milliseconds:03}")
}

pub(crate) fn format_ass_timestamp(ms: u64) -> String {
    let centiseconds_total = (ms + 5) / 10;
    let hours = centiseconds_total / 360_000;
    let minutes = (centiseconds_total % 360_000) / 6_000;
    let seconds = (centiseconds_total % 6_000) / 100;
    let centiseconds = centiseconds_total % 100;
    format!("{hours}:{minutes:02}:{seconds:02}.{centiseconds:02}")
}
