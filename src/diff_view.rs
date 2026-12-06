//! The side-by-side diff viewer: the last commit's text on the left, the
//! current one on the right, lined up, with jumps between changes.

use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::git::{self, ChangeBlock, ChangedChars, DiffRow, RowKind};
use crate::syntax::{self, LineHighlights};
use crate::text::moved_within;

/// Rows kept above a change jumped to, so its context shows.
const CONTEXT_ROWS: usize = 3;

/// What the right side of the viewer shows, which says what `>>` can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    /// The editor's text, unsaved edits and all: `>>` changes it, as an undoable edit.
    Editor,
    /// The file on disk (from the Commit dialog): `>>` writes it.
    WorkingTree,
    /// A commit (from the Git panel): history, which `>>` leaves alone.
    Commit,
}

pub struct DiffView {
    /// The file shown.
    pub path: PathBuf,
    /// The file, as shown in the title.
    pub title: String,
    /// What the left side is: the last commit, or a commit's parent.
    pub left_title: String,
    /// What the right side is: the file on disk, the editor's text with unsaved edits, or a
    /// commit.
    pub right_title: String,
    /// What the right side is.
    pub right: Right,
    /// The last commit's text, the left side.
    base: String,
    old: Vec<String>,
    new: Vec<String>,
    rows: Vec<DiffRow>,
    blocks: Vec<ChangeBlock>,
    /// The changed chars of each row whose lines were replaced.
    changed: Vec<ChangedChars>,
    old_highlights: Vec<LineHighlights>,
    new_highlights: Vec<LineHighlights>,
    /// The block last jumped to, which `>>` acts on.
    current: Option<usize>,
    /// The first row shown; drawing keeps it within the rows.
    pub top: Cell<usize>,
}

/// One side of a row as drawn: its line number (from 1), text, colours and changed chars.
pub struct Side<'a> {
    pub number: usize,
    pub text: &'a str,
    pub highlights: &'a [(Range<usize>, String)],
    pub changed: &'a [Range<usize>],
}

impl DiffView {
    /// `base` against `current`, both coloured as the file at `path`; `right` says what
    /// `current` is.
    pub fn new(path: &Path, title: String, right: Right, base: &str, current: &str) -> Self {
        let old: Vec<String> = base.lines().map(str::to_string).collect();
        let new: Vec<String> = current.lines().map(str::to_string).collect();
        let rows = git::side_by_side(base, current);
        let changed = rows
            .iter()
            .map(|row| match (row.kind, row.old, row.new) {
                (RowKind::Modified, Some(old_line), Some(new_line)) => {
                    git::changed_chars(&old[old_line], &new[new_line]).unwrap_or_default()
                }
                _ => Default::default(),
            })
            .collect();
        Self {
            path: path.to_path_buf(),
            title,
            left_title: "HEAD (last commit)".to_string(),
            right_title: match right {
                Right::Editor => "Editor",
                Right::WorkingTree | Right::Commit => "Working tree",
            }
            .to_string(),
            right,
            blocks: git::change_blocks(&rows),
            changed,
            old_highlights: syntax::highlight_text(path, base),
            new_highlights: syntax::highlight_text(path, current),
            base: base.to_string(),
            old,
            new,
            rows,
            current: None,
            top: Cell::new(0),
        }
    }

    /// The same view, its sides titled `left` and `right` (a commit and its parent).
    pub fn with_titles(mut self, left: String, right: String) -> Self {
        self.left_title = left;
        self.right_title = right;
        self
    }

    /// The same view of a new `current` text, kept where it was.
    pub fn with_current(&self, current: &str) -> Self {
        let mut view = Self::new(
            &self.path,
            self.title.clone(),
            self.right,
            &self.base,
            current,
        );
        view.top.set(self.top.get());
        view.current = self.current.filter(|&index| index < view.blocks.len());
        view
    }

    pub fn rows(&self) -> &[DiffRow] {
        &self.rows
    }

    pub fn old_side(&self, index: usize) -> Option<Side<'_>> {
        let line = self.rows[index].old?;
        side(
            line,
            &self.old,
            &self.old_highlights,
            &self.changed[index].old,
        )
    }

    pub fn new_side(&self, index: usize) -> Option<Side<'_>> {
        let line = self.rows[index].new?;
        side(
            line,
            &self.new,
            &self.new_highlights,
            &self.changed[index].new,
        )
    }

    /// How many changed blocks there are.
    pub fn change_count(&self) -> usize {
        self.blocks.len()
    }

    /// The block `>>` acts on, once one was jumped to.
    /// Marks the change on line `line` of the right side (or the deletion just after it), and
    /// scrolls to it; whether there is one.
    pub fn show_change_at(&mut self, line: usize) -> bool {
        let at = |block: &ChangeBlock| {
            block.new.contains(&line) || (block.new.is_empty() && block.new.start == line + 1)
        };
        let Some(index) = self.blocks.iter().position(at) else {
            return false;
        };
        self.current = Some(index);
        let start = self.blocks[index].rows.start;
        self.top.set(start.saturating_sub(CONTEXT_ROWS));
        true
    }

    pub fn current_block(&self) -> Option<&ChangeBlock> {
        self.blocks.get(self.current?)
    }

    /// Whether `text` is what the right side shows.
    pub fn shows(&self, text: &str) -> bool {
        text.lines().eq(self.new.iter().map(String::as_str))
    }

    /// The old text's lines in `lines`.
    pub fn old_lines(&self, lines: Range<usize>) -> &[String] {
        &self.old[lines]
    }

    pub fn scroll_by(&mut self, rows: isize) {
        self.top
            .set(moved_within(self.top.get(), rows, self.rows.len()));
    }

    pub fn scroll_to_end(&mut self, is_bottom: bool) {
        self.top.set(if is_bottom { self.rows.len() } else { 0 });
    }

    /// `]c` / `[c`: the next or previous changed block becomes current and comes into view,
    /// a few rows from the top; it wraps around. False when nothing changed.
    pub fn jump_to_change(&mut self, forward: bool) -> bool {
        let count = self.blocks.len();
        if count == 0 {
            return false;
        }
        let top = self.top.get();
        let next = match self.current {
            Some(current) if forward => (current + 1) % count,
            Some(current) => (current + count - 1) % count,
            // the first jump starts from the top of the screen
            None if forward => self
                .blocks
                .iter()
                .position(|block| block.rows.start >= top)
                .unwrap_or(0),
            None => self
                .blocks
                .iter()
                .rposition(|block| block.rows.start < top)
                .unwrap_or(count - 1),
        };
        self.current = Some(next);
        let start = self.blocks[next].rows.start;
        self.top.set(start.saturating_sub(CONTEXT_ROWS));
        true
    }
}

fn side<'a>(
    index: usize,
    lines: &'a [String],
    highlights: &'a [LineHighlights],
    changed: &'a [Range<usize>],
) -> Option<Side<'a>> {
    Some(Side {
        number: index + 1,
        text: lines.get(index)?,
        highlights: highlights.get(index).map_or(&[], Vec::as_slice),
        changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(base: &str, current: &str) -> DiffView {
        DiffView::new(
            Path::new("x.rs"),
            "x.rs".into(),
            Right::Editor,
            base,
            current,
        )
    }

    #[test]
    fn rows_give_each_side_its_line_colours_and_changed_chars() {
        let view = view("fn a() {}\n", "fn b() {}\nlet c = 1;\n");
        assert_eq!(view.rows().len(), 2);
        let old = view.old_side(0).unwrap();
        assert_eq!((old.number, old.text), (1, "fn a() {}"));
        assert!(
            old.highlights
                .iter()
                .any(|(_, name)| name == "keyword.function")
        );
        assert_eq!(
            (old.changed.len(), old.changed[0].clone()),
            (1, 3..4),
            "only the name changed"
        );
        assert!(view.old_side(1).is_none(), "a gap opposite the added line");
        assert_eq!(view.new_side(1).unwrap().text, "let c = 1;");
    }

    #[test]
    fn jumps_go_from_change_to_change_and_wrap() {
        let base: String = (1..=40).map(|n| format!("{n}\n")).collect();
        let current = base
            .replace("\n10\n", "\nten\n")
            .replace("\n30\n", "\nthirty\n");
        let mut view = view(&base, &current);
        assert_eq!(view.change_count(), 2);
        assert!(view.current_block().is_none());
        let current_old = |view: &DiffView| view.current_block().unwrap().old.clone();
        assert!(view.jump_to_change(true));
        assert_eq!(current_old(&view), 9..10);
        assert!(view.jump_to_change(true));
        assert_eq!(current_old(&view), 29..30);
        assert!(view.jump_to_change(true));
        assert_eq!(current_old(&view), 9..10, "wraps to the first");
        assert!(view.jump_to_change(false));
        assert_eq!(current_old(&view), 29..30, "and back to the last");
        assert_eq!(view.old_lines(29..30), ["30"]);

        let mut same = self::view("a\n", "a\n");
        assert!(!same.jump_to_change(true));
    }
}
