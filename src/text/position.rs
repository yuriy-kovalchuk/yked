//! Where the cursor is: a `Position` in chars, and the `Cursor` that remembers the column it
//! wanted so `j` / `k` return to it.

/// A place in a buffer, counted in chars (not bytes, not screen columns). Orders by line, then column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Position {
    pub line: usize,
    pub col: usize,
}

impl Position {
    pub const fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// `preferred_col` for a cursor that sticks to line ends across `j`/`k` (after `$`).
pub const END_OF_LINE: usize = usize::MAX;

/// The cursor remembers the column it wants, so `j`/`k` across short lines return to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    pub pos: Position,
    pub preferred_col: usize,
}

impl Cursor {
    pub const fn at(pos: Position) -> Self {
        Self {
            pos,
            preferred_col: pos.col,
        }
    }
}
