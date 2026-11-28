//! The Git tool window (its Log tab): branches on the left, the log with its
//! branch graph in the middle, the selected commit's changed files and message on the right.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::branches::Branches;
use crate::git::graph::{self, Cell as GraphCell};
use crate::git::log::{self, Commit};
use crate::git::{Change, branch};

/// The panes, in the order `<Tab>` goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Branches,
    Log,
    Files,
}

/// The selected commit: its whole message and the files it changed.
pub struct Details {
    pub hash: String,
    pub message: String,
    pub files: Vec<Change>,
}

pub struct GitPanel {
    root: PathBuf,
    /// Only this file's history, for `<Space>gf`.
    path: Option<PathBuf>,
    pub pane: Pane,
    /// The branch list, as the Git Branches popup has it.
    pub branches: Branches,
    commits: Vec<Commit>,
    graph: Vec<Vec<GraphCell>>,
    filter: String,
    /// Whether keys type into the filter.
    pub is_filtering: bool,
    /// The commits the filter lets through, as indexes into `commits`.
    shown: Vec<usize>,
    /// Index into `shown`.
    selected: usize,
    details: Option<Details>,
    /// Index into the details' files.
    file: usize,
    /// The first log row shown; drawing keeps the selection in view.
    pub top: Cell<usize>,
    /// What the log was read at (branch, commit, ahead, behind), to know when to read again.
    pub read_at: String,
}

impl GitPanel {
    /// Every branch's log, or only `path`'s history.
    pub fn open(root: &Path, path: Option<&Path>) -> Result<Self, String> {
        let mut panel = Self {
            root: root.to_path_buf(),
            path: path.map(Path::to_path_buf),
            pane: Pane::Log,
            branches: Branches::new(Vec::new()),
            commits: Vec::new(),
            graph: Vec::new(),
            filter: String::new(),
            is_filtering: false,
            shown: Vec::new(),
            selected: 0,
            details: None,
            file: 0,
            top: Cell::new(0),
            read_at: String::new(),
        };
        panel.reload()?;
        Ok(panel)
    }

    /// Reads branches and log again (after a commit, checkout, fetch ...); the same commit
    /// stays selected if it is still there.
    pub fn reload(&mut self) -> Result<(), String> {
        let list = branch::branches(&self.root).map_err(|error| error.to_string())?;
        let selected_row = self.branches.selected_row();
        self.branches = Branches::new(list);
        if let Some(row) = selected_row
            && let Some(index) = self.branches.rows().iter().position(|&r| r == row)
        {
            self.branches.select(index);
        }
        let selected = self.selected_commit().map(|commit| commit.hash.clone());
        self.commits = log::log(&self.root, self.path.as_deref()).map_err(|e| e.to_string())?;
        self.graph = graph::rows(&self.commits);
        self.apply_filter();
        if let Some(at) = selected.and_then(|hash| {
            self.shown
                .iter()
                .position(|&index| self.commits[index].hash == hash)
        }) {
            self.selected = at;
        }
        self.load_details();
        Ok(())
    }

    /// The title: the whole log, or one file's history.
    pub fn title(&self) -> String {
        match &self.path {
            Some(path) => {
                let name = path.strip_prefix(&self.root).unwrap_or(path);
                format!("History: {}", name.display())
            }
            None => "Git Log".to_string(),
        }
    }

    /// A file as shown: from the repository's top folder.
    pub fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The commits shown, with their graph rows (none while filtering: lines would not join).
    pub fn shown(&self) -> impl Iterator<Item = (&Commit, Option<&[GraphCell]>)> {
        let has_graph = self.filter.is_empty();
        self.shown.iter().map(move |&index| {
            let graph = has_graph.then(|| self.graph[index].as_slice());
            (&self.commits[index], graph)
        })
    }

    /// Index of the selected commit among those shown.
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_commit(&self) -> Option<&Commit> {
        self.shown
            .get(self.selected)
            .map(|&index| &self.commits[index])
    }

    pub fn details(&self) -> Option<&Details> {
        self.details.as_ref()
    }

    pub fn selected_file_index(&self) -> usize {
        self.file
    }

    pub fn selected_file(&self) -> Option<&Change> {
        self.details.as_ref()?.files.get(self.file)
    }

    /// `<Tab>`: the next pane.
    pub fn next_pane(&mut self) {
        self.pane = match self.pane {
            Pane::Branches => Pane::Log,
            Pane::Log => Pane::Files,
            Pane::Files => Pane::Branches,
        };
    }

    /// `j` / `k` and the like, in the focused pane.
    pub fn move_by(&mut self, rows: isize) {
        let move_in =
            |at: usize, count: usize| at.saturating_add_signed(rows).min(count.saturating_sub(1));
        match self.pane {
            Pane::Branches => self.branches.move_by(rows),
            Pane::Log => {
                self.selected = move_in(self.selected, self.shown.len());
                self.load_details();
            }
            Pane::Files => {
                let count = self
                    .details
                    .as_ref()
                    .map_or(0, |details| details.files.len());
                self.file = move_in(self.file, count);
            }
        }
    }

    /// `/`: typing filters the log by message, author, hash or branch.
    pub fn start_filter(&mut self) {
        self.pane = Pane::Log;
        self.is_filtering = true;
    }

    /// `<CR>` keeps the filter, `<Esc>` clears it.
    pub fn stop_filter(&mut self, is_kept: bool) {
        self.is_filtering = false;
        if !is_kept {
            self.filter.clear();
            self.refilter();
        }
    }

    pub fn type_char(&mut self, c: char) {
        self.filter.push(c);
        self.refilter();
    }

    pub fn backspace(&mut self) {
        self.filter.pop();
        self.refilter();
    }

    fn refilter(&mut self) {
        let selected = self.shown.get(self.selected).copied();
        self.apply_filter();
        self.selected = selected
            .and_then(|index| self.shown.iter().position(|&shown| shown == index))
            .unwrap_or(0);
        self.load_details();
    }

    fn apply_filter(&mut self) {
        let filter = self.filter.to_lowercase();
        let matches = |commit: &Commit| {
            filter.is_empty()
                || commit.hash.starts_with(&filter)
                || commit.subject.to_lowercase().contains(&filter)
                || commit.author.to_lowercase().contains(&filter)
                || commit
                    .refs
                    .iter()
                    .any(|name| name.to_lowercase().contains(&filter))
        };
        self.shown = (0..self.commits.len())
            .filter(|&index| matches(&self.commits[index]))
            .collect();
        self.selected = self.selected.min(self.shown.len().saturating_sub(1));
    }

    /// Reads the selected commit's message and files, if not read already.
    fn load_details(&mut self) {
        let Some(commit) = self.selected_commit() else {
            self.details = None;
            return;
        };
        if self
            .details
            .as_ref()
            .is_some_and(|details| details.hash == commit.hash)
        {
            return;
        }
        self.details = Some(Details {
            hash: commit.hash.clone(),
            message: log::message(&self.root, &commit.hash).unwrap_or_default(),
            files: log::changed_files(&self.root, commit).unwrap_or_default(),
        });
        self.file = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit_all, git_repository};

    #[test]
    fn the_log_selects_commits_shows_their_files_and_filters() {
        let dir = git_repository("panel", &[("a.txt", "1\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "change a");
        std::fs::write(dir.join("b.txt"), "B\n").unwrap();
        commit_all(&dir, "change b");

        let mut panel = GitPanel::open(&dir, None).unwrap();
        assert_eq!(panel.pane, Pane::Log);
        assert_eq!(panel.shown().count(), 3);
        assert_eq!(panel.details().unwrap().message, "change b");
        panel.move_by(1);
        assert_eq!(panel.selected_commit().unwrap().subject, "change a");
        panel.next_pane();
        assert_eq!(panel.selected_file().unwrap().path, dir.join("a.txt"));

        panel.start_filter();
        "START".chars().for_each(|c| panel.type_char(c));
        assert_eq!(panel.shown().count(), 1, "case doesn't matter");
        assert!(panel.shown().all(|(_, graph)| graph.is_none()), "no graph");
        assert_eq!(panel.selected_commit().unwrap().subject, "start");
        panel.stop_filter(false);
        assert_eq!(panel.shown().count(), 3);
        assert_eq!(panel.selected_commit().unwrap().subject, "start", "stays");

        std::fs::write(dir.join("a.txt"), "3\n").unwrap();
        commit_all(&dir, "change a again");
        panel.reload().unwrap();
        assert_eq!(panel.shown().count(), 4);
        assert_eq!(panel.selected_commit().unwrap().subject, "start");

        let history = GitPanel::open(&dir, Some(&dir.join("b.txt"))).unwrap();
        assert_eq!(history.shown().count(), 2);
        assert_eq!(history.title(), "History: b.txt");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
