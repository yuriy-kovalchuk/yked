//! Walking the buffer one char at a time. The end of each line reads as a `'\n'` there.

use crate::text::{Buffer, Position};

pub fn char_at(buffer: &Buffer, pos: Position) -> char {
    if pos.col < buffer.line_len(pos.line) {
        buffer.line(pos.line).char(pos.col)
    } else {
        '\n'
    }
}

pub fn next(buffer: &Buffer, pos: Position) -> Option<Position> {
    if pos.col < buffer.line_len(pos.line) {
        Some(Position::new(pos.line, pos.col + 1))
    } else if pos.line + 1 < buffer.line_count() {
        Some(Position::new(pos.line + 1, 0))
    } else {
        None
    }
}

pub fn prev(buffer: &Buffer, pos: Position) -> Option<Position> {
    if pos.col > 0 {
        Some(Position::new(pos.line, pos.col - 1))
    } else if pos.line > 0 {
        Some(Position::new(pos.line - 1, buffer.line_len(pos.line - 1)))
    } else {
        None
    }
}

pub fn is_empty_line(buffer: &Buffer, line: usize) -> bool {
    buffer.line_len(line) == 0
}

/// Takes `step` up to `count` times, stopping early once it no longer moves.
pub fn repeat(count: usize, start: Position, step: impl Fn(Position) -> Position) -> Position {
    let mut pos = start;
    for _ in 0..count {
        let next = step(pos);
        if next == pos {
            break;
        }
        pos = next;
    }
    pos
}
