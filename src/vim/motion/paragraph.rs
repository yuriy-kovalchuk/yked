//! `}` and `{`: to the empty line after or before the current paragraph.

use crate::text::{Buffer, Position};
use crate::vim::scan::is_empty_line;

pub fn next(buffer: &Buffer, from: Position, count: usize) -> Position {
    let last = buffer.line_count() - 1;
    let mut line = from.line;
    for _ in 0..count {
        let before = line;
        while line < last && is_empty_line(buffer, line) {
            line += 1;
        }
        while line < last && !is_empty_line(buffer, line) {
            line += 1;
        }
        if line == before {
            break;
        }
    }
    // with no empty line ahead, `}` stops at the very end
    let col = if is_empty_line(buffer, line) {
        0
    } else {
        buffer.line_len(line)
    };
    Position::new(line, col)
}

pub fn prev(buffer: &Buffer, from: Position, count: usize) -> Position {
    let mut line = from.line;
    for _ in 0..count {
        let before = line;
        while line > 0 && is_empty_line(buffer, line) {
            line -= 1;
        }
        while line > 0 && !is_empty_line(buffer, line) {
            line -= 1;
        }
        if line == before {
            break;
        }
    }
    Position::new(line, 0)
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn braces_jump_between_empty_lines() {
        assert_normal(&[
            ("|a\nb\n\nc", "}", "a\nb\n|\nc"),
            ("a\nb\n|\nc\n\nd", "}", "a\nb\n\nc\n|\nd"),
            ("|a\n\nb\n\nc", "2}", "a\n\nb\n|\nc"),
            ("|a\nbc", "}", "a\nb|c"),
            ("a\n\nb\n|c", "{", "a\n|\nb\nc"),
            ("a\n\nb\n\n|c", "2{", "a\n|\nb\n\nc"),
            ("a\nb|c", "{", "|a\nbc"),
        ]);
    }
}
