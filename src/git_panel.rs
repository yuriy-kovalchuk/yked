//! The Git tool window (its Log tab): branches on the left, the log with its
//! branch graph in the middle, the selected commit's changed files and message on the right.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use ratatui::layout::Rect;

use crate::branches::{Branches, Row};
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
}

/// Which side of the Log a drag moves its divider to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    /// Between the Branches pane and the Log.
    Left,
    /// Between the Log and the commit's files.
    Right,
}

/// The panes' widths as the panel opens; the Log takes the rest, and a drag changes them.
const BRANCHES_WIDTH: u16 = 30;
const DETAILS_WIDTH: u16 = 44;
/// The least a dragged pane may be narrowed to, and what the Log keeps in between.
const MIN_PANE_WIDTH: u16 = 10;
const MIN_LOG_WIDTH: u16 = 20;
/// Where the panes are until the panel is first drawn: a usual terminal's, less the border,
/// the pane headers and the hint line.
const FIRST_PANES_AREA: Rect = Rect {
    x: 1,
    y: 1,
    width: 78,
    height: 19,
};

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
    /// Only this branch's commits, after `<Space>` on it in the Branches pane.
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
    /// Index into the details' files.
    file: usize,
    /// The first log row shown; drawing keeps the selection in view.
    pub top: Cell<usize>,
    /// The Branches and Files panes' widths; the Log takes the rest.
    widths: (u16, u16),
    /// Where the three panes were drawn, so a drag of a divider works in screen columns.
    pub panes_area: Cell<Rect>,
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
            top: Cell::new(0),
            widths: (BRANCHES_WIDTH, DETAILS_WIDTH),
            panes_area: Cell::new(FIRST_PANES_AREA),
            read_at: String::new(),
        };
        panel.reload()?;
        Ok(panel)
    }

    /// The Branches and Files panes' widths; the Log takes the rest.
    pub fn widths(&self) -> (u16, u16) {
        self.widths
    }

    /// A drag moves `divider` to the mouse column. Neither the dragged pane nor the Log may
    /// go under their minimum, so the drag stops at the limit.
    pub fn drag_divider(&mut self, divider: Divider, at: u16) {
        let area = self.panes_area.get();
        let (branches, details) = self.widths;
        // the other pane and the Log keep their columns
        let other = if divider == Divider::Left {
            details
        } else {
            branches
        };
        let widest = area.width.saturating_sub(2 + MIN_LOG_WIDTH + other);
        if widest < MIN_PANE_WIDTH {
            return;
        }
        let width = match divider {
            Divider::Left => at.saturating_sub(area.x),
            Divider::Right => (area.x + area.width).saturating_sub(at + 1),
        }
        .clamp(MIN_PANE_WIDTH, widest);
        self.widths = if divider == Divider::Left {
            (width, details)
        } else {
            (branches, width)
        };
    }

    /// Reads branches, tags, remotes and log again (after a commit, checkout, fetch ...);
    /// the same commit and the same line of the Branches pane stay selected.
    pub fn reload(&mut self) -> Result<(), String> {
        let list = branch::branches(&self.root).map_err(|error| error.to_string())?;
        let (selected_row, query) = (
            self.branches.selected_row(),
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

    /// The branch the log is limited to, if any.
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// `<Space>` in the Branches pane: the log shows only the selected branch or tag, or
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
        match self.pane {
            Pane::Branches => self.branches.move_by(rows),
            Pane::Log => {
                self.selected = moved_within(self.selected, rows, self.shown.len());
                self.read_more_near_the_end();
                self.load_details();
            }
            Pane::Files => {
                let count = self
                    .details
                    .as_ref()
                    .map_or(0, |details| details.files.len());
                self.file = moved_within(self.file, rows, count);
            }
        }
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
    /// the mouse is selected (a group title or a "keep typing" hint selects nothing).
    pub fn click(&mut self, pane: Pane, line: usize) {
        self.pane = pane;
        match pane {
            Pane::Branches => self.branches.select(line),
            Pane::Log => {
                self.selected = line.min(self.shown.len().saturating_sub(1));
                self.load_details();
            }
            Pane::Files => {
                let count = self
                    .details
                    .as_ref()
                    .map_or(0, |details| details.files.len());
                self.file = line.min(count.saturating_sub(1));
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
    fn dragging_a_divider_resizes_the_panes_and_leaves_the_log_room() {
        let dir = git_repository("panel-widths", &[("a.txt", "1\n")]);
        let mut panel = GitPanel::open(&dir, None).unwrap();
        panel.panes_area.set(Rect::new(1, 1, 100, 20));
        assert_eq!(panel.widths(), (30, 44), "as they start");

        // the dragged pane ends at the mouse column
        panel.drag_divider(Divider::Left, 33);
        assert_eq!(panel.widths(), (32, 44));
        // ... but not past what leaves the Log its minimum
        panel.drag_divider(Divider::Left, 99);
        assert_eq!(panel.widths(), (34, 44));
        // ... nor narrower than the pane can be read in
        panel.drag_divider(Divider::Left, 0);
        assert_eq!(panel.widths(), (10, 44));

        // the right divider: the Details pane starts after it
        panel.drag_divider(Divider::Right, 1);
        assert_eq!(panel.widths(), (10, 68), "the Log keeps 20 columns");
        panel.drag_divider(Divider::Left, 40);
        assert_eq!(panel.widths(), (10, 68), "no room left to take");

        // too narrow for both minimums: the panes stay as they are
        panel.panes_area.set(Rect::new(0, 0, 30, 20));
        panel.drag_divider(Divider::Right, 29);
        assert_eq!(panel.widths(), (10, 68));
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

        // <Space> on a branch: only its commits; again: every branch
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
        assert_eq!(history.title(), "History: b.txt");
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
            "the top rows and the other groups go while typing"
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
            panel.branches.rows().contains(&Row::NewBranch),
            "the popup's top rows are back"
        );
    }

    #[test]
    fn space_on_a_tag_limits_the_log_to_the_commits_it_marks() {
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
