use super::timestamps::looks_like_timing_line;

pub(crate) fn normalize_input(input: &str) -> String {
    input
        .trim_start_matches('\u{feff}')
        .replace('\0', "\u{fffd}")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

#[derive(Debug)]
pub(crate) struct Block<'a> {
    pub start_line: usize,
    pub lines: Vec<&'a str>,
}

pub(crate) fn subtitle_blocks(input: &str) -> Vec<Block<'_>> {
    let all_lines: Vec<&str> = input.lines().collect();
    let mut blocks = Vec::new();
    let mut current = Vec::new();
    let mut current_start = 1usize;

    for (index, line) in all_lines.iter().enumerate() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(Block {
                    start_line: current_start,
                    lines: current,
                });
                current = Vec::new();
            }
            continue;
        }

        if !current.is_empty() && starts_new_block(&current, &all_lines, index) {
            blocks.push(Block {
                start_line: current_start,
                lines: current,
            });
            current = Vec::new();
        }

        if current.is_empty() {
            current_start = index + 1;
        }
        current.push(*line);
    }

    if !current.is_empty() {
        blocks.push(Block {
            start_line: current_start,
            lines: current,
        });
    }

    blocks
}

fn starts_new_block(current: &[&str], all_lines: &[&str], index: usize) -> bool {
    let current_has_timing = current.iter().any(|line| looks_like_timing_line(line));
    if !current_has_timing {
        return false;
    }

    let line = all_lines[index];
    if looks_like_timing_line(line) {
        return true;
    }

    is_numeric_index(line)
        && all_lines
            .get(index + 1)
            .is_some_and(|next_line| looks_like_timing_line(next_line))
}

fn is_numeric_index(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.chars().all(|character| character.is_ascii_digit())
}
