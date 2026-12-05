//! `(` and `)`: sentences, as vim reads them. A sentence ends at `.`, `!` or `?` (any `)`
//! `]` `"` `'` may follow) before a blank or the end of the line; the next sentence starts at
//! the next non-blank char. An empty line is a sentence boundary too: it is a stop of its own,
//! once per run of empty lines. `is` / `as` use the same starts.

use std::ops::ControlFlow;

use crate::text::{Buffer, Position};
use crate::vim::scan::is_empty_line;

/// `)`: the `count`th sentence start after `from`; the end of the text when there are fewer.
pub fn next(buffer: &Buffer, from: Position, count: usize) -> Option<Position> {
    let mut left = count;
    let mut found = None;
    let _ = starts_from(buffer, paragraph_origin(buffer, from.line), |start| {
        if start > from {
            found = Some(start);
            left -= 1;
            if left == 0 {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    });
    if left == 0 {
        return found;
    }
    let last = buffer.last_line();
    let end = Position::new(last, buffer.line_len(last).saturating_sub(1));
    (end > from).then_some(end)
}

/// `(`: the `count`th sentence start before `from`; the start of the text when there are
/// fewer.
pub fn prev(buffer: &Buffer, from: Position, count: usize) -> Option<Position> {
    let mut origin = paragraph_origin(buffer, from.line);
    loop {
        let before = starts_before(buffer, origin, from);
        if before.len() >= count {
            return Some(before[before.len() - count]);
        }
        if origin == 0 {
            let start = Position::new(0, 0);
            return (start < from).then_some(start);
        }
        origin = paragraph_origin(buffer, origin - 1);
    }
}

/// Every sentence start from line `origin` up to, not including, `end`.
pub fn starts_before(buffer: &Buffer, origin: usize, end: Position) -> Vec<Position> {
    let mut starts = Vec::new();
    let _ = starts_from(buffer, origin, |start| {
        if start >= end {
            return ControlFlow::Break(());
        }
        starts.push(start);
        ControlFlow::Continue(())
    });
    starts
}

/// A line where reading sentences can begin, at or above `line`: the first line, the first
/// line of a paragraph, or the first of a run of empty lines.
pub fn paragraph_origin(buffer: &Buffer, line: usize) -> usize {
    let mut line = line;
    while line > 0 && is_empty_line(buffer, line - 1) == is_empty_line(buffer, line) {
        line -= 1;
    }
    line
}

/// Calls `found` with each sentence start from line `origin` (where a sentence begins) on,
/// in order, until it says to stop.
pub fn starts_from(
    buffer: &Buffer,
    origin: usize,
    mut found: impl FnMut(Position) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let mut expects_start = true;
    let mut ends_sentence = false;
    let mut in_empty_run = false;
    for line in origin..buffer.line_count() {
        if is_empty_line(buffer, line) {
            if !in_empty_run {
                found(Position::new(line, 0))?;
            }
            in_empty_run = true;
            expects_start = true;
            ends_sentence = false;
            continue;
        }
        in_empty_run = false;
        for (col, c) in buffer.line(line).chars().enumerate() {
            if c.is_whitespace() {
                expects_start |= ends_sentence;
                ends_sentence = false;
                continue;
            }
            if expects_start {
                found(Position::new(line, col))?;
                expects_start = false;
            }
            ends_sentence = matches!(c, '.' | '!' | '?')
                || ends_sentence && matches!(c, ')' | ']' | '"' | '\'');
        }
        expects_start |= ends_sentence;
        ends_sentence = false;
    }
    ControlFlow::Continue(())
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn parens_move_between_sentences() {
        assert_normal(&[
            ("|One. Two. Three.", ")", "One. |Two. Three."),
            ("|One. Two. Three.", "2)", "One. Two. |Three."),
            ("One. Two. |Three.", ")", "One. Two. Three|."),
            ("One. Two. Thr|ee.", "(", "One. Two. |Three."),
            ("One. Two. |Three.", "(", "One. |Two. Three."),
            ("One. Two. |Three.", "2(", "|One. Two. Three."),
            ("O|ne.", "(", "|One."),
            ("|Is it? (Yes.) Ok!", ")", "Is it? |(Yes.) Ok!"),
            ("|Is it? (Yes.) Ok!", "2)", "Is it? (Yes.) |Ok!"),
            ("|a.b c", ")", "a.b |c"),
            ("|a\nb.\n  c", ")", "a\nb.\n  |c"),
            ("|a.\n\n\nb", ")", "a.\n|\n\nb"),
            ("a.\n|\n\nb", ")", "a.\n\n\n|b"),
            ("a.\n\n\n|b", "(", "a.\n|\n\nb"),
            ("a.\n|\n\nb", "(", "|a.\n\n\nb"),
            ("x. |a b. c", "d)", "x. |c"),
            ("x. a |b. c", "d(", "x. |b. c"),
        ]);
    }
}
