//! The side-by-side diff viewer: the last commit's text on the left, the
//! current one on the right, lined up, with jumps between changes.

use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::git::{self, ChangeBlock, ChangedChars, DiffRow, RowKind};
use crate::syntax::{self, LineHighlights};
use crate::text::moved_within;

/// Unchanged rows kept beside a change, so its context shows; longer stretches of them are
/// folded, unless that would hide fewer than `MIN_FOLD`.
const CONTEXT_ROWS: usize = 3;
const MIN_FOLD: usize = 4;
/// The columns `h` / `l` move long lines by.
const SIDE_STEP: usize = 8;

/// A line of the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewLine {
    Row(usize),
    /// That many unchanged rows, from row `first` on.
    Fold {
        first: usize,
        count: usize,
    },
}

/// How far lines longer than their pane are moved to the left.
#[derive(Debug, Default)]
pub struct Sideways {
    pub left: Cell<usize>,
    /// The farthest that still shows something new; drawing sets it for the lines on screen.
    pub most: Cell<usize>,
}

impl Sideways {
    pub fn scroll(&self, right: bool) {
        let left = self.left.get();
        if !right {
            self.left.set(left.saturating_sub(SIDE_STEP));
        } else if left < self.most.get() {
            self.left.set(left + SIDE_STEP);
        }
    }
}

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
    /// What is shown: the rows, long unchanged stretches folded.
    lines: Vec<ViewLine>,
    /// `z`: nothing is folded.
    is_whole: bool,
    /// The first line shown; drawing keeps it within the lines.
    pub top: Cell<usize>,
    /// The lines the window has room for, once drawn.
    pub height: Cell<usize>,
    pub sideways: Sideways,
    /// `x` on a file on disk was pressed, which asks first.
    pub is_asking: bool,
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
        let blocks = git::change_blocks(&rows);
        Self {
            path: path.to_path_buf(),
            title,
            left_title: "Last commit".to_string(),
            right_title: match right {
                Right::Editor => "Editor",
                Right::WorkingTree | Right::Commit => "Working tree",
            }
            .to_string(),
            right,
            lines: folded(rows.len(), &blocks),
            blocks,
            changed,
            old_highlights: syntax::highlight_text(path, base),
            new_highlights: syntax::highlight_text(path, current),
            base: base.to_string(),
            old,
            new,
            rows,
            current: None,
            is_whole: false,
            top: Cell::new(0),
            height: Cell::new(0),
            sideways: Sideways::default(),
            is_asking: false,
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
        if self.is_whole {
            view.toggle_whole();
        }
        view.top.set(self.top.get());
        view.sideways.left.set(self.sideways.left.get());
        view.current = self.current.filter(|&index| index < view.blocks.len());
        view
    }

    pub fn lines(&self) -> &[ViewLine] {
        &self.lines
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

    /// Which change is current, from 1.
    pub fn current_number(&self) -> Option<usize> {
        Some(self.current? + 1)
    }

    /// How many lines the changes add and remove.
    pub fn line_counts(&self) -> (usize, usize) {
        let count = |a, b| {
            let rows = self.rows.iter();
            rows.filter(|row| row.kind == a || row.kind == b).count()
        };
        (
            count(RowKind::Added, RowKind::Modified),
            count(RowKind::Removed, RowKind::Modified),
        )
    }

    /// Marks the change on line `line` of the right side (or the deletion just after it), and
    /// scrolls to it; whether there is one.
    pub fn show_change_at(&mut self, line: usize) -> bool {
        let at = |block: &ChangeBlock| {
            block.new.contains(&line) || (block.new.is_empty() && block.new.start == line + 1)
        };
        let Some(index) = self.blocks.iter().position(at) else {
            return false;
        };
        self.show(index);
        true
    }

    /// Makes change `index` current and scrolls to it.
    fn show(&mut self, index: usize) {
        self.current = Some(index);
        let line = self.line_of(self.blocks[index].rows.start);
        self.top.set(line.saturating_sub(CONTEXT_ROWS));
    }

    /// The line row `row` is on, or is folded in.
    fn line_of(&self, row: usize) -> usize {
        let is_past = |line: &ViewLine| match *line {
            ViewLine::Row(at) => at > row,
            ViewLine::Fold { first, .. } => first > row,
        };
        let past = self.lines.iter().position(is_past);
        past.unwrap_or(self.lines.len()).saturating_sub(1)
    }

    /// The row at the top of the window.
    fn top_row(&self) -> usize {
        match self.lines.get(self.top.get()) {
            Some(ViewLine::Row(row) | ViewLine::Fold { first: row, .. }) => *row,
            None => self.rows.len(),
        }
    }

    /// `z`: every line, or the long unchanged stretches folded again; the current change (or
    /// what was at the top) stays in sight.
    pub fn toggle_whole(&mut self) {
        let row = self.top_row();
        self.is_whole = !self.is_whole;
        self.lines = if self.is_whole {
            (0..self.rows.len()).map(ViewLine::Row).collect()
        } else {
            folded(self.rows.len(), &self.blocks)
        };
        match self.current {
            Some(index) => self.show(index),
            None => self.top.set(self.line_of(row)),
        }
    }

    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// The block `>>` acts on, once one was jumped to.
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
            .set(moved_within(self.top.get(), rows, self.lines.len()));
    }

    pub fn scroll_to_end(&mut self, is_bottom: bool) {
        self.top.set(if is_bottom { self.lines.len() } else { 0 });
    }

    /// `j` / `k`: through a current change taller than the window first, then to the next or
    /// previous one.
    pub fn next(&mut self, forward: bool) -> bool {
        let (top, height) = (self.top.get(), self.height.get());
        if let Some(block) = self.current_block().filter(|_| height > 0) {
            let first = self.line_of(block.rows.start);
            let last = self.line_of(block.rows.end.saturating_sub(1));
            let is_on_screen = first < top + height && last >= top;
            let goes_on = if forward {
                last >= top + height
            } else {
                first < top
            };
            if is_on_screen && goes_on {
                let step = (height / 2).max(1) as isize;
                self.scroll_by(if forward { step } else { -step });
                return true;
            }
        }
        self.jump_to_change(forward)
    }

    /// `]c` / `[c`: the next or previous changed block becomes current and comes into view,
    /// a few rows from the top; it wraps around. False when nothing changed.
    pub fn jump_to_change(&mut self, forward: bool) -> bool {
        let count = self.blocks.len();
        if count == 0 {
            return false;
        }
        let top = self.top_row();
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
        self.show(next);
        true
    }
}

/// `count` rows with the unchanged stretches away from the `blocks` folded; a text without
/// changes stays whole.
fn folded(count: usize, blocks: &[ChangeBlock]) -> Vec<ViewLine> {
    if blocks.is_empty() {
        return (0..count).map(ViewLine::Row).collect();
    }
    let mut lines = Vec::new();
    let mut at = 0;
    for index in 0..=blocks.len() {
        let next = blocks.get(index);
        // the context after the change before, and before the change after
        let first = if index == 0 { 0 } else { at + CONTEXT_ROWS };
        let last = next.map_or(count, |block| block.rows.start.saturating_sub(CONTEXT_ROWS));
        let end = next.map_or(count, |block| block.rows.end);
        if last >= first + MIN_FOLD {
            lines.extend((at..first).map(ViewLine::Row));
            lines.push(ViewLine::Fold {
                first,
                count: last - first,
            });
            at = last;
        }
        lines.extend((at..end).map(ViewLine::Row));
        at = end;
    }
    lines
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

    #[test]
    fn long_unchanged_stretches_fold_and_z_shows_them() {
        let base: String = (1..=40).map(|n| format!("{n}\n")).collect();
        let current = base
            .replace("\n10\n", "\nten\n")
            .replace("\n30\n", "\nthirty\n");
        let mut view = view(&base, &current);
        let folds = |view: &DiffView| -> Vec<(usize, usize)> {
            let lines = view.lines().iter();
            lines
                .filter_map(|line| match *line {
                    ViewLine::Fold { first, count } => Some((first, count)),
                    ViewLine::Row(_) => None,
                })
                .collect()
        };
        assert_eq!(folds(&view), [(0, 6), (13, 13), (33, 7)]);
        assert_eq!(view.lines().len(), 40 - 26 + 3);
        assert_eq!(view.line_counts(), (2, 2));
        // every row is there once, folded or not
        let rows: usize = view
            .lines()
            .iter()
            .map(|line| match line {
                ViewLine::Row(_) => 1,
                ViewLine::Fold { count, .. } => *count,
            })
            .sum();
        assert_eq!(rows, 40);

        view.jump_to_change(true);
        view.jump_to_change(true);
        view.toggle_whole();
        assert!(folds(&view).is_empty());
        assert_eq!(view.top.get(), 26, "the current change stays in sight");
        view.toggle_whole();
        assert_eq!(view.lines()[view.top.get()], ViewLine::Row(26));
        assert!(folds(&self::view("1\n2\n", "1\n2\n")).is_empty());
    }

    #[test]
    fn next_goes_through_a_tall_change_first() {
        let added: String = (0..30).map(|n| format!("new {n}\n")).collect();
        let mut view = view("a\nb\n", &format!("a\n{added}b\nend\n"));
        view.height.set(10);
        assert!(view.next(true));
        assert_eq!((view.current_number(), view.top.get()), (Some(1), 0));
        for top in [5, 10, 15, 20, 25] {
            view.next(true);
            assert_eq!((view.current_number(), view.top.get()), (Some(1), top));
        }
        view.next(true);
        assert_eq!(view.current_number(), Some(2));
        view.next(false);
        assert_eq!(view.current_number(), Some(1));
    }
}
