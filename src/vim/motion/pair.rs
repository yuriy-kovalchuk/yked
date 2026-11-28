//! `%`: from the next bracket on the line to its partner.

use crate::text::{Buffer, Position};
use crate::vim::scan::{self, char_at};

const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

pub fn matching(buffer: &Buffer, from: Position) -> Option<Position> {
    let line = buffer.line(from.line);
    let (col, bracket, partner, forward) = (from.col..line.len_chars()).find_map(|col| {
        let c = line.char(col);
        PAIRS.iter().find_map(|&(open, close)| match c {
            _ if c == open => Some((col, open, close, true)),
            _ if c == close => Some((col, close, open, false)),
            _ => None,
        })
    })?;

    let mut pos = Position::new(from.line, col);
    let mut depth = 0usize;
    loop {
        let c = char_at(buffer, pos);
        if c == bracket {
            depth += 1;
        } else if c == partner {
            depth -= 1;
            if depth == 0 {
                return Some(pos);
            }
        }
        pos = if forward {
            scan::next(buffer, pos)?
        } else {
            scan::prev(buffer, pos)?
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn percent_jumps_between_partners() {
        assert_normal(&[
            ("|(a)", "%", "(a|)"),
            ("(a|)", "%", "|(a)"),
            ("|x = f(a[1])", "%", "x = f(a[1]|)"),
            ("f(a|[1])", "%", "f(a[1|])"),
            ("|{\n  (x)\n}", "%", "{\n  (x)\n|}"),
            ("|(a", "%", "|(a"),
            ("|abc", "%", "|abc"),
        ]);
    }
}
