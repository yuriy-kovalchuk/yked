//! `is as`: the sentence at the cursor, with the sentence starts `(` and `)` use.

use std::ops::ControlFlow;

use crate::text::{Buffer, Position};
use crate::vim::Range;
use crate::vim::motion::sentence::{paragraph_origin, starts_before, starts_from};
use crate::vim::scan::{self, char_at, is_empty_line};

/// `is`: `count` sentences, without the blanks after the last. `as`: with those blanks (or,
/// when there are none on its line, the blanks before the first). On the blanks between two
/// sentences, `is` takes the blanks. `None` on an empty line.
pub fn range(buffer: &Buffer, cursor: Position, around: bool, count: usize) -> Option<Range> {
    if is_empty_line(buffer, cursor.line) {
        return None;
    }
    let origin = paragraph_origin(buffer, cursor.line);
    let after_cursor = scan::next(buffer, cursor).unwrap_or(cursor);
    let mut start = *starts_before(buffer, origin, after_cursor).last()?;
    let mut next = None;
    let mut left = count;
    let _ = starts_from(buffer, origin, |found| {
        if found > cursor {
            next = Some(found);
            left -= 1;
            if left == 0 {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    });
    let text_end = end_of_text(buffer);
    // with fewer sentences left than asked for, up to the end
    let next = next.filter(|_| left == 0).unwrap_or(text_end);
    let last = last_non_blank_before(buffer, next, start);
    let after_last = scan::next(buffer, last).unwrap_or(text_end);
    if cursor > last {
        // on the blanks after a sentence
        return Some(Range::Chars {
            start: after_last,
            end: if around {
                next
            } else {
                line_end_or(buffer, after_last, next)
            },
        });
    }
    let mut end = Position::new(last.line, last.col + 1);
    if around {
        let line_end = Position::new(last.line, buffer.line_len(last.line));
        if next.line == last.line && next > end {
            end = next;
        } else if end < line_end {
            end = line_end;
        } else {
            let is_blank_before = |at: Position| {
                at.col > 0 && char_at(buffer, Position::new(at.line, at.col - 1)).is_whitespace()
            };
            while is_blank_before(start) {
                start.col -= 1;
            }
        }
    }
    Some(Range::Chars { start, end })
}

/// Past the text's last char.
fn end_of_text(buffer: &Buffer) -> Position {
    let last = buffer.last_line();
    Position::new(last, buffer.line_len(last))
}

/// The last non-blank char before `next`, but not before `floor`.
fn last_non_blank_before(buffer: &Buffer, next: Position, floor: Position) -> Position {
    let mut pos = next;
    while let Some(prev) = scan::prev(buffer, pos) {
        pos = prev;
        if pos <= floor || !char_at(buffer, pos).is_whitespace() {
            return pos;
        }
    }
    pos
}

/// `next` when it is on `from`'s line, otherwise the end of `from`'s line.
fn line_end_or(buffer: &Buffer, from: Position, next: Position) -> Position {
    if next.line == from.line {
        next
    } else {
        Position::new(from.line, buffer.line_len(from.line))
    }
}
