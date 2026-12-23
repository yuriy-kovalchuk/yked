//! The blame card (`<Space>ghb`): the commit that last changed the cursor's line, with what the
//! line was before; for a line not committed yet, what it was at the last commit.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::diff_view::{DiffView, Right};
use crate::git::blame::{Blame, BlameCommit};
use crate::git::log;

/// Rows of a change shown, around the line asked about.
const MOST_ROWS: usize = 6;

pub struct BlameCard {
    pub path: PathBuf,
    pub line: usize,
    pub content: Content,
}

pub enum Content {
    /// Git is still reading the file's history.
    Loading,
    Commit {
        commit: Box<BlameCommit>,
        message: String,
        /// None when it couldn't be read, or the commit added the file.
        change: Option<Box<Change>>,
    },
    /// Not committed yet.
    Edited(Option<Box<Change>>),
}

/// The changed block a line is in: the rows of it to show.
pub struct Change {
    pub view: DiffView,
    pub rows: Range<usize>,
    /// How many more rows the block has.
    pub hidden: usize,
}

impl BlameCard {
    pub fn new(path: PathBuf, line: usize) -> Self {
        Self {
            path,
            line,
            content: Content::Loading,
        }
    }

    /// Takes what `blame` tells of the line, in the repository at `root`; `text` is the file
    /// as it is now.
    pub fn fill(&mut self, root: &Path, blame: &Blame, text: &str) {
        let Some((commit, line)) = blame.origin(self.line) else {
            let change = Change::at(&self.path, blame.committed_text(), text, self.line);
            self.content = Content::Edited(change);
            return;
        };
        let change = commit
            .texts(root)
            .filter(|_| !commit.is_first())
            .and_then(|(before, after)| Change::at(&self.path, &before, &after, line));
        self.content = Content::Commit {
            commit: Box::new(commit.clone()),
            message: log::message(root, &commit.hash).unwrap_or_else(|_| commit.summary.clone()),
            change,
        };
    }
}

impl Change {
    /// The change from `before` to `after` that `line` of `after` is in.
    fn at(path: &Path, before: &str, after: &str, line: usize) -> Option<Box<Self>> {
        let mut view = DiffView::new(path, String::new(), Right::Commit, before, after);
        if !view.show_change_at(line) {
            return None;
        }
        let block = view.current_block()?.rows.clone();
        let at = block
            .clone()
            .find(|&row| view.rows()[row].new == Some(line))
            .unwrap_or(block.start);
        let last_first = block.end.saturating_sub(MOST_ROWS).max(block.start);
        let first = at
            .saturating_sub(MOST_ROWS / 2)
            .clamp(block.start, last_first);
        let rows = first..(first + MOST_ROWS).min(block.end);
        Some(Box::new(Self {
            hidden: block.len() - rows.len(),
            view,
            rows,
        }))
    }
}
