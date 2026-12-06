//! The text: `Buffer` and `Position` / `Cursor`, plus the two helpers the UI shares.

mod buffer;
mod history;
mod position;

pub use buffer::{Buffer, TextChange};
pub use position::{Cursor, END_OF_LINE, Position};

/// Row `at` moved by `rows` in a list of `count` rows, stopping at either end.
pub fn moved_within(at: usize, rows: isize, count: usize) -> usize {
    at.saturating_add_signed(rows).min(count.saturating_sub(1))
}

/// A count with its noun: `1 file`, `3 files`.
pub fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
