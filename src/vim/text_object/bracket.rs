//! `i( a( i[ a[ i{ a{ i< a< ib ab`: the pair around the cursor, or else the next one.

use crate::text::{Buffer, Position};
use crate::vim::Range;
use crate::vim::scan::{self, char_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketKind {
    Paren,
    Square,
    Curly,
    Angle,
    /// `b`: whichever of `()`, `[]`, `{}` is closest.
    Any,
}

impl BracketKind {
    fn pairs(self) -> &'static [(char, char)] {
        match self {
            BracketKind::Paren => &[('(', ')')],
            BracketKind::Square => &[('[', ']')],
            BracketKind::Curly => &[('{', '}')],
            BracketKind::Angle => &[('<', '>')],
            BracketKind::Any => &[('(', ')'), ('[', ']'), ('{', '}')],
        }
    }
}

pub fn range(
    buffer: &Buffer,
    cursor: Position,
    kind: BracketKind,
    around: bool,
    trim_inner: bool,
    count: usize,
) -> Option<Range> {
    let (open, close) = candidates(buffer, cursor, kind).nth(count - 1)?;
    if around {
        return Some(Range::Chars {
            start: open,
            end: scan::next(buffer, close).unwrap_or(close),
        });
    }
    let mut start = scan::next(buffer, open)?;
    let mut end = close;
    if trim_inner {
        while start < end && char_at(buffer, start).is_whitespace() {
            start = scan::next(buffer, start)?;
        }
        while let Some(before) = scan::prev(buffer, end).filter(|&before| before >= start)
            && char_at(buffer, before).is_whitespace()
        {
            end = before;
        }
    }
    Some(Range::Chars { start, end })
}

/// Pairs in the order a count walks them, as mini.ai does: those around the cursor from the
/// inside out, then those that open after it.
fn candidates(
    buffer: &Buffer,
    cursor: Position,
    kind: BracketKind,
) -> impl Iterator<Item = (Position, Position)> {
    let mut around: Vec<_> = kind
        .pairs()
        .iter()
        .flat_map(|&pair| (1..).map_while(move |level| enclosing(buffer, cursor, pair, level)))
        .collect();
    around.sort_by_key(|&(open, _)| std::cmp::Reverse(open));
    let after = std::iter::successors(next(buffer, cursor, kind), move |&(open, _)| {
        next(buffer, open, kind)
    });
    around.into_iter().chain(after)
}

/// The `level`th pair around `cursor` (counting outward), as positions of its two brackets.
/// A cursor on a bracket belongs to that bracket's pair.
fn enclosing(
    buffer: &Buffer,
    cursor: Position,
    (open, close): (char, char),
    level: usize,
) -> Option<(Position, Position)> {
    let mut pos = cursor;
    let mut depth = 0usize;
    let mut found = 0;
    loop {
        let c = char_at(buffer, pos);
        if c == close && pos != cursor {
            depth += 1;
        } else if c == open {
            if depth == 0 {
                found += 1;
                if found == level {
                    break;
                }
            } else {
                depth -= 1;
            }
        }
        pos = scan::prev(buffer, pos)?;
    }
    let partner = matching_close(buffer, pos, (open, close))?;
    (partner >= cursor).then_some((pos, partner))
}

/// The first complete pair of the kind that opens after `from`.
fn next(buffer: &Buffer, from: Position, kind: BracketKind) -> Option<(Position, Position)> {
    let mut pos = scan::next(buffer, from)?;
    loop {
        let opening = kind
            .pairs()
            .iter()
            .find(|&&(open, _)| open == char_at(buffer, pos));
        if let Some(&pair) = opening
            && let Some(close) = matching_close(buffer, pos, pair)
        {
            return Some((pos, close));
        }
        pos = scan::next(buffer, pos)?;
    }
}

fn matching_close(
    buffer: &Buffer,
    open_at: Position,
    (open, close): (char, char),
) -> Option<Position> {
    let mut pos = open_at;
    let mut depth = 0usize;
    loop {
        let c = char_at(buffer, pos);
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(pos);
            }
        }
        pos = scan::next(buffer, pos)?;
    }
}
