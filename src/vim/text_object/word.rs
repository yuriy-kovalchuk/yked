//! `iw aw iW aW`, on the cursor line, as in vim.

use crate::text::{Buffer, Position};
use crate::vim::{Range, WordKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Blank,
    Punctuation,
    Word,
}

fn class(c: char, kind: WordKind) -> Class {
    if c.is_whitespace() {
        Class::Blank
    } else if kind == WordKind::BigWord || c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punctuation
    }
}

/// The cursor line split into runs of same-class chars.
struct Runs(Vec<Class>);

impl Runs {
    fn start(&self, col: usize) -> usize {
        let class = self.0[col];
        (0..col)
            .rev()
            .take_while(|&i| self.0[i] == class)
            .last()
            .unwrap_or(col)
    }

    /// End (exclusive) of the run holding `col`.
    fn end(&self, col: usize) -> usize {
        let class = self.0[col];
        (col..self.0.len())
            .find(|&i| self.0[i] != class)
            .unwrap_or(self.0.len())
    }

    /// End of the run that starts at `end`, if the line goes on.
    fn next_end(&self, end: usize) -> Option<usize> {
        (end < self.0.len()).then(|| self.end(end))
    }

    fn is_blank(&self, col: usize) -> bool {
        self.0.get(col) == Some(&Class::Blank)
    }
}

/// `iw`: `count` runs of same-class chars. `aw`: `count` words with the spacing after them
/// (or before, when there is none after); from spacing, the spacing and the word after it.
pub fn range(
    buffer: &Buffer,
    cursor: Position,
    kind: WordKind,
    around: bool,
    count: usize,
) -> Range {
    let runs = Runs(
        buffer
            .line(cursor.line)
            .chars()
            .map(|c| class(c, kind))
            .collect(),
    );
    let at = |col| Position::new(cursor.line, col);
    if cursor.col >= runs.0.len() {
        return Range::Chars {
            start: at(cursor.col),
            end: at(cursor.col),
        };
    }
    let mut start = runs.start(cursor.col);
    let mut end = runs.end(cursor.col);
    let extra_runs = if !around {
        count - 1
    } else if runs.is_blank(cursor.col) {
        2 * count - 1
    } else {
        2 * (count - 1)
    };
    for _ in 0..extra_runs {
        let Some(next) = runs.next_end(end) else {
            break;
        };
        end = next;
    }
    if around && !runs.is_blank(cursor.col) {
        if runs.is_blank(end) {
            end = runs.end(end);
        } else if start > 0 && runs.is_blank(start - 1) {
            start = runs.start(start - 1);
        }
    }
    Range::Chars {
        start: at(start),
        end: at(end),
    }
}
