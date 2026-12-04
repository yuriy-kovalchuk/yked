//! Operators (`d c y`) and the text they act on.
//!
//! Adding an operator: an `Operator` variant, its binding, and its arm in `Editor::operate`.

use super::motion::{MotionKind, first_non_blank};
use crate::text::{Buffer, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Change,
    Yank,
    /// `>`: one indent level in, on whole lines.
    Indent,
    /// `<`: one indent level out, on whole lines.
    Outdent,
    /// `gu`: lowercase.
    Lowercase,
    /// `gU`: uppercase.
    Uppercase,
    /// `g~`: swaps the case.
    SwapCase,
    /// `gc`: comments the lines out, or back in when they all are, as Neovim's `gc`.
    Comment,
}

impl Operator {
    /// The key that, typed right after this `g` operator, takes whole lines (`gUU`, `gcc`).
    pub fn line_key(self) -> Option<char> {
        match self {
            Operator::Lowercase => Some('u'),
            Operator::Uppercase => Some('U'),
            Operator::SwapCase => Some('~'),
            Operator::Comment => Some('c'),
            Operator::Delete
            | Operator::Change
            | Operator::Yank
            | Operator::Indent
            | Operator::Outdent => None,
        }
    }
}

/// Text an operator acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    /// From `start` up to, not including, `end`; may span lines.
    Chars { start: Position, end: Position },
    /// Whole lines, `first` to `last` inclusive.
    Lines { first: usize, last: usize },
}

impl Range {
    /// The text from `from` to `to` that an operator takes with a motion of `kind`.
    /// `None` when that is nothing at all.
    pub fn for_motion(
        buffer: &Buffer,
        from: Position,
        to: Position,
        kind: MotionKind,
        is_word_start: bool,
    ) -> Option<Self> {
        let (start, end) = if to < from { (to, from) } else { (from, to) };
        let range = match kind {
            MotionKind::Linewise => Range::Lines {
                first: start.line,
                last: end.line,
            },
            MotionKind::Inclusive => Range::Chars {
                start,
                end: after(buffer, end),
            },
            MotionKind::Exclusive if is_word_start => word_range(buffer, start, end),
            MotionKind::Exclusive => exclusive_range(buffer, start, end),
        };
        (!range.is_empty()).then_some(range)
    }

    /// A Visual selection between `anchor` and `cursor`, both ends included.
    pub fn selection(buffer: &Buffer, anchor: Position, cursor: Position, linewise: bool) -> Self {
        let (start, end) = if cursor < anchor {
            (cursor, anchor)
        } else {
            (anchor, cursor)
        };
        if linewise {
            return Range::Lines {
                first: start.line,
                last: end.line,
            };
        }
        // a cursor past the last char (after `$`) selects the line break too
        let end = if end.col >= buffer.line_len(end.line) && end.line + 1 < buffer.line_count() {
            Position::new(end.line + 1, 0)
        } else {
            after(buffer, end)
        };
        Range::Chars { start, end }
    }

    pub fn is_empty(self) -> bool {
        matches!(self, Range::Chars { start, end } if start == end)
    }
}

/// One char past `pos`, but never past the end of its line.
fn after(buffer: &Buffer, pos: Position) -> Position {
    Position::new(pos.line, (pos.col + 1).min(buffer.line_len(pos.line)))
}

/// Vim's rule for exclusive motions that end at the start of a later line: the line break is
/// left alone, and if the motion also began at the start of its line, whole lines are taken.
fn exclusive_range(buffer: &Buffer, start: Position, end: Position) -> Range {
    if end.col > 0 || end.line == start.line {
        return Range::Chars { start, end };
    }
    if start.col <= first_non_blank(buffer, start.line) {
        return Range::Lines {
            first: start.line,
            last: end.line - 1,
        };
    }
    let line = end.line - 1;
    Range::Chars {
        start,
        end: Position::new(line, buffer.line_len(line)),
    }
}

/// `dw` on the last word of a line stops at the line's end instead of eating the next indent.
fn word_range(buffer: &Buffer, start: Position, end: Position) -> Range {
    if end.line > start.line && end.col <= first_non_blank(buffer, end.line) {
        let line = end.line - 1;
        return Range::Chars {
            start,
            end: Position::new(line, buffer.line_len(line)),
        };
    }
    Range::Chars { start, end }
}
