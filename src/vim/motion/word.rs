//! `w b e` (words: letters, digits and `_`, or runs of punctuation) and `W B E` (anything non-blank).

use crate::text::{Buffer, Position};
use crate::vim::scan::{self, char_at, is_empty_line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordKind {
    Word,
    BigWord,
}

/// What a char counts as, for words of `kind`: `iw` uses it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Blank,
    Punctuation,
    Word,
}

pub fn class(c: char, kind: WordKind) -> Class {
    if c.is_whitespace() {
        Class::Blank
    } else if kind == WordKind::BigWord || c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punctuation
    }
}

fn class_at(buffer: &Buffer, pos: Position, kind: WordKind) -> Class {
    class(char_at(buffer, pos), kind)
}

/// An empty line counts as a word of its own, as in vim.
fn is_empty_line_start(buffer: &Buffer, pos: Position) -> bool {
    pos.col == 0 && is_empty_line(buffer, pos.line)
}

pub fn next_start(buffer: &Buffer, from: Position, kind: WordKind, count: usize) -> Position {
    scan::repeat(count, from, |from| {
        let start = class_at(buffer, from, kind);
        let mut passed_blank = false;
        let mut pos = from;
        while let Some(next) = scan::next(buffer, pos) {
            pos = next;
            if is_empty_line_start(buffer, pos) {
                return pos;
            }
            match class_at(buffer, pos, kind) {
                Class::Blank => passed_blank = true,
                class if class != start || passed_blank => return pos,
                _ => {}
            }
        }
        pos
    })
}

pub fn next_end(buffer: &Buffer, from: Position, kind: WordKind, count: usize) -> Position {
    scan::repeat(count, from, |from| {
        let Some(mut pos) = scan::next(buffer, from) else {
            return from;
        };
        while class_at(buffer, pos, kind) == Class::Blank {
            match scan::next(buffer, pos) {
                Some(next) => pos = next,
                None => return pos,
            }
        }
        let class = class_at(buffer, pos, kind);
        while let Some(next) = scan::next(buffer, pos)
            && class_at(buffer, next, kind) == class
        {
            pos = next;
        }
        pos
    })
}

pub fn current_end(buffer: &Buffer, from: Position, kind: WordKind, count: usize) -> Position {
    let class = class_at(buffer, from, kind);
    let is_last_char =
        scan::next(buffer, from).is_none_or(|next| class_at(buffer, next, kind) != class);
    next_end(buffer, from, kind, count - usize::from(is_last_char))
}

pub fn prev_start(buffer: &Buffer, from: Position, kind: WordKind, count: usize) -> Position {
    scan::repeat(count, from, |from| {
        let Some(mut pos) = scan::prev(buffer, from) else {
            return from;
        };
        while !is_empty_line_start(buffer, pos) && class_at(buffer, pos, kind) == Class::Blank {
            match scan::prev(buffer, pos) {
                Some(prev) => pos = prev,
                None => return pos,
            }
        }
        if is_empty_line_start(buffer, pos) {
            return pos;
        }
        let class = class_at(buffer, pos, kind);
        while let Some(prev) = scan::prev(buffer, pos)
            && class_at(buffer, prev, kind) == class
        {
            pos = prev;
        }
        pos
    })
}

/// `ge`: back to the last char of the word before; an empty line counts as a word.
pub fn prev_end(buffer: &Buffer, from: Position, kind: WordKind, count: usize) -> Position {
    scan::repeat(count, from, |from| {
        let start = class_at(buffer, from, kind);
        let mut pos = from;
        // off the word under the cursor
        loop {
            let Some(prev) = scan::prev(buffer, pos) else {
                return pos;
            };
            pos = prev;
            if is_empty_line_start(buffer, pos) {
                return pos;
            }
            match class_at(buffer, pos, kind) {
                Class::Blank => break,
                class if class != start || start == Class::Blank => return pos,
                _ => {}
            }
        }
        // over the blanks to the word before
        while !is_empty_line_start(buffer, pos) && class_at(buffer, pos, kind) == Class::Blank {
            match scan::prev(buffer, pos) {
                Some(prev) => pos = prev,
                None => return pos,
            }
        }
        pos
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn w_moves_to_the_next_word_start() {
        assert_normal(&[
            ("|foo bar", "w", "foo |bar"),
            ("|foo.bar", "w", "foo|.bar"),
            ("foo|.bar", "w", "foo.|bar"),
            ("|foo   bar", "w", "foo   |bar"),
            ("fo|o\nbar", "w", "foo\n|bar"),
            ("fo|o\n\nbar", "w", "foo\n|\nbar"),
            ("|a b c d", "3w", "a b c |d"),
            ("foo |bar", "w", "foo ba|r"),
            ("|a b", "99w", "a |b"),
        ]);
    }

    #[test]
    #[allow(non_snake_case)]
    fn W_skips_punctuation() {
        assert_normal(&[
            ("|foo.bar baz", "W", "foo.bar |baz"),
            ("|a.b c.d e", "2W", "a.b c.d |e"),
        ]);
    }

    #[test]
    fn ge_moves_back_to_the_previous_word_end() {
        assert_normal(&[
            ("foo b|ar", "ge", "fo|o bar"),
            ("foo |bar", "ge", "fo|o bar"),
            ("foo.b|ar", "ge", "foo|.bar"),
            ("foo   |bar", "ge", "fo|o   bar"),
            ("foo\n  |bar", "ge", "fo|o\n  bar"),
            ("foo\n\n|bar", "ge", "foo\n|\nbar"),
            ("a b c |d", "3ge", "|a b c d"),
            ("f|oo", "ge", "|foo"),
            ("foo.b|ar", "gE", "|foo.bar"),
            ("a.b c.|d", "gE", "a.|b c.d"),
            ("foo b|ar", "dge", "fo|r"),
            ("foo b|ar", "vgey", "fo|o bar"),
        ]);
    }

    #[test]
    fn e_moves_to_the_word_end() {
        assert_normal(&[
            ("|foo bar", "e", "fo|o bar"),
            ("fo|o bar", "e", "foo ba|r"),
            ("|foo.bar", "e", "fo|o.bar"),
            ("fo|o\n\n  bar", "e", "foo\n\n  ba|r"),
            ("|a.b c", "E", "a.|b c"),
            ("|ab cd ef", "2e", "ab c|d ef"),
        ]);
    }

    #[test]
    fn b_moves_to_the_previous_word_start() {
        assert_normal(&[
            ("foo ba|r", "b", "foo |bar"),
            ("foo |bar", "b", "|foo bar"),
            ("foo.|bar", "b", "foo|.bar"),
            ("foo\n|bar", "b", "|foo\nbar"),
            ("foo\n\n|bar", "b", "foo\n|\nbar"),
            ("a.b |c", "B", "|a.b c"),
            ("a b c |d", "3b", "|a b c d"),
            ("|foo", "b", "|foo"),
        ]);
    }
}
