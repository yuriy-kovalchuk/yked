//! `i" a" i' a' i` a` iq aq`. Quotes pair up from the start of the line (1st with 2nd, 3rd
//! with 4th), and `a` takes no surrounding space, as in LazyVim's mini.ai.

use crate::text::{Buffer, Position};
use crate::vim::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteKind {
    Double,
    Single,
    Backtick,
    /// `q`: whichever quote is closest.
    Any,
}

impl QuoteKind {
    fn chars(self) -> &'static [char] {
        match self {
            QuoteKind::Double => &['"'],
            QuoteKind::Single => &['\''],
            QuoteKind::Backtick => &['`'],
            QuoteKind::Any => &['"', '\'', '`'],
        }
    }
}

/// The pair around the cursor, or else the next one, on this line or a later one.
pub fn range(buffer: &Buffer, cursor: Position, kind: QuoteKind, around: bool) -> Option<Range> {
    let on_line = pairs(buffer, cursor.line, kind);
    let around_cursor = on_line
        .iter()
        .filter(|&&(open, close)| open <= cursor.col && cursor.col <= close)
        .min_by_key(|&&(open, close)| close - open);
    let after_cursor = || {
        on_line
            .iter()
            .filter(|&&(open, _)| open > cursor.col)
            .min_by_key(|&&(open, _)| open)
    };
    let (line, (open, close)) = match around_cursor.or_else(after_cursor) {
        Some(&pair) => (cursor.line, pair),
        None => (cursor.line + 1..buffer.line_count()).find_map(|line| {
            let first = pairs(buffer, line, kind)
                .into_iter()
                .min_by_key(|&(open, _)| open)?;
            Some((line, first))
        })?,
    };
    let (start, end) = if around {
        (open, close + 1)
    } else {
        (open + 1, close)
    };
    Some(Range::Chars {
        start: Position::new(line, start),
        end: Position::new(line, end),
    })
}

/// Columns of each quote pair on `line`, for every quote char the kind allows.
fn pairs(buffer: &Buffer, line: usize, kind: QuoteKind) -> Vec<(usize, usize)> {
    let text = buffer.line(line);
    kind.chars()
        .iter()
        .flat_map(|&quote| {
            let cols: Vec<usize> = text
                .chars()
                .enumerate()
                .filter(|&(_, c)| c == quote)
                .map(|(col, _)| col)
                .collect();
            let (pairs, _unpaired) = cols.as_chunks::<2>();
            pairs
                .iter()
                .map(|&[open, close]| (open, close))
                .collect::<Vec<_>>()
        })
        .collect()
}
