//! A file's diff in a pane, one column: the Commit window's and the Git panel's. A cursor goes
//! from change to change, or line to line; scrolling leaves it where it is.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::git::{self, DiffLine, DiffLineKind, LineId};
use crate::syntax::{self, LineHighlights};

/// Diff lines kept above a change the cursor goes to.
const CHUNK_CONTEXT: usize = 2;

/// What changed in one file.
#[derive(Debug)]
pub struct Preview {
    pub path: PathBuf,
    /// The diff's lines, or why there is none (a binary file).
    pub lines: Result<Vec<DiffLine>, String>,
    /// Each diff line's syntax colours: removed lines coloured as in the old text, the others
    /// as in the new one, so each side's strings and comments stay whole.
    pub highlights: Vec<LineHighlights>,
    /// How many changed blocks the diff has.
    pub block_count: usize,
    /// Tells the two texts from any others.
    pub id: u64,
}

impl Preview {
    /// The diff between a file's two texts, or why there are none.
    pub fn new(path: &Path, texts: Result<(String, String), String>) -> Self {
        let id = texts_id(&texts);
        let (lines, highlights) = match texts {
            Ok((base, current)) => {
                let lines = git::unified(&base, &current);
                let highlights = diff_highlights(path, &base, &current, &lines);
                (Ok(lines), highlights)
            }
            Err(reason) => (Err(reason), Vec::new()),
        };
        let lines_or_none = lines.as_deref().unwrap_or_default();
        let last = lines_or_none.iter().filter_map(|line| line.block).max();
        Self {
            path: path.to_path_buf(),
            block_count: last.map_or(0, |last| last + 1),
            lines,
            highlights,
            id,
        }
    }

    fn changed(&self) -> Vec<LineId> {
        let lines = self.lines.as_deref().unwrap_or_default();
        lines.iter().filter_map(DiffLine::id).collect()
    }
}

/// Tells a file's two texts from any others: a line of their diff is that line only there.
pub fn texts_id(texts: &Result<(String, String), String>) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    texts.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug, Default)]
pub struct DiffPane {
    preview: Option<Preview>,
    /// The changed line (an index into the diff's lines) the cursor is at.
    cursor: Option<usize>,
    /// Whether drawing keeps the cursor in view: until the diff is scrolled away from it.
    pub is_following: Cell<bool>,
    /// The first diff line shown; drawing keeps it within the diff.
    pub top: Cell<usize>,
    /// How many of its lines were drawn.
    pub height: Cell<usize>,
}

impl DiffPane {
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Shows `preview`: another file from its top, the same one where it was.
    pub fn show(&mut self, preview: Preview) {
        let before = self.preview.as_ref().filter(|it| it.path == preview.path);
        let is_same_file = before.is_some();
        let is_changed = before.is_some_and(|it| it.changed() != preview.changed());
        if !is_same_file {
            self.top.set(0);
            self.is_following.set(true);
        }
        if !is_same_file || is_changed {
            self.cursor = None;
        }
        self.preview = Some(preview);
    }

    pub fn clear(&mut self) {
        self.preview = None;
    }

    /// The cursor is at no change any more.
    pub fn leave(&mut self) {
        self.cursor = None;
    }

    pub fn has_changes(&self) -> bool {
        self.preview.as_ref().is_some_and(|it| it.block_count > 0)
    }

    /// The line the cursor is at (an index into the diff's lines).
    pub fn current_line(&self) -> Option<usize> {
        self.cursor
    }

    /// The changed block holding that line.
    pub fn current_chunk(&self) -> Option<usize> {
        let lines = self.preview.as_ref()?.lines.as_ref().ok()?;
        lines.get(self.cursor?)?.block
    }

    pub fn scroll(&mut self, lines: isize) {
        let top = self.top.get().saturating_add_signed(lines);
        self.top.set(top);
        self.is_following.set(false);
    }

    /// The first line of the next or previous changed block becomes the
    /// current one, and comes into view. A block taller than the pane is scrolled through
    /// first, so a long one can be read with the same keys.
    pub fn move_chunk(&mut self, forward: bool) {
        let Some(preview) = &self.preview else {
            return;
        };
        let (Ok(lines), count) = (&preview.lines, preview.block_count) else {
            return;
        };
        if count == 0 {
            return;
        }
        let ends = |block: usize| {
            let is_in = |line: &DiffLine| line.block == Some(block);
            let first = lines.iter().position(is_in).unwrap_or(0);
            (first, lines.iter().rposition(is_in).unwrap_or(first))
        };
        let (top, height) = (self.top.get(), self.height.get());
        let current = self.current_chunk();
        if let Some(chunk) = current.filter(|_| height > 0) {
            let (first, last) = ends(chunk);
            let half_page = (height / 2).max(1) as isize;
            if forward && last >= top + height {
                return self.scroll(half_page);
            }
            if !forward && first < top {
                return self.scroll(-half_page);
            }
        }
        let next = match current {
            Some(chunk) if forward => (chunk + 1).min(count - 1),
            Some(chunk) => chunk.saturating_sub(1),
            None if forward => 0,
            None => count - 1,
        };
        if Some(next) == current {
            return;
        }
        let (first, last) = ends(next);
        self.cursor = Some(first);
        self.is_following.set(true);
        if first < top || last >= top + height {
            self.top.set(first.saturating_sub(CHUNK_CONTEXT));
        }
    }

    /// The next or previous changed line becomes the current one, across blocks.
    pub fn move_line(&mut self, forward: bool) {
        let Some(Ok(lines)) = self.preview.as_ref().map(|preview| &preview.lines) else {
            return;
        };
        let at = self.cursor.unwrap_or(0);
        let is_changed = |index: &usize| lines[*index].id().is_some();
        let next = if forward {
            (at + 1..lines.len()).find(is_changed)
        } else {
            (0..at).rev().find(is_changed)
        };
        if next.is_some() {
            self.cursor = next;
            self.is_following.set(true);
        }
    }

    /// A click on line `index` of the diff: the cursor goes to it, if it changed.
    pub fn select_line(&mut self, index: usize) -> bool {
        let line = self
            .preview
            .as_ref()
            .and_then(|preview| preview.lines.as_ref().ok()?.get(index));
        let is_changed = line.is_some_and(|line| line.id().is_some());
        if is_changed {
            self.cursor = Some(index);
        }
        is_changed
    }
}

/// The syntax colours of each of `lines`, taken from the side of the diff it shows.
fn diff_highlights(
    path: &Path,
    base: &str,
    current: &str,
    lines: &[DiffLine],
) -> Vec<LineHighlights> {
    let old = syntax::highlight_text(path, base);
    let new = syntax::highlight_text(path, current);
    let of = |side: &[LineHighlights], number: Option<usize>| {
        number
            .and_then(|number| side.get(number - 1))
            .cloned()
            .unwrap_or_default()
    };
    lines
        .iter()
        .map(|line| match line.kind {
            DiffLineKind::Removed => of(&old, line.old),
            _ => of(&new, line.new),
        })
        .collect()
}
