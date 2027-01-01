//! The Commit window: the message, the changed files and the selected one's diff, a pane each
//! (`<Tab>`). `<Space>` ticks what goes into the commit: a file, or in the diff a change or a
//! single line. It follows the git status; what is ticked stays ticked as status changes.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::change_tree::{self, DisplayRow};
use crate::diff_pane::{DiffPane, Preview, texts_id};
use crate::git::merge::{Operation, operation};
use crate::git::{self, Change, CommitFile, DiffLine, FileStatus, LineId, Status};
use crate::message_box::MessageBox;
use crate::text::counted;
use crate::text::moved_within;

/// The parts of the window keys go to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Files,
    Diff,
    Message,
}

/// The lines added and removed, by file.
type Counts = HashMap<PathBuf, (usize, usize)>;

#[derive(Debug, Default)]
pub struct CommitPanel {
    /// Tracked changes first, then new files.
    rows: Vec<Change>,
    /// The rows as shown: each group's folders, and the files under them.
    display: Vec<DisplayRow>,
    /// The display rows before the New files group's.
    tracked_display: usize,
    /// The repository's top folder, to group files under theirs (set by `update`).
    root: PathBuf,
    /// Closed folders, per group (the same folder can stand in both).
    collapsed: HashSet<(bool, PathBuf)>,
    checked: HashSet<PathBuf>,
    /// What is left out of each partly ticked file.
    excluded: HashMap<PathBuf, LeftOut>,
    /// `<Space>` in the diff ticks a whole change, or a single line after `v`.
    is_by_line: bool,
    /// Every path seen so far, so only new ones get the default tick.
    known: HashSet<PathBuf>,
    /// The selected display row.
    selected: usize,
    /// The first row shown; drawing keeps the selection in view.
    pub scroll: Cell<usize>,
    message: MessageBox,
    pane: Pane,
    is_amend: bool,
    /// The last commit's message, as Amend filled it in.
    amended: Option<String>,
    counts: Counts,
    counting: Option<Receiver<Counts>>,
    /// The selected file's diff, shown beside the list.
    pub diff: DiffPane,
}

impl DisplayRow {
    /// Whether this is the row `key` points at (`tracked`: whether the row is in the Changes
    /// group), to keep the selection across a rebuild.
    fn is(&self, rows: &[Change], key: &Selection, tracked: bool) -> bool {
        match (key, self) {
            (Selection::Folder { tracked: at, path }, DisplayRow::Folder { path: here, .. }) => {
                tracked == *at && path == here
            }
            (Selection::File(path), DisplayRow::File { index, .. }) => {
                rows.get(*index).is_some_and(|change| &change.path == path)
            }
            _ => false,
        }
    }
}

/// What the selection points at, to keep it on the same file or folder title across a
/// rebuild of the display rows. A folder title knows its group: the same folder can stand
/// in both.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selection {
    File(PathBuf),
    Folder { tracked: bool, path: PathBuf },
}

/// How much of a file or folder goes into the commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    All,
    Some,
    None,
}

/// The changed lines left out of the commit, and the diff they are lines of.
#[derive(Debug)]
struct LeftOut {
    lines: HashSet<LineId>,
    /// The [`Preview::id`] of that diff.
    of: u64,
}

impl CommitPanel {
    /// Takes the files of a new status, keeping ticks and the selection (a file or a folder
    /// title; the first file at first). Changes are ticked at first, new files are not.
    pub fn update(&mut self, root: &Path, status: &Status) {
        let selected = self.selection();
        let (untracked, tracked): (Vec<&Change>, Vec<&Change>) = status
            .changes()
            .iter()
            .partition(|change| change.status == FileStatus::Untracked);
        self.rows = tracked.into_iter().chain(untracked).cloned().collect();
        for change in &self.rows {
            if self.known.insert(change.path.clone()) && change.status != FileStatus::Untracked {
                self.checked.insert(change.path.clone());
            }
        }
        let paths: HashSet<&PathBuf> = self.rows.iter().map(|change| &change.path).collect();
        self.checked.retain(|path| paths.contains(path));
        self.excluded.retain(|path, _| paths.contains(path));
        self.root = root.to_path_buf();
        self.rebuild_display();
        if selected.is_some() {
            self.restore_selection(selected);
        } else {
            let is_file = |row: &DisplayRow| matches!(row, DisplayRow::File { .. });
            self.selected = self.display.iter().position(is_file).unwrap_or(0);
        }
        if self.rows.is_empty() && self.pane == Pane::Diff {
            self.pane = Pane::Files;
        }
    }

    /// Keeps the selection on the row `key` points at, after `display` was rebuilt.
    fn restore_selection(&mut self, key: Option<Selection>) {
        let last = self.display.len().saturating_sub(1);
        self.selected = key
            .and_then(|key| {
                self.display
                    .iter()
                    .enumerate()
                    .position(|(index, row)| row.is(&self.rows, &key, index < self.tracked_display))
            })
            .unwrap_or(self.selected)
            .min(last);
    }

    pub fn rows(&self) -> &[Change] {
        &self.rows
    }

    /// The rows as shown: each group's folders and the files under them.
    pub fn display(&self) -> &[DisplayRow] {
        &self.display
    }

    /// The display rows before the New files group's.
    pub fn tracked_display(&self) -> usize {
        self.tracked_display
    }

    /// What the selection points at, to keep it across a rebuild of the display rows.
    fn selection(&self) -> Option<Selection> {
        let tracked = self.selected < self.tracked_display;
        match self.display.get(self.selected)? {
            DisplayRow::Folder { path, .. } => Some(Selection::Folder {
                tracked,
                path: path.clone(),
            }),
            DisplayRow::File { index, .. } => self
                .rows
                .get(*index)
                .map(|change| Selection::File(change.path.clone())),
        }
    }

    /// Builds `display`: each group's files under their folders, closed folders' contents
    /// left out.
    fn rebuild_display(&mut self) {
        self.display.clear();
        self.tracked_display = 0;
        let tracked = self.tracked_count();
        for (is_tracked, range) in [(true, 0..tracked), (false, tracked..self.rows.len())] {
            let is_closed = |folder: &Path| {
                let key = (is_tracked, folder.to_path_buf());
                self.collapsed.contains(&key)
            };
            let rows = change_tree::rows(&self.root, &self.rows, range, &is_closed);
            self.display.extend(rows);
            if is_tracked {
                self.tracked_display = self.display.len();
            }
        }
    }

    /// Counts each file's added and removed lines on another thread; `poll` takes them in.
    pub fn count_in_background(&mut self) {
        let (sender, answer) = mpsc::channel();
        let (root, rows) = (self.root.clone(), self.rows.clone());
        // nobody listens to an older count once a newer one was asked for
        std::thread::spawn(move || drop(sender.send(git::line_counts(&root, &rows))));
        self.counting = Some(answer);
    }

    pub fn is_counting(&self) -> bool {
        self.counting.is_some()
    }

    /// Takes in the line counts; true when there is something new to draw.
    pub fn poll(&mut self) -> bool {
        let Some(answer) = &self.counting else {
            return false;
        };
        match answer.try_recv() {
            Ok(counts) => self.counts = counts,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {}
        }
        self.counting = None;
        true
    }

    /// The lines a file adds and removes, once they are counted.
    pub fn counts_of(&self, path: &Path) -> Option<(usize, usize)> {
        self.counts.get(path).copied()
    }

    /// The lines the files under the folder title at display row `index` add and remove.
    pub fn folder_counts(&self, index: usize) -> (usize, usize) {
        let Some(DisplayRow::Folder { path, .. }) = self.display.get(index) else {
            return (0, 0);
        };
        let files = self.group(index < self.tracked_display).iter();
        files
            .filter(|change| change.path.starts_with(path))
            .filter_map(|change| self.counts_of(&change.path))
            .fold((0, 0), |sum, (added, removed)| {
                (sum.0 + added, sum.1 + removed)
            })
    }

    /// How many files are ticked, and the lines they add and remove without what is left out.
    pub fn ticked(&self) -> (usize, usize, usize) {
        let mut total = (0, 0, 0);
        for change in self.rows.iter().filter(|it| self.is_checked(&it.path)) {
            let (added, removed) = self.counts_of(&change.path).unwrap_or_default();
            let left = self.excluded.get(&change.path).map(|left| &left.lines);
            let left_new = left.map_or(0, |left| {
                left.iter()
                    .filter(|id| matches!(id, LineId::New(_)))
                    .count()
            });
            let left_old = left.map_or(0, |left| left.len() - left_new);
            total.0 += 1;
            total.1 += added.saturating_sub(left_new);
            total.2 += removed.saturating_sub(left_old);
        }
        total
    }

    /// How many rows are tracked changes; the new files follow them.
    pub fn tracked_count(&self) -> usize {
        self.rows
            .iter()
            .take_while(|change| change.status != FileStatus::Untracked)
            .count()
    }

    pub fn is_checked(&self, path: &Path) -> bool {
        self.checked.contains(path)
    }

    /// Ticked, but with some of its changes left out.
    pub fn is_partial(&self, path: &Path) -> bool {
        self.is_checked(path)
            && self
                .excluded
                .get(path)
                .is_some_and(|left| !left.lines.is_empty())
    }

    /// How much of the file goes into the commit: all its changes, some, or none.
    pub fn file_tick(&self, path: &Path) -> Tick {
        if self.is_partial(path) {
            Tick::Some
        } else if self.is_checked(path) {
            Tick::All
        } else {
            Tick::None
        }
    }

    /// The Changes group's files (`tracked`), or the new files'.
    fn group(&self, tracked: bool) -> &[Change] {
        let (changes, unversioned) = self.rows.split_at(self.tracked_count());
        if tracked { changes } else { unversioned }
    }

    /// How much of a folder title's files (in its group) goes into the commit: some
    /// when only some are ticked or any is partly ticked.
    pub fn folder_tick(&self, index: usize) -> Tick {
        let Some(DisplayRow::Folder { path, .. }) = self.display.get(index) else {
            return Tick::None;
        };
        let mut any = false;
        let mut all = true;
        for change in self.group(index < self.tracked_display) {
            if !change.path.starts_with(path) {
                continue;
            }
            match self.file_tick(&change.path) {
                Tick::Some => return Tick::Some,
                Tick::All => any = true,
                Tick::None => all = false,
            }
        }
        match (all, any) {
            (true, _) => Tick::All,
            (false, true) => Tick::Some,
            (false, false) => Tick::None,
        }
    }

    /// Whether `line` of the diff of the file at `path` goes into the commit (context does).
    pub fn is_line_taken(&self, path: &Path, line: &DiffLine) -> bool {
        let is_left_out = line.id().is_some_and(|id| {
            self.excluded
                .get(path)
                .is_some_and(|left| left.lines.contains(&id))
        });
        self.is_checked(path) && !is_left_out
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The selected file, or None on a folder title.
    pub fn selected_change(&self) -> Option<&Change> {
        match self.display.get(self.selected)? {
            DisplayRow::File { index, .. } => self.rows.get(*index),
            DisplayRow::Folder { .. } => None,
        }
    }

    /// Whether a folder title is selected (`l` / `<CR>` open or close it).
    pub fn is_folder_selected(&self) -> bool {
        matches!(
            self.display.get(self.selected),
            Some(DisplayRow::Folder { .. })
        )
    }

    /// The message box, where keys go while the message is edited.
    pub fn message_box(&self) -> &MessageBox {
        &self.message
    }

    pub fn message_box_mut(&mut self) -> &mut MessageBox {
        &mut self.message
    }

    pub fn pane(&self) -> Pane {
        self.pane
    }

    pub fn is_editing_message(&self) -> bool {
        self.pane == Pane::Message
    }

    /// Whether `<Space>` in the diff ticks single lines (`v`).
    pub fn is_by_line(&self) -> bool {
        self.is_by_line
    }

    /// Keys go to `pane` now: typing after the message's last char, or at the diff's first
    /// change. A diff with none is passed over.
    pub fn focus(&mut self, pane: Pane) {
        if pane == Pane::Diff && !self.diff.has_changes() {
            return;
        }
        self.pane = pane;
        self.is_by_line = false;
        match pane {
            Pane::Message => self.message.start_typing(),
            Pane::Diff if self.diff.current_line().is_none() => self.diff.move_chunk(true),
            Pane::Diff | Pane::Files => {}
        }
    }

    /// `<Tab>`: the files, the diff, the message, and round again.
    pub fn next_pane(&mut self) {
        self.focus(match self.pane {
            Pane::Files if self.diff.has_changes() => Pane::Diff,
            Pane::Files | Pane::Diff => Pane::Message,
            Pane::Message => Pane::Files,
        });
    }

    /// `<Esc>` in the diff: whole changes again after `v`, else back to the files.
    pub fn back(&mut self) {
        if !std::mem::take(&mut self.is_by_line) {
            self.focus(Pane::Files);
        }
    }

    /// `v` in the diff: line by line, or whole changes again.
    pub fn toggle_by_line(&mut self) {
        self.is_by_line = !self.is_by_line;
    }

    pub fn is_amend(&self) -> bool {
        self.is_amend
    }

    pub fn preview(&self) -> Option<&Preview> {
        self.diff.preview()
    }

    /// Works out the selected file's diff when the selection moved, or always when `force`
    /// is set (the file changed); a new file starts at the top.
    pub fn refresh_preview(&mut self, root: &Path, force: bool) {
        let Some(change) = self.selected_change().cloned() else {
            self.diff.clear();
            return;
        };
        let is_same_file = self.preview().is_some_and(|it| it.path == change.path);
        if is_same_file && !force {
            return;
        }
        let texts = git::change_texts(root, &change);
        let path = change.path;
        let preview = Preview::new(&path, texts);
        if self
            .excluded
            .get(&path)
            .is_some_and(|left| left.of != preview.id)
        {
            // its lines are others now: what goes in is picked again, rather than all of it
            self.excluded.remove(&path);
            self.checked.remove(&path);
        }
        self.diff.show(preview);
    }

    pub fn scroll_preview(&mut self, lines: isize) {
        self.diff.scroll(lines);
    }

    /// A message to start from (a merge's), unless one is being written already.
    pub fn suggest_message(&mut self, message: String) {
        if self.message.text().trim().is_empty() {
            self.message.set_text(&message);
        }
    }

    /// `j` / `k`: through the files, or the diff's changes (its lines after `v`).
    pub fn move_in_pane(&mut self, forward: bool) {
        match self.pane {
            Pane::Diff if self.is_by_line => self.diff.move_line(forward),
            Pane::Diff => self.diff.move_chunk(forward),
            Pane::Files | Pane::Message => self.move_by(if forward { 1 } else { -1 }),
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.display.len());
    }

    /// A click on the display row `row` (a file or a folder title).
    pub fn select(&mut self, row: usize) {
        self.selected = row.min(self.display.len().saturating_sub(1));
    }

    /// `<Space>`: the file, folder, change or line the focused pane is at, in or out of the commit.
    pub fn toggle(&mut self) {
        match self.pane {
            Pane::Diff if self.is_by_line => self.toggle_line(),
            Pane::Diff => self.toggle_chunk(),
            Pane::Files | Pane::Message => self.toggle_selected(),
        }
    }

    /// Ticks or unticks the selection: the selected file's changes, or on a folder title
    /// every file under it.
    pub fn toggle_selected(&mut self) {
        let Some(key) = self.selection() else {
            return;
        };
        match key {
            Selection::File(path) => {
                self.excluded.remove(&path);
                if !self.checked.remove(&path) {
                    self.checked.insert(path);
                }
            }
            Selection::Folder { tracked, path } => {
                self.toggle_folder_files(&path, tracked);
            }
        }
    }

    /// `<Space>` on a folder title: every file under it in that group in or out of the commit.
    fn toggle_folder_files(&mut self, folder: &Path, tracked: bool) {
        let files: Vec<PathBuf> = self
            .group(tracked)
            .iter()
            .map(|change| &change.path)
            .filter(|path| path.starts_with(folder))
            .cloned()
            .collect();
        let all_in = !files.is_empty() && files.iter().all(|path| self.checked.contains(path));
        for path in files {
            self.excluded.remove(&path);
            if all_in {
                self.checked.remove(&path);
            } else {
                self.checked.insert(path);
            }
        }
    }

    /// `l` / `<CR>` on a folder title: its files shown or hidden; the closing stays across
    /// status updates.
    pub fn toggle_folder(&mut self) {
        let Some(DisplayRow::Folder { path, .. }) = self.display.get(self.selected) else {
            return;
        };
        let key = self.selection();
        let collapsed = (self.selected < self.tracked_display, path.clone());
        if !self.collapsed.remove(&collapsed) {
            self.collapsed.insert(collapsed);
        }
        self.rebuild_display();
        self.restore_selection(key);
    }

    /// `h`: on an open folder title, closes it; on a file or a closed title, selects the
    /// folder title above it (nothing at the top level), as the Project tree's `h` does.
    pub fn close_or_up(&mut self) {
        let Some(row) = self.display.get(self.selected) else {
            return;
        };
        if let DisplayRow::Folder { is_open: true, .. } = row {
            self.toggle_folder();
            return;
        }
        if let Some(parent) = change_tree::parent(&self.display, self.selected) {
            self.selected = parent;
        }
    }

    /// `a`: every file of the selected one's group (changes, or new files) in, or out when
    /// they all are in whole.
    pub fn toggle_group(&mut self) {
        let group = self.group(self.selected < self.tracked_display);
        let paths: Vec<PathBuf> = group.iter().map(|change| change.path.clone()).collect();
        let are_in = paths.iter().all(|path| self.file_tick(path) == Tick::All);
        for path in paths {
            self.excluded.remove(&path);
            if are_in {
                self.checked.remove(&path);
            } else {
                self.checked.insert(path);
            }
        }
    }

    /// A click on the tick of line `index` of the previewed diff: just that line, in or out.
    pub fn toggle_line_at(&mut self, index: usize) {
        if self.diff.select_line(index) {
            self.toggle_line();
        }
    }

    /// The current block in or out of the commit.
    fn toggle_chunk(&mut self) {
        let Some(chunk) = self.diff.current_chunk() else {
            return;
        };
        self.toggle_lines(|line| line.block == Some(chunk));
    }

    /// Just the current line in or out of the commit.
    fn toggle_line(&mut self) {
        let Some(cursor) = self.diff.current_line() else {
            return;
        };
        let mut index = 0;
        self.toggle_lines(|_| {
            index += 1;
            index - 1 == cursor
        });
    }

    /// The previewed file's changed lines that `picks`, in or out of the commit: in, unless
    /// all of them are in already. Ticking some in an unticked file ticks the file with only
    /// those; leaving every change out unticks the file.
    fn toggle_lines(&mut self, mut picks: impl FnMut(&DiffLine) -> bool) {
        let Some(preview) = self.diff.preview() else {
            return;
        };
        let lines = preview.lines.as_deref().unwrap_or_default();
        let picked: Vec<LineId> = lines
            .iter()
            .filter(|line| picks(line))
            .filter_map(DiffLine::id)
            .collect();
        let all: HashSet<LineId> = lines.iter().filter_map(DiffLine::id).collect();
        if picked.is_empty() {
            return;
        }
        let path = preview.path.clone();
        if !self.checked.contains(&path) {
            self.checked.insert(path.clone());
            let others = all.iter().filter(|id| !picked.contains(id));
            let left = LeftOut {
                lines: others.copied().collect(),
                of: preview.id,
            };
            self.excluded.insert(path, left);
            return;
        }
        let left = self.excluded.entry(path.clone()).or_insert(LeftOut {
            lines: HashSet::new(),
            of: preview.id,
        });
        let left = &mut left.lines;
        if picked.iter().all(|id| !left.contains(id)) {
            left.extend(&picked);
        } else {
            picked.iter().for_each(|id| {
                left.remove(id);
            });
        }
        if all.iter().all(|id| left.contains(id)) {
            self.excluded.remove(&path);
            self.checked.remove(&path);
        } else if left.is_empty() {
            self.excluded.remove(&path);
        }
    }

    /// Amend on or off. Turned on with no message yet, it starts from the last commit's; that
    /// one goes again when Amend is turned off with nothing changed in it.
    pub fn toggle_amend(&mut self, last_message: impl FnOnce() -> Option<String>) {
        self.is_amend = !self.is_amend;
        if !self.is_amend {
            if self.amended.take().as_ref() == Some(&self.message.text()) {
                self.message.set_text("");
            }
        } else if self.has_no_message() {
            self.message.set_text(&last_message().unwrap_or_default());
            self.amended = Some(self.message.text());
        }
    }

    pub fn has_no_message(&self) -> bool {
        self.message.text().trim().is_empty()
    }

    /// What committing now would do: the message, the ticked files and, for partly ticked
    /// ones, the text to record; or why there is nothing to commit. git runs later, in
    /// [`Request::run`], off the screen's thread (hooks can be slow).
    pub fn prepare(&self, root: &Path) -> Result<Request, String> {
        let message = self.message.text();
        let subject = message.lines().next().unwrap_or("").trim().to_string();
        if subject.is_empty() {
            return Err("Commit: the message is empty".to_string());
        }
        let mut files = Vec::new();
        for change in self
            .rows
            .iter()
            .filter(|change| self.is_checked(&change.path))
        {
            if change.status == FileStatus::Conflict && git::merge::has_markers(&change.path) {
                let name = change.path.strip_prefix(root).unwrap_or(&change.path);
                return Err(format!(
                    "Commit: {} still has conflict markers; resolve its conflicts first",
                    name.display()
                ));
            }
            files.push((change.clone(), self.partial_text(root, change)?));
        }
        let is_merge = operation(root) == Operation::Merge;
        if is_merge {
            self.takes_all_of_a_merge(root)?;
        }
        // a merge that ends as yours was has nothing to tick, but is still to be committed
        let has_changes = self.tracked_count() > 0;
        if files.is_empty() && !self.is_amend && (has_changes || !is_merge) {
            return Err("Commit: no files are ticked".to_string());
        }
        Ok(Request {
            root: root.to_path_buf(),
            message,
            subject,
            files,
            is_amend: self.is_amend,
        })
    }

    /// After `request` was committed: the message is cleared (unless it was changed since),
    /// Amend turned off and the partial ticks forgotten.
    pub fn committed(&mut self, request: &Request) {
        if self.message.text() == request.message {
            self.message.set_text("");
            self.pane = Pane::Files;
        }
        self.is_amend = false;
        self.amended = None;
        self.excluded.clear();
        self.diff.leave();
    }
}

/// A commit ready to be made, apart from the dialog so it can run on another thread.
#[derive(Debug)]
pub struct Request {
    root: PathBuf,
    message: String,
    subject: String,
    /// The ticked files, each with the text to record for a partial commit.
    files: Vec<(Change, Option<String>)>,
    is_amend: bool,
}

impl Request {
    /// Commits; a summary for the message line, or what went wrong (a hook's complaint).
    pub fn run(&self) -> Result<String, String> {
        let files: Vec<CommitFile> = self
            .files
            .iter()
            .map(|(change, partial)| CommitFile {
                change,
                partial: partial.clone(),
            })
            .collect();
        git::commit(&self.root, &self.message, &files, self.is_amend)
            .map_err(|error| format!("Commit failed: {error}"))?;
        let what = if self.is_amend {
            "Amended"
        } else {
            "Committed"
        };
        Ok(format!(
            "{what} {}: {}",
            counted(files.len(), "file"),
            self.subject
        ))
    }
}

impl CommitPanel {
    /// A merge is committed with all it brought, which git has staged: an error when one of those
    /// files is not ticked, as it would go in all the same.
    fn takes_all_of_a_merge(&self, root: &Path) -> Result<(), String> {
        let staged = git::staged_files(root);
        let left_out = staged.iter().find(|path| {
            let is_listed = self.rows.iter().any(|change| change.path == **path);
            is_listed && !self.is_checked(path)
        });
        match left_out {
            Some(path) => Err(format!(
                "Commit: {} is part of the merge, which goes in whole; tick it",
                path.strip_prefix(root).unwrap_or(path).display()
            )),
            None => Ok(()),
        }
    }

    /// For a partly ticked file, the text to commit: the last commit's with only the ticked
    /// lines changed.
    fn partial_text(&self, root: &Path, change: &Change) -> Result<Option<String>, String> {
        let Some(left) = self
            .excluded
            .get(&change.path)
            .filter(|_| self.is_partial(&change.path))
        else {
            return Ok(None);
        };
        let name = change.path.strip_prefix(root).unwrap_or(&change.path);
        if git::is_link_change(root, change) {
            return Err(format!(
                "Commit: {} is a link, and a link goes in whole; tick all of it",
                name.display()
            ));
        }
        let texts = git::change_texts(root, change);
        if texts_id(&texts) != left.of {
            return Err(format!(
                "Commit: {} changed since its lines were ticked; look at it again",
                name.display()
            ));
        }
        let (base, current) = texts?;
        Ok(Some(git::apply_lines(&base, &current, |id| {
            !left.lines.contains(&id)
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::git_repository;

    fn names(panel: &CommitPanel) -> Vec<(String, bool)> {
        panel
            .rows()
            .iter()
            .map(|change| {
                let name = change
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                (name, panel.is_checked(&change.path))
            })
            .collect()
    }

    #[test]
    fn changes_are_ticked_and_unversioned_files_come_last_unticked() {
        let dir = git_repository("panel", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("0-new.txt"), "n\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert_eq!(
            names(&panel),
            [
                ("b.txt".to_string(), true),
                ("0-new.txt".to_string(), false)
            ]
        );
        assert_eq!(panel.tracked_count(), 1);

        // a tick survives a new status, and so does the selection
        panel.move_by(1);
        panel.toggle_selected();
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert_eq!(
            names(&panel),
            [
                ("a.txt".to_string(), true),
                ("b.txt".to_string(), true),
                ("0-new.txt".to_string(), true)
            ]
        );
        assert_eq!(panel.selected(), 2);
    }

    fn panel_on(dir: &Path) -> CommitPanel {
        let mut panel = CommitPanel::default();
        panel.update(dir, &git::status(dir).unwrap());
        panel.refresh_preview(dir, true);
        panel
    }

    /// The display rows as text: a folder's title with its arrow and count, a file's name.
    fn shown(panel: &CommitPanel) -> Vec<String> {
        panel
            .display()
            .iter()
            .map(|row| match row {
                DisplayRow::Folder {
                    name,
                    depth,
                    is_open,
                    count,
                    ..
                } => format!(
                    "{}{} {}/ {}",
                    "  ".repeat(*depth),
                    if *is_open { "▾" } else { "▸" },
                    name,
                    counted(*count, "file")
                ),
                DisplayRow::File { index, depth } => format!(
                    "{}{}",
                    "  ".repeat(*depth),
                    panel.rows()[*index]
                        .path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                ),
            })
            .collect()
    }

    #[test]
    fn files_group_under_their_folders_and_a_folder_opens_and_closes() {
        let dir = git_repository(
            "group-tree",
            &[("docs/a.txt", "a\n"), ("docs/guides/b.txt", "b\n")],
        );
        std::fs::write(dir.join("docs/a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("docs/guides/b.txt"), "b2\n").unwrap();
        std::fs::write(dir.join("docs/guides/c.txt"), "c\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // tracked changes first, then the unversioned one; in a group, folders first, then
        // files, each by name; a folder counts its files and the ones below it; the
        // unversioned docs/guides chain merges into one title (its only content)
        assert_eq!(
            shown(&panel),
            [
                "▾ docs/ 2 files",
                "  ▾ guides/ 1 file",
                "    b.txt",
                "  a.txt",
                "▾ docs/guides/ 1 file",
                "  c.txt",
            ]
        );
        // the first file is selected at first; j and k move over the folder titles too
        assert_eq!(panel.selected(), 2);
        panel.select(0);
        panel.move_by(1);
        assert!(panel.is_folder_selected());
        // `l` on the guides/ title closes it; its file stays out
        panel.toggle_folder();
        assert_eq!(
            shown(&panel),
            [
                "▾ docs/ 2 files",
                "  ▸ guides/ 1 file",
                "  a.txt",
                "▾ docs/guides/ 1 file",
                "  c.txt",
            ]
        );
        assert!(
            panel.is_folder_selected(),
            "the selection stays on the title"
        );
        // the closing and the selection stay across a new status
        std::fs::write(dir.join("docs/a.txt"), "a3\n").unwrap();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert!(shown(&panel)[1].contains('▸'));
        assert!(panel.is_folder_selected());
        // `l` again opens it
        panel.toggle_folder();
        assert!(!shown(&panel)[1].contains('▸'));
        assert_eq!(shown(&panel)[2], "    b.txt");
    }

    #[test]
    fn space_on_a_folder_title_ticks_all_its_files_of_its_group() {
        let dir = git_repository(
            "folder-tick",
            &[("docs/a.txt", "a\n"), ("docs/b.txt", "b\n")],
        );
        std::fs::write(dir.join("docs/a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("docs/b.txt"), "b2\n").unwrap();
        std::fs::write(dir.join("docs/new.txt"), "n\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // the Changes group's docs/ title, then its two ticked files, then the unversioned
        // one under its own docs/ title
        assert_eq!(
            shown(&panel),
            [
                "▾ docs/ 2 files",
                "  a.txt",
                "  b.txt",
                "▾ docs/ 1 file",
                "  new.txt",
            ]
        );
        panel.select(0);
        panel.toggle_selected();
        assert!(!panel.is_checked(&dir.join("docs/a.txt")));
        assert!(!panel.is_checked(&dir.join("docs/b.txt")));
        assert!(
            !panel.is_checked(&dir.join("docs/new.txt")),
            "the unversioned file is outside this group's title"
        );
        // again: every file under the title is in
        panel.toggle_selected();
        assert!(panel.is_checked(&dir.join("docs/a.txt")));
        assert!(panel.is_checked(&dir.join("docs/b.txt")));
        // the Unversioned Files group's title takes just its own file
        panel.select(3);
        panel.toggle_selected();
        assert!(panel.is_checked(&dir.join("docs/new.txt")));
        panel.toggle_selected();
        assert!(!panel.is_checked(&dir.join("docs/new.txt")));
    }

    #[test]
    fn files_sort_ignoring_case_as_folders_do() {
        let dir = git_repository("case-sort", &[("Zed.txt", "z\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("Zed.txt"), "z2\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert_eq!(shown(&panel), ["b.txt", "Zed.txt"]);
    }

    #[test]
    fn h_closes_an_open_title_and_selects_the_folder_above() {
        // keep.txt keeps docs/ from merging with its only-subfolder guides/
        let dir = git_repository(
            "h-key",
            &[("docs/keep.txt", "k\n"), ("docs/guides/a.txt", "a\n")],
        );
        std::fs::write(dir.join("docs/keep.txt"), "k2\n").unwrap();
        std::fs::write(dir.join("docs/guides/a.txt"), "a2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // docs/, then guides/, then the file
        assert_eq!(
            shown(&panel),
            [
                "▾ docs/ 2 files",
                "  ▾ guides/ 1 file",
                "    a.txt",
                "  keep.txt",
            ]
        );
        // h on the open guides/ title closes it
        panel.select(1);
        panel.close_or_up();
        assert!(panel.is_folder_selected());
        assert!(shown(&panel)[1].contains('▸'));
        // h again selects the docs/ title above it
        panel.close_or_up();
        assert_eq!(panel.selected(), 0);
        assert!(shown(&panel)[0].contains('▾'), "docs/ is still open");
        // h on the open docs/ title closes it
        panel.close_or_up();
        assert_eq!(panel.selected(), 0);
        assert!(shown(&panel)[0].contains('▸'));
    }

    #[test]
    fn h_on_a_file_selects_its_folders_title_and_does_nothing_at_the_top_level() {
        let dir = git_repository("h-file", &[("docs/a.txt", "a\n"), ("root.txt", "r\n")]);
        std::fs::write(dir.join("docs/a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("root.txt"), "r2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // docs/, then its file, then the root-level one
        assert_eq!(shown(&panel), ["▾ docs/ 1 file", "  a.txt", "root.txt"]);
        // h on the file selects the docs/ title above it
        panel.select(1);
        panel.close_or_up();
        assert_eq!(panel.selected(), 0);
        // h on the top-level file does nothing
        panel.select(2);
        panel.close_or_up();
        assert_eq!(panel.selected(), 2);
    }

    #[test]
    fn a_folder_whose_only_content_is_one_subfolder_merges_with_it() {
        let dir = git_repository(
            "merged-chain",
            &[("src/main.rs", "m\n"), ("src/ui/deep/er/x.rs", "x\n")],
        );
        std::fs::write(dir.join("src/main.rs"), "m2\n").unwrap();
        std::fs::write(dir.join("src/ui/deep/er/x.rs"), "x2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // one title for the ui/deep/er chain, at its deepest folder
        assert_eq!(
            shown(&panel),
            [
                "▾ src/ 2 files",
                "  ▾ ui/deep/er/ 1 file",
                "    x.rs",
                "  main.rs",
            ]
        );
        // closing the merged title hides its file, and stays closed across a new status
        panel.select(1);
        panel.toggle_folder();
        assert_eq!(
            shown(&panel),
            ["▾ src/ 2 files", "  ▸ ui/deep/er/ 1 file", "  main.rs"]
        );
        std::fs::write(dir.join("src/main.rs"), "m3\n").unwrap();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert!(shown(&panel)[1].contains('▸'));
        // <Space> on the merged title takes its file out of the commit, and back in
        panel.toggle_folder();
        assert_eq!(panel.selected(), 1, "the selection stays on the title");
        panel.toggle_selected();
        assert!(!panel.is_checked(&dir.join("src/ui/deep/er/x.rs")));
        panel.toggle_selected();
        assert!(panel.is_checked(&dir.join("src/ui/deep/er/x.rs")));
    }

    #[test]
    fn a_folders_tick_shows_all_some_or_none_of_its_files() {
        let dir = git_repository(
            "folder-states",
            &[("docs/a.txt", "a\n"), ("docs/b.txt", "b\n")],
        );
        std::fs::write(dir.join("docs/a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("docs/b.txt"), "b2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        // the docs/ title: both files ticked with all their changes
        assert_eq!(panel.folder_tick(0), Tick::All);
        // one file out: some
        panel.select(1);
        panel.toggle_selected();
        assert_eq!(panel.folder_tick(0), Tick::Some);
        // both out: none
        panel.select(2);
        panel.toggle_selected();
        assert_eq!(panel.folder_tick(0), Tick::None);
    }

    #[test]
    fn a_partly_ticked_file_makes_its_folders_tick_some() {
        let dir = git_repository(
            "folder-partial",
            &[("docs/f.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n")],
        );
        std::fs::write(dir.join("docs/f.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        panel.select(1); // the file under the docs/ title
        panel.refresh_preview(&dir, false);
        assert_eq!(panel.folder_tick(0), Tick::All);
        // one of the file's two changes left out: some, although the file is ticked
        panel.diff.move_chunk(true);
        panel.toggle_chunk();
        assert!(panel.is_partial(&dir.join("docs/f.txt")));
        assert_eq!(panel.folder_tick(0), Tick::Some);
    }

    #[test]
    fn a_folder_sums_up_the_lines_of_its_files() {
        let dir = git_repository("folder-sum", &[("src/a.txt", "a\n"), ("src/b.txt", "b\n")]);
        for name in ["a.txt", "b.txt", "new.txt"] {
            std::fs::write(dir.join("src").join(name), "x\ny\n").unwrap();
        }
        let mut panel = panel_on(&dir);
        panel.count_in_background();
        while panel.is_counting() {
            panel.poll();
        }
        assert_eq!(
            panel.folder_counts(0),
            (4, 2),
            "the new file is not in this group"
        );
        assert_eq!(panel.folder_counts(3), (2, 0));
    }

    #[test]
    fn a_ticks_or_unticks_the_whole_group() {
        let dir = git_repository("group-tick", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        for name in ["a.txt", "b.txt", "new.txt"] {
            std::fs::write(dir.join(name), "changed\n").unwrap();
        }
        let mut panel = panel_on(&dir);
        let ticks = |panel: &CommitPanel| -> Vec<bool> {
            let rows = panel.rows().iter();
            rows.map(|change| panel.is_checked(&change.path)).collect()
        };
        panel.toggle_group();
        assert_eq!(ticks(&panel), [false, false, false]);
        panel.toggle_selected();
        panel.toggle_group();
        assert_eq!(ticks(&panel), [true, true, false], "one was out: all in");
        panel.select(2);
        panel.toggle_group();
        assert_eq!(ticks(&panel), [true, true, true], "the new files only");
    }

    #[test]
    fn tab_goes_round_the_panes_and_passes_over_a_diff_without_changes() {
        let dir = git_repository("panes", &[("a.txt", "a\n"), ("b", "b\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("b"), [0, 159, 146, 150]).unwrap();
        let mut panel = panel_on(&dir);
        assert_eq!(panel.pane(), Pane::Files);
        panel.next_pane();
        assert_eq!(panel.pane(), Pane::Diff);
        assert_eq!(panel.diff.current_chunk(), Some(0), "at its first change");
        panel.next_pane();
        assert_eq!(panel.pane(), Pane::Message);
        panel.next_pane();
        assert_eq!(panel.pane(), Pane::Files);
        // a binary file has no changes to go through
        panel.move_by(1);
        panel.refresh_preview(&dir, false);
        panel.next_pane();
        assert_eq!(panel.pane(), Pane::Message);
    }

    #[test]
    fn the_ticked_lines_are_counted_without_what_is_left_out() {
        let dir = git_repository("ticked-count", &[("f.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n")]);
        std::fs::write(dir.join("f.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\nTEN\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        let mut panel = panel_on(&dir);
        panel.count_in_background();
        while panel.is_counting() {
            panel.poll();
        }
        assert_eq!(panel.counts_of(&dir.join("f.txt")), Some((3, 2)));
        assert_eq!(panel.ticked(), (1, 3, 2));
        panel.focus(Pane::Diff);
        panel.toggle();
        assert_eq!(panel.ticked(), (1, 2, 1), "the first change is out");
    }

    #[test]
    fn a_change_taller_than_the_pane_is_scrolled_through_before_the_next() {
        let dir = git_repository("long-change", &[("f.txt", "end\nx\ny\nz\nq\nw\nlast\n")]);
        let added: String = (0..30).map(|n| format!("{n}\n")).collect();
        let text = format!("{added}end\nx\ny\nz\nq\nw\nLAST\n");
        std::fs::write(dir.join("f.txt"), text).unwrap();
        let mut panel = panel_on(&dir);
        panel.diff.height.set(20);
        panel.focus(Pane::Diff);
        panel.move_in_pane(true);
        assert_eq!(
            (panel.diff.current_chunk(), panel.diff.top.get()),
            (Some(0), 10)
        );
        panel.move_in_pane(true);
        assert_eq!(panel.diff.current_chunk(), Some(1), "read to its end");
        panel.move_in_pane(true);
        assert_eq!(panel.diff.current_chunk(), Some(1), "the last one stays");
        panel.move_in_pane(false);
        assert_eq!(panel.diff.current_chunk(), Some(0));
    }

    #[test]
    fn turning_amend_off_takes_the_last_message_away_unless_it_was_changed() {
        let mut panel = CommitPanel::default();
        let last = || Some("The last one".to_string());
        panel.toggle_amend(last);
        assert_eq!(panel.message_box().text(), "The last one");
        panel.toggle_amend(last);
        assert_eq!(panel.message_box().text(), "");
        panel.toggle_amend(last);
        panel.message_box_mut().set_text("The last one, better");
        panel.toggle_amend(last);
        assert_eq!(panel.message_box().text(), "The last one, better");
    }

    #[test]
    fn conflict_markers_are_not_committed() {
        let dir = git_repository("commit-markers", &[("a.txt", "a\n")]);
        let path = dir.join("a.txt");
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(&path, "theirs\n").unwrap();
        crate::testing::commit_all(&dir, "theirs");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(&path, "ours\n").unwrap();
        crate::testing::commit_all(&dir, "ours");
        assert!(git::branch::merge(&dir, "other").is_err());

        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert_eq!(names(&panel), [("a.txt".to_string(), true)]);
        panel.message_box_mut().set_text("Merge other");
        assert_eq!(
            panel.prepare(&dir).err().as_deref(),
            Some("Commit: a.txt still has conflict markers; resolve its conflicts first")
        );
        // resolved by hand in the editor: committing it says so to git
        std::fs::write(&path, "both\n").unwrap();
        panel.prepare(&dir).unwrap().run().unwrap();
        assert!(git::status(&dir).unwrap().changes().is_empty());
    }

    #[test]
    fn committing_needs_a_message_and_files_and_then_clears() {
        let dir = git_repository("panel-commit", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        let commit = |panel: &mut CommitPanel| {
            let request = panel.prepare(&dir)?;
            let summary = request.run()?;
            panel.committed(&request);
            Ok::<_, String>(summary)
        };
        assert_eq!(
            commit(&mut panel),
            Err("Commit: the message is empty".to_string())
        );
        panel.message_box_mut().set_text("Fix a");
        panel.toggle_selected();
        assert_eq!(
            commit(&mut panel),
            Err("Commit: no files are ticked".to_string())
        );
        panel.toggle_selected();
        assert_eq!(
            commit(&mut panel),
            Ok("Committed 1 file: Fix a".to_string())
        );
        assert_eq!(panel.message_box().text(), "");
        assert_eq!(git::status(&dir).unwrap().changes(), []);

        // amend starts from the last message
        panel.toggle_amend(|| git::last_message(&dir));
        assert_eq!(panel.message_box().text(), "Fix a");
    }

    #[test]
    fn the_preview_colours_each_side_with_its_own_text() {
        let dir = git_repository("preview-colours", &[("a.rs", "/* x\ny */\n")]);
        std::fs::write(dir.join("a.rs"), "// x\ny\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        panel.refresh_preview(&dir, false);
        let preview = panel.preview().unwrap();
        let lines = preview.lines.as_ref().unwrap();
        let names = |index: usize| -> Vec<&str> {
            preview.highlights[index]
                .iter()
                .map(|(_, name)| name.as_str())
                .collect()
        };
        // the removed `y */` closes the old block comment; the added `y` is plain code
        let removed_y = lines.iter().position(|line| line.text == "y */").unwrap();
        let added_y = lines.iter().position(|line| line.text == "y").unwrap();
        assert_eq!(names(removed_y), ["comment"]);
        assert!(!names(added_y).contains(&"comment"));
    }

    #[test]
    fn changes_are_ticked_one_by_one() {
        let dir = git_repository("chunks", &[("f.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n")]);
        std::fs::write(dir.join("f.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n").unwrap();
        let path = dir.join("f.txt");
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        panel.refresh_preview(&dir, false);
        assert_eq!(panel.preview().unwrap().block_count, 2);

        // whether 1 and ONE, then 9 and NINE, go into the commit
        let ticks = |panel: &CommitPanel| -> Vec<bool> {
            let lines = panel.preview().unwrap().lines.as_ref().unwrap();
            let changed = lines.iter().filter(|line| line.id().is_some());
            changed
                .map(|line| panel.is_line_taken(&path, line))
                .collect()
        };
        panel.focus(Pane::Diff);
        assert_eq!(panel.diff.current_chunk(), Some(0));
        panel.toggle();
        assert_eq!(panel.file_tick(&path), Tick::Some);
        assert_eq!(ticks(&panel), [false, false, true, true]);
        // leaving out every change unticks the file
        panel.move_in_pane(true);
        panel.toggle();
        assert_eq!(panel.file_tick(&path), Tick::None);
        // ticking one change of an unticked file ticks only that one
        panel.toggle();
        assert_eq!(ticks(&panel), [false, false, true, true]);
        // line by line: j goes on to the added NINE, <Space> leaves just it out
        panel.toggle_by_line();
        panel.move_in_pane(true);
        assert_eq!(
            panel.diff.current_chunk(),
            Some(1),
            "still the second change"
        );
        panel.toggle();
        assert_eq!(ticks(&panel), [false, false, true, false]);
        // back to the files, where <Space> takes the whole file again
        panel.back();
        assert_eq!(panel.pane(), Pane::Diff, "first out of line by line");
        panel.back();
        panel.toggle();
        panel.toggle();
        assert_eq!(panel.file_tick(&path), Tick::All);
    }

    #[test]
    fn the_preview_follows_the_selection_and_changes_on_disk() {
        let dir = git_repository("preview", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        let shown = |panel: &CommitPanel| {
            let preview = panel.preview().unwrap();
            let last = preview.lines.as_ref().unwrap().last().unwrap().text.clone();
            (
                preview
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                last,
            )
        };
        panel.refresh_preview(&dir, false);
        assert_eq!(shown(&panel), ("a.txt".to_string(), "a2".to_string()));
        panel.scroll_preview(5);
        panel.move_by(1);
        panel.refresh_preview(&dir, false);
        assert_eq!(shown(&panel), ("b.txt".to_string(), "b2".to_string()));
        assert_eq!(panel.diff.top.get(), 0, "a new file starts at the top");

        std::fs::write(dir.join("b.txt"), "b3\n").unwrap();
        panel.refresh_preview(&dir, false);
        assert_eq!(shown(&panel).1, "b2", "same file: kept until forced");
        panel.refresh_preview(&dir, true);
        assert_eq!(shown(&panel).1, "b3");
    }

    #[test]
    fn a_partly_ticked_file_that_changed_is_not_committed_unseen() {
        let base = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let dir = git_repository("partial-stale", &[("a.txt", base), ("b.txt", "b\n")]);
        let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
        std::fs::write(&a, base.replace('1', "one").replace('9', "private")).unwrap();
        std::fs::write(&b, "b2\n").unwrap();
        let status = || git::status(&dir).unwrap();
        for look_again in [false, true] {
            let mut panel = CommitPanel::default();
            panel.update(&dir, &status());
            panel.refresh_preview(&dir, true);
            panel.focus(Pane::Diff);
            panel.move_in_pane(true);
            panel.move_in_pane(true);
            panel.toggle();
            assert_eq!(panel.file_tick(&a), Tick::Some);
            panel.message.set_text("m");
            assert!(panel.prepare(&dir).is_ok());
            // another file is looked at while another program adds a line above
            panel.focus(Pane::Files);
            panel.move_in_pane(true);
            panel.refresh_preview(&dir, false);
            let text = std::fs::read_to_string(&a).unwrap();
            std::fs::write(&a, format!("new\n{text}")).unwrap();
            panel.update(&dir, &status());
            if look_again {
                panel.move_in_pane(false);
                panel.refresh_preview(&dir, false);
                assert_eq!(panel.file_tick(&a), Tick::None, "to be ticked again");
            } else {
                assert!(panel.prepare(&dir).unwrap_err().contains("a.txt changed"));
            }
            std::fs::write(&a, text).unwrap();
        }
    }

    #[test]
    fn a_link_is_not_committed_by_line() {
        // a link that points elsewhere now, and one that became a file
        for becomes_file in [false, true] {
            let dir = git_repository("partial-link", &[("a.txt", "a\n")]);
            let link = dir.join("link");
            std::os::unix::fs::symlink("a.txt", &link).unwrap();
            git::run(&dir, &["add", "."]).unwrap();
            crate::testing::commit_all(&dir, "a link");
            std::fs::remove_file(&link).unwrap();
            if becomes_file {
                std::fs::write(&link, "a.txt\nmore\n").unwrap();
            } else {
                std::os::unix::fs::symlink("b.txt", &link).unwrap();
            }
            let mut panel = CommitPanel::default();
            panel.update(&dir, &git::status(&dir).unwrap());
            panel.message.set_text("m");
            panel.refresh_preview(&dir, true);
            // one of its changed lines is left out
            panel.focus(Pane::Diff);
            panel.toggle_by_line();
            panel.toggle();
            assert_eq!(panel.file_tick(&link), Tick::Some);
            let refused = panel.prepare(&dir).unwrap_err();
            assert!(refused.contains("link goes in whole"), "{refused}");
            // ticked whole, it goes in
            panel.focus(Pane::Files);
            panel.toggle();
            panel.toggle();
            assert_eq!(panel.file_tick(&link), Tick::All);
            assert!(panel.prepare(&dir).is_ok());
        }
    }

    #[test]
    fn a_merge_is_not_committed_with_a_change_that_is_not_ticked() {
        let files = [("a.txt", "a\nb\nc\n"), ("b.txt", "b\n"), ("own.txt", "o\n")];
        let dir = crate::testing::git_repository("merge-unticked", &files);
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
        std::fs::write(dir.join("b.txt"), "theirs\n").unwrap();
        crate::testing::commit_all(&dir, "theirs");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
        crate::testing::commit_all(&dir, "yours");
        assert!(git::branch::merge(&dir, "other").is_err());
        git::merge::resolve(&dir, &dir.join("a.txt"), "a\nBOTH\nc\n").unwrap();
        // a change of one's own, which the merge does not have
        std::fs::write(dir.join("own.txt"), "mine\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        panel.message.set_text("Merge");
        panel.checked.remove(&dir.join("own.txt"));
        assert!(panel.prepare(&dir).is_ok());
        panel.checked.remove(&dir.join("b.txt"));
        let refused = panel.prepare(&dir).unwrap_err();
        assert!(refused.contains("b.txt"), "{refused}");
    }
}
