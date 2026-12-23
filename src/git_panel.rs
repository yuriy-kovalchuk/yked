//! The Git panel: branches on the left; the log with its branch graph beside them; under it the
//! selected commit, its message and changed files, and the selected file's diff. The diff and the
//! line counts are read on another thread, so going through the log never waits for them.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use ratatui::layout::Rect;

use crate::branches::{Branches, Row};
use crate::change_tree::{self, DisplayRow};
use crate::diff_pane::{DiffPane, Preview};
use crate::git::graph::{self, Cell as GraphCell};
use crate::git::log::{self, Commit};
use crate::git::{Change, branch, remotes, tag};
use crate::popup::QueryInput;
use crate::text::moved_within;

/// How close to the last commit read the selection gets before more are read.
const LOAD_AHEAD: usize = 100;

/// The panes, in the order `<Tab>` goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Branches,
    Log,
    Files,
    /// The selected file's diff; the whole message while no file is selected.
    Diff,
}

/// The lines between the panes, which a drag moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    /// Right of the branches.
    Branches,
    /// Between the log and the commit under it.
    Commit,
    /// Between the commit's files and the diff.
    Files,
}

impl Divider {
    /// What of a mouse position a drag of it follows: the column, or the row.
    pub fn position(self, column: u16, row: u16) -> u16 {
        match self {
            Divider::Branches | Divider::Files => column,
            Divider::Commit => row,
        }
    }
}

/// The columns the branches start with, and the files at most.
const BRANCHES_WIDTH: u16 = 30;
const FILES_WIDTH: u16 = 44;
/// The least a drag leaves a pane, and the log beside the branches.
const MIN_PANE_WIDTH: u16 = 10;
const MIN_LOG_WIDTH: u16 = 40;
const MIN_PANE_HEIGHT: u16 = 4;
/// Narrower than this the branches show only while keys go to them; lower than that only the log
/// or only the commit shows; and beside less than this only the files or only the diff.
const ROOMY_WIDTH: u16 = 110;
const ROOMY_HEIGHT: u16 = 16;
const ROOMY_COMMIT_WIDTH: u16 = 50;
/// Where the panes are until the panel is first drawn.
const FIRST_PANES_AREA: Rect = Rect {
    x: 1,
    y: 3,
    width: 148,
    height: 32,
};

/// Where each pane and divider is, when it shows.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Areas {
    pub branches: Option<Rect>,
    pub log: Option<Rect>,
    pub files: Option<Rect>,
    pub diff: Option<Rect>,
    pub dividers: Vec<(Divider, Rect)>,
}

/// The lines added and removed, by file.
type Counts = HashMap<PathBuf, (usize, usize)>;

/// What was read of a commit on another thread.
struct Loaded {
    hash: String,
    counts: Option<Counts>,
    preview: Option<Preview>,
}

/// The selected commit: its whole message and the files it changed.
pub struct Details {
    pub hash: String,
    pub message: String,
    pub files: Vec<Change>,
    /// The files as a tree, closed folders' left out.
    pub rows: Vec<DisplayRow>,
    /// None until they are read.
    pub counts: Option<Counts>,
}

pub struct GitPanel {
    root: PathBuf,
    /// Only this file's history, for `<Space>gf`.
    path: Option<PathBuf>,
    /// Only this branch's commits, after `<CR>` on it in the Branches pane.
    branch: Option<String>,
    /// How many commits are read; it grows by `page` as the selection nears the end.
    limit: usize,
    page: usize,
    pub pane: Pane,
    /// The branch list, as the Git Branches popup has it.
    pub branches: Branches,
    commits: Vec<Commit>,
    graph: Vec<Vec<GraphCell>>,
    filter: String,
    /// The cursor's char offset into the filter.
    filter_cursor: usize,
    /// The pane whose list `/` is typing into, while it is.
    filtering: Option<Pane>,
    /// The commits the filter lets through, as indexes into `commits`.
    shown: Vec<usize>,
    /// Index into `shown`.
    selected: usize,
    details: Option<Details>,
    /// The selected line of the files: 0 is the one that sums them up, the tree's follow.
    file: usize,
    /// The first line of the files shown.
    pub file_top: Cell<usize>,
    /// The folders closed, in every commit.
    closed: HashSet<PathBuf>,
    pub diff: DiffPane,
    /// The commit and file `diff` is of.
    diff_of: Option<(String, PathBuf)>,
    /// The first line shown of the whole message.
    pub message_top: Cell<usize>,
    loading: Option<Receiver<Loaded>>,
    /// The first log row shown; drawing keeps the selection in view.
    pub top: Cell<usize>,
    /// The columns of the branches; those of the files and the rows of the commit once dragged.
    branches_width: u16,
    files_width: Option<u16>,
    commit_height: Option<u16>,
    /// Where the panes were drawn, so a drag of a divider works in screen cells.
    panes_area: Cell<Rect>,
    /// What the log was read at (branch, commit, ahead, behind), to know when to read again.
    pub read_at: String,
}

impl GitPanel {
    /// Every branch's log, or only `path`'s history.
    pub fn open(root: &Path, path: Option<&Path>) -> Result<Self, String> {
        Self::open_paged(root, path, log::PAGE)
    }

    /// The same, reading `page` commits at a time.
    fn open_paged(root: &Path, path: Option<&Path>, page: usize) -> Result<Self, String> {
        let mut panel = Self {
            root: root.to_path_buf(),
            path: path.map(Path::to_path_buf),
            branch: None,
            limit: page,
            page,
            pane: Pane::Log,
            branches: Branches::new(Vec::new(), Vec::new(), Vec::new()),
            commits: Vec::new(),
            graph: Vec::new(),
            filter: String::new(),
            filter_cursor: 0,
            filtering: None,
            shown: Vec::new(),
            selected: 0,
            details: None,
            file: 0,
            file_top: Cell::new(0),
            closed: HashSet::new(),
            diff: DiffPane::default(),
            diff_of: None,
            message_top: Cell::new(0),
            loading: None,
            top: Cell::new(0),
            branches_width: BRANCHES_WIDTH,
            files_width: None,
            commit_height: None,
            panes_area: Cell::new(FIRST_PANES_AREA),
            read_at: String::new(),
        };
        panel.reload()?;
        Ok(panel)
    }

    /// Where the panes go in `body`: the focused one always shows.
    pub fn areas(&self, body: Rect) -> Areas {
        self.panes_area.set(body);
        let mut areas = Areas::default();
        let mut right = body;
        if body.width >= ROOMY_WIDTH || self.pane == Pane::Branches {
            let most = body.width.saturating_sub(1 + MIN_LOG_WIDTH);
            let width = self.branches_width.min(most.max(MIN_PANE_WIDTH));
            let [branches, line, rest] = split_columns(body, width);
            areas.branches = Some(branches);
            areas.dividers.push((Divider::Branches, line));
            right = rest;
        }
        let is_in_commit = matches!(self.pane, Pane::Files | Pane::Diff);
        let mut commit = right;
        if body.height >= ROOMY_HEIGHT {
            // the log keeps a little less than half
            let height = self.commit_height.unwrap_or(right.height * 11 / 20);
            let height = height.clamp(MIN_PANE_HEIGHT, right.height - 1 - MIN_PANE_HEIGHT);
            let log = right.height - 1 - height;
            areas.log = Some(Rect {
                height: log,
                ..right
            });
            let line = Rect::new(right.x, right.y + log, right.width, 1);
            areas.dividers.push((Divider::Commit, line));
            commit = Rect::new(right.x, line.y + 1, right.width, height);
        } else if !is_in_commit {
            areas.log = Some(right);
            return areas;
        }
        if commit.width >= ROOMY_COMMIT_WIDTH {
            let width = self
                .files_width
                .unwrap_or(FILES_WIDTH.min(commit.width * 2 / 5))
                .clamp(MIN_PANE_WIDTH, commit.width - 1 - MIN_PANE_WIDTH);
            let [files, line, diff] = split_columns(commit, width);
            areas.files = Some(files);
            areas.diff = Some(diff);
            areas.dividers.push((Divider::Files, line));
        } else if self.pane == Pane::Diff {
            areas.diff = Some(commit);
        } else {
            areas.files = Some(commit);
        }
        areas
    }

    /// A drag moves `divider` to the mouse's column or row `at`; it stops where a pane would
    /// get too small to read.
    pub fn drag_divider(&mut self, divider: Divider, at: u16) {
        let body = self.panes_area.get();
        let areas = self.areas(body);
        match divider {
            Divider::Branches => {
                let most = body.width.saturating_sub(1 + MIN_LOG_WIDTH);
                let width = at.saturating_sub(body.x);
                self.branches_width = width.clamp(MIN_PANE_WIDTH, most.max(MIN_PANE_WIDTH));
            }
            Divider::Commit => {
                let most = body.height.saturating_sub(1 + MIN_PANE_HEIGHT);
                let height = body.bottom().saturating_sub(at + 1);
                self.commit_height = Some(height.clamp(MIN_PANE_HEIGHT, most.max(MIN_PANE_HEIGHT)));
            }
            Divider::Files => {
                if let (Some(files), Some(diff)) = (areas.files, areas.diff) {
                    let most = files.width + diff.width - MIN_PANE_WIDTH;
                    let width = at.saturating_sub(files.x);
                    self.files_width = Some(width.clamp(MIN_PANE_WIDTH, most));
                }
            }
        }
    }

    /// Reads branches, tags, remotes and log again (after a commit, checkout, fetch ...);
    /// the same commit and the same line of the Branches pane stay selected.
    pub fn reload(&mut self) -> Result<(), String> {
        let list = branch::branches(&self.root).map_err(|error| error.to_string())?;
        let (selected_row, query) = (
            // the first time there is nothing to come back to
            self.branches
                .selected_row()
                .filter(|_| !self.commits.is_empty()),
            self.branches.query().to_string(),
        );
        self.branches = Branches::new(list, tag::tags(&self.root)?, remotes::remotes(&self.root)?);
        // reading again keeps the filter typed in the Branches pane
        self.branches.set_query(&query);
        if let Some(row) = selected_row
            && let Some(index) = self.branches.rows().iter().position(|&r| r == row)
        {
            self.branches.select(index);
        }
        let selected = self.selected_commit().map(|commit| commit.hash.clone());
        let (path, branch) = (self.path.as_deref(), self.branch.clone());
        self.commits = match log::log(&self.root, path, branch.as_deref(), self.limit) {
            Ok(commits) => commits,
            // the branch or tag the Log was limited to is gone: read every branch again
            Err(_) if branch.is_some() => {
                self.branch = None;
                log::log(&self.root, path, None, self.limit).map_err(|error| error.to_string())?
            }
            Err(error) => return Err(error.to_string()),
        };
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

    /// Which commits the log is of: every branch's, one's, or those that changed one file.
    pub fn scope(&self) -> String {
        let only = self.branch.as_ref().map(|branch| format!("only {branch}"));
        match (&self.path, only) {
            (Some(path), only) => {
                let history = format!("history of {}", self.relative(path));
                only.map_or(history.clone(), |only| format!("{history}, {only}"))
            }
            (None, Some(only)) => only,
            (None, None) => "all branches".to_string(),
        }
    }

    /// The branch the log is limited to, if any.
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// `<CR>` in the Branches pane: the log shows only the selected branch or tag, or
    /// every branch again when it already did.
    pub fn toggle_branch_filter(&mut self) -> Result<(), String> {
        let name = match self.branches.selected_row() {
            Some(Row::Branch(index)) => self.branches.branch(index).name.clone(),
            Some(Row::Tag(index)) => self.branches.tag(index).name.clone(),
            _ => return Ok(()),
        };
        self.branch = (self.branch.as_ref() != Some(&name)).then_some(name);
        self.selected = 0;
        self.reload()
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

    /// How many commits are read, the filtered out ones too.
    pub fn commit_count(&self) -> usize {
        self.commits.len()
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

    /// Selects the commit `hash` in the log, reading older commits until it is there and
    /// clearing a filter that hides it; false when the log doesn't have it.
    pub fn select_commit(&mut self, hash: &str) -> bool {
        // an older commit than those read so far: read on until it is there
        while !self.commits.iter().any(|commit| commit.hash == hash) && !self.is_complete() {
            self.limit += self.page;
            if self.reload().is_err() {
                return false;
            }
        }
        let Some(index) = self.commits.iter().position(|commit| commit.hash == hash) else {
            return false;
        };
        if !self.shown.contains(&index) {
            self.filter.clear();
            self.apply_filter();
        }
        self.pane = Pane::Log;
        self.selected = self
            .shown
            .iter()
            .position(|&shown| shown == index)
            .unwrap_or(0);
        self.load_details();
        true
    }

    pub fn details(&self) -> Option<&Details> {
        self.details.as_ref()
    }

    /// The selected line of the files: 0 sums them up, the tree's rows follow.
    pub fn selected_file_line(&self) -> usize {
        self.file
    }

    /// The selected line of the tree; none on the one that sums the files up.
    pub fn selected_row(&self) -> Option<&DisplayRow> {
        self.details.as_ref()?.rows.get(self.file.checked_sub(1)?)
    }

    pub fn selected_file(&self) -> Option<&Change> {
        match self.selected_row()? {
            DisplayRow::File { index, .. } => self.details.as_ref()?.files.get(*index),
            DisplayRow::Folder { .. } => None,
        }
    }

    /// The lines the files under `folder` add and remove, once they are read.
    pub fn folder_counts(&self, folder: &Path) -> (usize, usize) {
        let counts = self.details.as_ref().and_then(|it| it.counts.as_ref());
        let files = counts.into_iter().flatten();
        files
            .filter(|(path, _)| path.starts_with(folder))
            .fold((0, 0), |sum, (_, &(added, removed))| {
                (sum.0 + added, sum.1 + removed)
            })
    }

    /// `l` opens the selected folder; `h` closes it, or goes to the one above, as in the
    /// Project tree.
    pub fn fold(&mut self, open: bool) {
        if self.pane != Pane::Files {
            return;
        }
        match self.selected_row() {
            Some(DisplayRow::Folder { is_open, .. }) if *is_open != open => self.toggle_folder(),
            Some(_) if !open => {
                let rows = self.details.as_ref().map_or(&[][..], |it| &it.rows);
                if let Some(parent) = change_tree::parent(rows, self.file - 1) {
                    self.file = parent + 1;
                    self.load_changes();
                }
            }
            _ => {}
        }
    }

    /// The selected folder's files shown or hidden, in every commit.
    pub fn toggle_folder(&mut self) {
        let Some(DisplayRow::Folder { path, .. }) = self.selected_row() else {
            return;
        };
        let path = path.clone();
        if !self.closed.remove(&path) {
            self.closed.insert(path);
        }
        if let Some(details) = &mut self.details {
            details.rows = tree(&self.root, &details.files, &self.closed);
        }
    }

    /// `<Tab>`: the next pane.
    pub fn next_pane(&mut self) {
        self.focus(match self.pane {
            Pane::Branches => Pane::Log,
            Pane::Log => Pane::Files,
            Pane::Files => Pane::Diff,
            Pane::Diff => Pane::Branches,
        });
    }

    pub fn focus(&mut self, pane: Pane) {
        self.pane = pane;
        if pane == Pane::Diff && self.diff.current_line().is_none() {
            self.diff.move_chunk(true);
        }
    }

    /// `<Esc>`: from the diff to the files, from those to the log; false when there already.
    pub fn back(&mut self) -> bool {
        match self.pane {
            Pane::Diff => self.pane = Pane::Files,
            Pane::Files => self.pane = Pane::Log,
            Pane::Branches | Pane::Log => return false,
        }
        true
    }

    /// `j` / `k` and the like, in the focused pane.
    pub fn move_by(&mut self, rows: isize) {
        self.move_in(self.pane, rows);
    }

    /// The same in `pane`: the mouse wheel moves what is under it.
    pub fn move_in(&mut self, pane: Pane, rows: isize) {
        match pane {
            Pane::Branches => self.branches.move_by(rows),
            Pane::Log => {
                self.selected = moved_within(self.selected, rows, self.shown.len());
                self.read_more_near_the_end();
                self.load_details();
            }
            Pane::Files => {
                self.file = moved_within(self.file, rows, self.file_lines());
                self.load_changes();
            }
            Pane::Diff if self.selected_file().is_none() => {
                let top = self.message_top.get().saturating_add_signed(rows);
                self.message_top.set(top);
            }
            Pane::Diff if rows.abs() == 1 && self.diff.has_changes() => {
                self.diff.move_chunk(rows > 0);
            }
            Pane::Diff => self.diff.scroll(rows),
        }
    }

    /// The lines of the files: the one that sums them up, then the tree's.
    fn file_lines(&self) -> usize {
        self.details.as_ref().map_or(0, |it| it.rows.len() + 1)
    }

    /// Near the last commit read, while git has more: the next page is read too, the
    /// selection staying on its commit. A filter showing few commits reads on as it moves.
    fn read_more_near_the_end(&mut self) {
        let is_near_end = self.selected + LOAD_AHEAD >= self.shown.len();
        let may_have_more = self.commits.len() >= self.limit;
        if is_near_end && may_have_more {
            self.limit += self.page;
            // what was read stays shown if git fails now
            let _ = self.reload();
        }
    }

    /// A click on the `line`-th row drawn in `pane`: that pane takes focus and the row under
    /// the mouse is selected (a group title or a "keep typing" hint selects nothing;
    /// in the diff, a line that didn't change neither).
    pub fn click(&mut self, pane: Pane, line: usize) {
        self.pane = pane;
        match pane {
            Pane::Branches => self.branches.select(line),
            Pane::Log => {
                self.selected = line.min(self.shown.len().saturating_sub(1));
                self.load_details();
            }
            Pane::Files => {
                self.file = line.min(self.file_lines().saturating_sub(1));
                self.load_changes();
            }
            Pane::Diff => {
                self.diff.select_line(line);
            }
        }
    }

    /// Whether every commit is read, or more may follow.
    pub fn is_complete(&self) -> bool {
        self.commits.len() < self.limit
    }

    /// `/`: typing filters the refs in the Branches pane, or the log from any other pane.
    pub fn start_filter(&mut self) {
        if self.pane == Pane::Branches {
            self.filtering = Some(Pane::Branches);
            // the cursor sits where the typing goes: at the end of what is there
            self.branches.move_cursor(isize::MAX);
        } else {
            self.pane = Pane::Log;
            self.filtering = Some(Pane::Log);
            self.filter_cursor = self.filter.chars().count();
        }
    }

    /// The pane `/` is typing a filter for, if any.
    pub fn filtering(&self) -> Option<Pane> {
        self.filtering
    }

    /// `<CR>` keeps the filter, `<Esc>` clears it.
    pub fn stop_filter(&mut self, is_kept: bool) {
        let filtered = self.filtering.take();
        if is_kept {
            return;
        }
        match filtered {
            Some(Pane::Branches) => self.branches.set_query(""),
            _ => {
                self.filter.clear();
                self.filter_cursor = 0;
                self.refilter();
            }
        }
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
        let Some(commit) = self.selected_commit().cloned() else {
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
        let files = log::changed_files(&self.root, &commit).unwrap_or_default();
        let rows = tree(&self.root, &files, &self.closed);
        // the file whose history this is, else the first one
        let is_wanted = |row: &DisplayRow| match (row, &self.path) {
            (DisplayRow::File { index, .. }, Some(path)) => files[*index].path == *path,
            (DisplayRow::File { .. }, None) => true,
            (DisplayRow::Folder { .. }, _) => false,
        };
        let is_file = |row: &DisplayRow| matches!(row, DisplayRow::File { .. });
        let file = rows
            .iter()
            .position(is_wanted)
            .or_else(|| rows.iter().position(is_file));
        self.file = file.map_or(0, |row| row + 1);
        self.file_top.set(0);
        self.message_top.set(0);
        self.details = Some(Details {
            hash: commit.hash.clone(),
            message: log::message(&self.root, &commit.hash).unwrap_or_default(),
            files,
            rows,
            counts: None,
        });
        self.load_changes();
    }

    /// Reads the line counts and the selected file's diff on another thread, if they aren't
    /// read already; `poll` takes them in. One at a time: a held `j` doesn't pile them up.
    fn load_changes(&mut self) {
        let (Some(details), Some(commit)) = (&self.details, self.selected_commit()) else {
            self.diff.clear();
            return;
        };
        let change = self.selected_file().cloned();
        let wanted = change
            .as_ref()
            .map(|change| (details.hash.clone(), change.path.clone()));
        let needs_counts = details.counts.is_none();
        let needs_diff = self.diff_of != wanted;
        let commit = commit.clone();
        if needs_diff {
            // another commit's diff of the same file is not this one's
            self.diff.clear();
            self.diff_of = None;
        }
        let change = change.filter(|_| needs_diff);
        if self.loading.is_some() || (!needs_counts && change.is_none()) {
            return;
        }
        let (sender, answer) = mpsc::channel();
        let root = self.root.clone();
        std::thread::spawn(move || {
            let counts = needs_counts.then(|| log::line_counts(&root, &commit).unwrap_or_default());
            let preview =
                change.map(|it| Preview::new(&it.path, log::file_texts(&root, &commit, &it)));
            // nobody listens once the panel has closed
            let _ = sender.send(Loaded {
                hash: commit.hash,
                counts,
                preview,
            });
        });
        self.loading = Some(answer);
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Takes in what was read; true when there is something new to draw.
    pub fn poll(&mut self) -> bool {
        let Some(answer) = &self.loading else {
            return false;
        };
        let loaded = match answer.try_recv() {
            Ok(loaded) => loaded,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.loading = None;
                return true;
            }
        };
        self.loading = None;
        let path = self.selected_file().map(|change| change.path.clone());
        if let Some(details) = self.details.as_mut().filter(|it| it.hash == loaded.hash) {
            if let Some(counts) = loaded.counts {
                details.counts = Some(counts);
            }
            if let Some(preview) = loaded.preview
                && path.as_ref() == Some(&preview.path)
            {
                self.diff_of = Some((loaded.hash, preview.path.clone()));
                self.diff.show(preview);
                self.focus(self.pane);
            }
        }
        // the selection may have moved on meanwhile
        self.load_changes();
        true
    }

    /// Waits for what is being read (tests only; the app polls instead).
    #[cfg(test)]
    pub fn wait(&mut self) {
        while self.is_loading() {
            self.poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

/// The tree of a commit's files, those in `closed` folders left out.
fn tree(root: &Path, files: &[Change], closed: &HashSet<PathBuf>) -> Vec<DisplayRow> {
    change_tree::rows(root, files, 0..files.len(), &|folder| {
        closed.contains(folder)
    })
}

/// `area` cut into its first `width` columns, a divider and the rest.
fn split_columns(area: Rect, width: u16) -> [Rect; 3] {
    let width = width.min(area.width);
    let line = u16::from(area.width > width);
    [
        Rect { width, ..area },
        Rect::new(area.x + width, area.y, line, area.height),
        Rect::new(
            area.x + width + line,
            area.y,
            area.width - width - line,
            area.height,
        ),
    ]
}

/// Typing filters the pane being filtered.
impl QueryInput for GitPanel {
    fn typed(&self) -> &str {
        if self.filtering == Some(Pane::Branches) {
            self.branches.typed()
        } else {
            &self.filter
        }
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        if self.filtering == Some(Pane::Branches) {
            self.branches.edit_query(edit);
            return;
        }
        edit(&mut self.filter);
        self.refilter();
    }

    fn cursor(&self) -> usize {
        if self.filtering == Some(Pane::Branches) {
            self.branches.cursor()
        } else {
            self.filter_cursor.min(self.filter.chars().count())
        }
    }

    fn set_cursor(&mut self, at: usize) {
        if self.filtering == Some(Pane::Branches) {
            self.branches.set_cursor(at);
        } else {
            self.filter_cursor = at.min(self.filter.chars().count());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit_all, git_repository};

    #[test]
    fn dragging_a_divider_resizes_the_panes_and_leaves_each_room() {
        let dir = git_repository("panel-widths", &[("a.txt", "1\n")]);
        let mut panel = GitPanel::open(&dir, None).unwrap();
        let body = Rect::new(1, 1, 140, 40);
        let sizes = |panel: &GitPanel| {
            let areas = panel.areas(body);
            let width = |area: Option<Rect>| area.unwrap().width;
            let log = areas.log.unwrap();
            (width(areas.branches), log.height, width(areas.files))
        };
        assert_eq!(sizes(&panel), (30, 17, 43), "as they start");

        // the pane before a divider ends at the mouse
        panel.drag_divider(Divider::Branches, 33);
        panel.drag_divider(Divider::Commit, 11);
        panel.drag_divider(Divider::Files, 64);
        assert_eq!(sizes(&panel), (32, 10, 30));
        // ... but leaves the pane after it room
        panel.drag_divider(Divider::Branches, 200);
        panel.drag_divider(Divider::Commit, 200);
        panel.drag_divider(Divider::Files, 200);
        assert_eq!(
            sizes(&panel),
            (99, 35, 40),
            "the files alone: no room for the diff beside them"
        );
        // ... nor gets too small to read itself
        panel.drag_divider(Divider::Branches, 0);
        panel.drag_divider(Divider::Commit, 0);
        panel.drag_divider(Divider::Files, 0);
        assert_eq!(sizes(&panel), (10, 4, 10));
    }

    #[test]
    fn a_small_panel_shows_the_pane_keys_go_to() {
        let dir = git_repository("panel-small", &[("a.txt", "1\n")]);
        let mut panel = GitPanel::open(&dir, None).unwrap();
        let body = Rect::new(0, 0, 80, 10);
        let shown = |panel: &GitPanel| {
            let areas = panel.areas(body);
            [areas.branches, areas.log, areas.files, areas.diff].map(|area| area.is_some())
        };
        assert_eq!(shown(&panel), [false, true, false, false]);
        panel.next_pane();
        assert_eq!(shown(&panel), [false, false, true, true]);
        panel.next_pane();
        panel.next_pane();
        assert_eq!(shown(&panel), [true, true, false, false]);
    }

    #[test]
    fn a_commits_files_are_a_tree_with_counts_and_the_selected_ones_diff() {
        let dir = git_repository(
            "panel-tree",
            &[
                ("src/ui/b.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n"),
                ("src/c.txt", "c\n"),
            ],
        );
        std::fs::write(dir.join("src/ui/b.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n").unwrap();
        std::fs::write(dir.join("src/c.txt"), "c\nd\n").unwrap();
        commit_all(&dir, "both");
        let mut panel = GitPanel::open(&dir, None).unwrap();
        panel.wait();
        // src, src/ui, its file, then src's own; the first file is selected, its diff read
        assert_eq!(panel.details().unwrap().rows.len(), 4);
        assert_eq!(
            panel.selected_file().unwrap().path,
            dir.join("src/ui/b.txt")
        );
        assert_eq!(panel.folder_counts(&dir.join("src")), (3, 2));
        assert_eq!(panel.diff.preview().unwrap().block_count, 2);

        // <CR> on the commit goes to its files; h: the folder above, then closes it
        panel.next_pane();
        panel.fold(false);
        assert!(
            matches!(panel.selected_row(), Some(DisplayRow::Folder { name, .. }) if name == "ui")
        );
        assert!(panel.diff.preview().is_none(), "a folder has no diff");
        panel.fold(false);
        assert_eq!(panel.details().unwrap().rows.len(), 3);
        panel.fold(true);
        assert_eq!(panel.details().unwrap().rows.len(), 4);

        // in the diff j goes from change to change, <Esc> back out
        panel.move_by(1);
        panel.next_pane();
        panel.wait();
        assert_eq!(panel.diff.current_chunk(), Some(0));
        panel.move_by(1);
        assert_eq!(panel.diff.current_chunk(), Some(1));
        assert!(panel.back() && panel.back());
        assert_eq!((panel.pane, panel.back()), (Pane::Log, false));

        // the same file in another commit is another diff
        panel.move_by(1);
        panel.wait();
        assert_eq!(
            panel.selected_file().unwrap().path,
            dir.join("src/ui/b.txt")
        );
        assert_eq!(panel.diff.preview().unwrap().block_count, 1, "all new");
    }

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

        // a commit asked for by hash is selected, even one the filter hides
        let first = panel.shown().last().unwrap().0.hash.clone();
        panel.start_filter();
        "again".chars().for_each(|c| panel.type_char(c));
        panel.stop_filter(true);
        assert!(panel.select_commit(&first));
        assert_eq!(panel.filter(), "");
        assert_eq!(panel.selected_commit().unwrap().subject, "start");
        assert!(!panel.select_commit("0123456789"));

        // <CR> on a branch: only its commits; again: every branch
        crate::git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("b.txt"), "other\n").unwrap();
        commit_all(&dir, "on other");
        crate::git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        panel.reload().unwrap();
        assert_eq!(panel.shown().count(), 5);
        let row = |panel: &GitPanel, name: &str| {
            let rows = panel.branches.rows();
            rows.iter().position(|row| {
                matches!(row, Row::Branch(index) if panel.branches.branch(*index).name == name)
            })
        };
        let at = row(&panel, "other").unwrap();
        panel.branches.select(at);
        panel.toggle_branch_filter().unwrap();
        assert_eq!(panel.branch(), Some("other"));
        let subjects: Vec<_> = panel
            .shown()
            .map(|(commit, _)| commit.subject.clone())
            .collect();
        assert_eq!(
            subjects,
            [
                "on other",
                "change a again",
                "change b",
                "change a",
                "start"
            ]
        );
        let at = row(&panel, "main").unwrap();
        panel.branches.select(at);
        panel.toggle_branch_filter().unwrap();
        assert_eq!(panel.branch(), Some("main"));
        assert_eq!(panel.shown().count(), 4, "main doesn't have 'on other'");
        panel.toggle_branch_filter().unwrap();
        assert_eq!((panel.branch(), panel.shown().count()), (None, 5));

        // a page at a time: more are read as the selection nears the end
        let mut paged = GitPanel::open_paged(&dir, None, 2).unwrap();
        assert_eq!((paged.shown().count(), paged.is_complete()), (2, false));
        paged.move_by(1);
        assert_eq!(paged.shown().count(), 4);
        assert_eq!(
            paged.selected_commit().unwrap().subject,
            "change a again",
            "kept"
        );
        paged.move_by(isize::MAX);
        paged.move_by(isize::MAX);
        assert_eq!((paged.shown().count(), paged.is_complete()), (5, true));
        let mut paged = GitPanel::open_paged(&dir, None, 2).unwrap();
        assert!(paged.select_commit(&first), "the oldest, read on to");

        let history = GitPanel::open(&dir, Some(&dir.join("b.txt"))).unwrap();
        assert_eq!(history.shown().count(), 2);
        assert_eq!(history.scope(), "history of b.txt");
    }

    #[test]
    fn the_log_forgets_a_filter_whose_branch_or_tag_went_away() {
        let dir = git_repository("filter-gone", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "change a");
        tag::create(&dir, "v1", "HEAD").unwrap();
        let mut panel = GitPanel::open(&dir, None).unwrap();
        let at = panel
            .branches
            .rows()
            .iter()
            .position(|row| matches!(row, Row::Tag(_)))
            .unwrap();
        panel.branches.select(at);
        panel.toggle_branch_filter().unwrap();
        assert_eq!(panel.branch(), Some("v1"));

        tag::delete(&dir, "v1").unwrap();
        panel.reload().unwrap();
        assert_eq!(
            panel.branch(),
            None,
            "the filter that no longer exists goes"
        );
        assert_eq!(panel.shown().count(), 2);
    }

    #[test]
    fn the_branches_pane_filters_its_own_list_and_the_log_keeps_its_own() {
        let dir = git_repository("refs-filter", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "change a");
        tag::create(&dir, "v1", "HEAD").unwrap();
        branch::new_branch(&dir, "topic", "main").unwrap();
        let mut panel = GitPanel::open(&dir, None).unwrap();
        panel.pane = Pane::Branches;
        panel.start_filter();
        assert_eq!(panel.filtering(), Some(Pane::Branches), "the ref list");

        "v1".chars().for_each(|c| panel.type_char(c));
        assert_eq!(panel.branches.query(), "v1");
        assert_eq!(
            panel.branches.rows(),
            [Row::Title("Tags"), Row::Tag(0)],
            "the other groups go while typing"
        );
        assert_eq!(panel.shown().count(), 2, "the log is not filtered");
        assert_eq!(panel.filter(), "", "the log's own filter stays empty");
        "z".chars().for_each(|c| panel.type_char(c));
        assert!(panel.branches.rows().is_empty(), "no ref matches v1z");

        panel.stop_filter(true);
        assert_eq!(panel.filtering(), None);
        assert_eq!(panel.branches.query(), "v1z", "<CR> keeps the filter");
        // reading the lists again (a commit, a fetch) keeps it
        panel.reload().unwrap();
        assert_eq!(panel.branches.query(), "v1z");
        // <Esc> clears it
        panel.start_filter();
        panel.backspace();
        assert_eq!(panel.branches.query(), "v1");
        panel.stop_filter(false);
        assert_eq!((panel.filtering(), panel.branches.query()), (None, ""));
        assert!(
            panel.branches.rows().contains(&Row::AddRemote),
            "the whole list is back"
        );
    }

    #[test]
    fn enter_on_a_tag_limits_the_log_to_the_commits_it_marks() {
        let dir = git_repository("tag-filter", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "change a");
        tag::create(&dir, "v1", "HEAD").unwrap();
        std::fs::write(dir.join("a.txt"), "3\n").unwrap();
        commit_all(&dir, "later");

        let mut panel = GitPanel::open(&dir, None).unwrap();
        assert_eq!(panel.shown().count(), 3);
        let at = panel
            .branches
            .rows()
            .iter()
            .position(|row| matches!(row, Row::Tag(_)))
            .expect("the tag is listed");
        panel.branches.select(at);
        panel.toggle_branch_filter().unwrap();
        assert_eq!(panel.branch(), Some("v1"));
        assert_eq!(panel.shown().count(), 2, "up to the tag");

        panel.toggle_branch_filter().unwrap();
        assert_eq!(panel.branch(), None);
        assert_eq!(panel.shown().count(), 3, "every branch again");
    }
}
