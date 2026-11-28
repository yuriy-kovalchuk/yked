//! `f t F T` and their repeats `;` `,`: jumping to a char on the cursor line.

use crate::text::{Buffer, Position};
use crate::vim::scan::{self, char_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindKind {
    pub forward: bool,
    /// `t`/`T` stop one char short of the match.
    pub till: bool,
}

impl FindKind {
    /// `f`/`t` take the char they land on; `F`/`T` stop short of the cursor's char.
    pub fn motion_kind(self) -> super::MotionKind {
        if self.forward {
            super::MotionKind::Inclusive
        } else {
            super::MotionKind::Exclusive
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Find {
    pub kind: FindKind,
    pub ch: char,
}

impl Find {
    pub fn reversed(self) -> Self {
        let kind = FindKind {
            forward: !self.kind.forward,
            ..self.kind
        };
        Self { kind, ..self }
    }
}

/// The `count`th match, searching past the cursor line like LazyVim's flash.nvim.
/// A repeated `t` skips the match it already stands against, and `t`/`T` skip matches with
/// no char beside them on their own line, as flash does.
pub fn target(
    buffer: &Buffer,
    pos: Position,
    find: Find,
    count: usize,
    is_repeat: bool,
) -> Option<Position> {
    let step = |pos| {
        if find.kind.forward {
            scan::next(buffer, pos)
        } else {
            scan::prev(buffer, pos)
        }
    };
    let mut found = pos;
    if find.kind.till && is_repeat {
        found = step(found)?;
    }
    let is_match = |pos: Position| {
        char_at(buffer, pos) == find.ch
            && match (find.kind.till, find.kind.forward) {
                (false, _) => true,
                (true, true) => pos.col > 0,
                (true, false) => pos.col + 1 < buffer.line_len(pos.line),
            }
    };
    for _ in 0..count {
        found = step(found)?;
        while !is_match(found) {
            found = step(found)?;
        }
    }
    match (find.kind.till, find.kind.forward) {
        (false, _) => Some(found),
        (true, true) => scan::prev(buffer, found),
        (true, false) => scan::next(buffer, found),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn find_jumps_onto_the_char() {
        assert_normal(&[
            ("|a,b,c", "f,", "a|,b,c"),
            ("|a,b,c", "2f,", "a,b|,c"),
            ("a,b,|c", "F,", "a,b|,c"),
            ("|abc", "fz", "|abc"),
        ]);
    }

    #[test]
    fn finds_search_past_the_cursor_line() {
        assert_normal(&[
            ("|a\nb", "fb", "a\n|b"),
            ("a\n|b", "Fa", "|a\nb"),
            ("|a,b\nc,d", "2f,", "a,b\nc|,d"),
            ("|ab\ncd", "tc", "|ab\ncd"),
            ("|ab\nxcd", "tc", "ab\n|xcd"),
            ("|ab\ncd\nec", "tc", "ab\ncd\n|ec"),
            ("|ab\ncd\nxc", "2tc", "|ab\ncd\nxc"),
            ("cd\n|ab", "Tc", "c|d\nab"),
            ("|ab\ncd", "dtc", "|ab\ncd"),
            ("|ac\ncd", "tc;", "|ac\ncd"),
            ("|ab\ncd", "dfc", "|d"),
        ]);
    }

    #[test]
    fn till_stops_one_short() {
        assert_normal(&[
            ("|a,b", "t,", "|a,b"),
            ("|ab,c", "t,", "a|b,c"),
            ("a,b|c", "T,", "a,|bc"),
        ]);
    }

    #[test]
    fn repeats_follow_the_last_find() {
        assert_normal(&[
            ("|a,b,c,d", "f,;", "a,b|,c,d"),
            ("|a,b,c,d", "f,;;,", "a,b|,c,d"),
            ("|a,b,c,d", "t,;", "a,|b,c,d"),
            ("a,b,c,|d", "F,;", "a,b|,c,d"),
            ("|a,b", ";", "|a,b"),
        ]);
    }
}
