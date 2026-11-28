//! `ip ap`: whole lines. Lines of only whitespace count as blank, as in vim.

use crate::text::Buffer;
use crate::vim::Range;

fn is_blank(buffer: &Buffer, line: usize) -> bool {
    buffer.line(line).chars().all(char::is_whitespace)
}

/// First and last line of the run of blank or non-blank lines holding `line`.
fn run(buffer: &Buffer, line: usize) -> (usize, usize) {
    let blank = is_blank(buffer, line);
    let same = |l: usize| is_blank(buffer, l) == blank;
    let first = (0..line)
        .rev()
        .take_while(|&l| same(l))
        .last()
        .unwrap_or(line);
    let last = (line + 1..buffer.line_count())
        .take_while(|&l| same(l))
        .last()
        .unwrap_or(line);
    (first, last)
}

/// `ip`: `count` runs of paragraph or blank lines. `ap`: `count` paragraphs with the blank
/// lines after them (or before, when there are none after); from blank lines, the blank
/// lines and the paragraph after them.
pub fn range(buffer: &Buffer, line: usize, around: bool, count: usize) -> Range {
    let (mut first, mut last) = run(buffer, line);
    let on_blank = is_blank(buffer, line);
    let extra_runs = if !around {
        count - 1
    } else if on_blank {
        2 * count - 1
    } else {
        2 * (count - 1)
    };
    let last_line = buffer.line_count() - 1;
    for _ in 0..extra_runs {
        if last == last_line {
            break;
        }
        last = run(buffer, last + 1).1;
    }
    if around && !on_blank {
        if last < last_line {
            last = run(buffer, last + 1).1;
        } else if first > 0 {
            first = run(buffer, first - 1).0;
        }
    }
    Range::Lines { first, last }
}
