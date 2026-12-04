//! The Commit tool window: the changed files with checkboxes, a message, and
//! Commit / Amend. It follows the git status; what is ticked stays ticked as status changes.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::git::{self, Change, CommitFile, DiffLine, DiffLineKind, FileStatus, LineId, Status};
use crate::message_box::MessageBox;
use crate::syntax::{self, LineHighlights};

/// Diff lines kept above a block `]c` jumps to.
const CHUNK_CONTEXT: usize = 2;

#[derive(Debug, Default)]
pub struct CommitPanel {
    /// Tracked changes first, then unversioned files.
    rows: Vec<Change>,
    /// The rows as shown: each group's folders, and the files under them.
    display: Vec<DisplayRow>,
    /// The display rows before the Unversioned Files group's.
    tracked_display: usize,
    /// The repository's top folder, to group files under theirs (set by `update`).
    root: Option<PathBuf>,
    /// Folder titles closed with `l` / `<CR>`, per group (the same folder can stand in
    /// both); they stay closed across status updates.
    collapsed: HashSet<(bool, PathBuf)>,
    checked: HashSet<PathBuf>,
    /// For a partly ticked file, the changed lines left out of the commit.
    excluded: HashMap<PathBuf, HashSet<LineId>>,
    /// The changed line of the previewed diff (an index into its lines) that `X` ticks, and
    /// whose block `x` ticks, after `]c` / `[c` / `J` / `K`.
    cursor: Option<usize>,
    /// Every path seen so far, so only new ones get the default tick.
    known: HashSet<PathBuf>,
    selected: usize,
    /// The first row shown; drawing keeps the selection in view.
    pub scroll: Cell<usize>,
    message: MessageBox,
    is_editing_message: bool,
    is_amend: bool,
    /// The selected file's diff, shown beside the list.
    preview: Option<Preview>,
    /// The first diff line shown; drawing keeps it within the diff.
    pub preview_top: Cell<usize>,
}

/// One line of the file list: a folder's title or a file under its folders.
#[derive(Debug)]
pub enum DisplayRow {
    /// A folder holding changed files (or files below it); `path` is its full path (the
    /// deepest folder of a merged chain), `name` what its title shows.
    Folder {
        path: PathBuf,
        name: String,
        depth: usize,
        is_open: bool,
        /// The files in the folder and below it.
        count: usize,
    },
    /// The file at `rows()[index]`, indented under the folders above it.
    File { index: usize, depth: usize },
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

/// A folder of the file list: the files directly in it and its subfolders.
#[derive(Default)]
struct FolderNode {
    /// Indices into the panel's rows of the files directly in the folder.
    files: Vec<usize>,
    /// Subfolders by their path from the repository root.
    folders: HashMap<PathBuf, FolderNode>,
}

impl FolderNode {
    /// The files in this folder and below it.
    fn total(&self) -> usize {
        self.files.len() + self.folders.values().map(FolderNode::total).sum::<usize>()
    }
}

/// How much of a changed block goes into the commit: `[x]`, `[-]` or `[ ]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    All,
    Some,
    None,
}

/// What committing one file would record.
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
}

impl CommitPanel {
    /// Takes the files of a new status, keeping ticks and the selection (a file or a folder
    /// title). New changes are ticked, new unversioned files are not.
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
        self.root = Some(root.to_path_buf());
        self.rebuild_display();
        self.restore_selection(selected);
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

    /// The display rows before the Unversioned Files group's.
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
        let Some(root) = self.root.clone() else {
            return;
        };
        let tracked = self.tracked_count();
        let tree = folder_tree(&root, &self.rows[..tracked], 0);
        self.push_group(&root, &tree, Path::new(""), 0, true);
        self.tracked_display = self.display.len();
        let tree = folder_tree(&root, &self.rows[tracked..], tracked);
        self.push_group(&root, &tree, Path::new(""), 0, false);
    }

    /// The tree's rows: each open folder's title, then its subfolders and its files.
    /// `prefix` is the folder the node stands in, to name a title from it.
    fn push_group(
        &mut self,
        root: &Path,
        node: &FolderNode,
        prefix: &Path,
        depth: usize,
        tracked: bool,
    ) {
        let mut folders: Vec<(&PathBuf, &FolderNode)> = node.folders.iter().collect();
        folders.sort_by(|a, b| {
            let (a, b) = (file_name(a.0), file_name(b.0));
            a.to_lowercase().cmp(&b.to_lowercase())
        });
        for (path, child) in folders {
            // a folder whose only content is one subfolder merges with it, as IntelliJ does:
            // one title for the whole chain, at the deepest folder's path
            let mut deep = child;
            let mut last = path;
            while deep.files.is_empty() && deep.folders.len() == 1 {
                let (only, next) = deep.folders.iter().next().unwrap();
                last = only;
                deep = next;
            }
            let is_open = !self.collapsed.contains(&(tracked, root.join(last)));
            self.display.push(DisplayRow::Folder {
                path: root.join(last),
                name: last
                    .strip_prefix(prefix)
                    .unwrap_or(last)
                    .to_string_lossy()
                    .into_owned(),
                depth,
                is_open,
                count: deep.total(),
            });
            if is_open {
                self.push_group(root, deep, last, depth + 1, tracked);
            }
        }
        // files by name ignoring case, as folders are
        let mut files: Vec<(String, usize)> = node
            .files
            .iter()
            .map(|&index| (file_name(&self.rows[index].path).to_lowercase(), index))
            .collect();
        files.sort();
        for (_, index) in files {
            self.display.push(DisplayRow::File { index, depth });
        }
    }

    /// How many rows are tracked changes; the unversioned files follow them.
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
        self.is_checked(path) && self.excluded.get(path).is_some_and(|left| !left.is_empty())
    }

    /// How much of a folder title's files (in its group) goes into the commit: `[x]` when
    /// all are ticked with all their changes, `[-]` when only some are or any is partly
    /// ticked, `[ ]` when none is.
    pub fn folder_tick(&self, index: usize) -> Tick {
        let Some(DisplayRow::Folder { path, .. }) = self.display.get(index) else {
            return Tick::None;
        };
        let tracked = index < self.tracked_display;
        let tracked_count = self.tracked_count();
        let (start, end) = if tracked {
            (0, tracked_count)
        } else {
            (tracked_count, self.rows.len())
        };
        let mut any = false;
        let mut all = true;
        for change in &self.rows[start..end] {
            if !change.path.starts_with(path) {
                continue;
            }
            if self.is_partial(&change.path) {
                return Tick::Some;
            }
            if self.is_checked(&change.path) {
                any = true;
            } else {
                all = false;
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
                .is_some_and(|left| left.contains(&id))
        });
        self.is_checked(path) && !is_left_out
    }

    /// How much of the previewed file's changed block `block` goes into the commit.
    pub fn block_tick(&self, block: usize) -> Tick {
        let Some(preview) = &self.preview else {
            return Tick::None;
        };
        let lines = preview.lines.as_deref().unwrap_or_default();
        let taken: Vec<bool> = lines
            .iter()
            .filter(|line| line.block == Some(block))
            .map(|line| self.is_line_taken(&preview.path, line))
            .collect();
        if taken.iter().all(|&is_taken| is_taken) {
            Tick::All
        } else if taken.iter().any(|&is_taken| is_taken) {
            Tick::Some
        } else {
            Tick::None
        }
    }

    /// The previewed diff's line `X` ticks (an index into its lines).
    pub fn current_line(&self) -> Option<usize> {
        self.cursor
    }

    /// The previewed file's block `x` ticks: the one holding the current line.
    pub fn current_chunk(&self) -> Option<usize> {
        let lines = self.preview.as_ref()?.lines.as_ref().ok()?;
        lines.get(self.cursor?)?.block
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

    pub fn is_editing_message(&self) -> bool {
        self.is_editing_message
    }

    pub fn is_amend(&self) -> bool {
        self.is_amend
    }

    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Works out the selected file's diff when the selection moved, or always when `force`
    /// is set (the file changed); a new file starts at the top.
    pub fn refresh_preview(&mut self, root: &Path, force: bool) {
        let Some(change) = self.selected_change().cloned() else {
            self.preview = None;
            return;
        };
        let is_same_file = self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.path == change.path);
        if is_same_file && !force {
            return;
        }
        if !is_same_file {
            self.preview_top.set(0);
            self.cursor = None;
        }
        let path = change.path.clone();
        let (lines, highlights) = match git::change_texts(root, &change) {
            Ok((base, current)) => {
                let lines = git::unified(&base, &current);
                let highlights = diff_highlights(&path, &base, &current, &lines);
                (Ok(lines), highlights)
            }
            Err(reason) => (Err(reason), Vec::new()),
        };
        let block_count = lines.as_ref().map_or(0, |lines| {
            lines
                .iter()
                .filter_map(|line| line.block)
                .max()
                .map_or(0, |last| last + 1)
        });
        let changed = |lines: &Result<Vec<DiffLine>, String>| -> Vec<LineId> {
            let lines = lines.as_deref().unwrap_or_default();
            lines.iter().filter_map(DiffLine::id).collect()
        };
        let was = self.preview.as_ref().map(|preview| changed(&preview.lines));
        if is_same_file && was != Some(changed(&lines)) {
            // the file changed so its lines moved: what was left out no longer fits
            self.excluded.remove(&path);
            self.cursor = None;
        }
        self.preview = Some(Preview {
            path,
            lines,
            highlights,
            block_count,
        });
    }

    pub fn scroll_preview(&mut self, lines: isize) {
        let top = self.preview_top.get().saturating_add_signed(lines);
        self.preview_top.set(top);
    }

    /// A message to start from (a merge's), unless one is being written already.
    pub fn suggest_message(&mut self, message: String) {
        if self.message.text().trim().is_empty() {
            self.message.set_text(&message);
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        let last = self.display.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(rows).min(last);
    }

    /// A click on the display row `row` (a file or a folder title).
    pub fn select(&mut self, row: usize) {
        self.selected = row.min(self.display.len().saturating_sub(1));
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
        let tracked_count = self.tracked_count();
        let (start, end) = if tracked {
            (0, tracked_count)
        } else {
            (tracked_count, self.rows.len())
        };
        let files: Vec<PathBuf> = self.rows[start..end]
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
        let depth = match row {
            DisplayRow::Folder { depth, .. } | DisplayRow::File { depth, .. } => *depth,
        };
        let Some(parent) = (0..self.selected).rev().find(
            |&row| matches!(self.display[row], DisplayRow::Folder { depth: at, .. } if at < depth),
        ) else {
            return;
        };
        self.selected = parent;
    }

    /// `]c` / `[c`: the first line of the previewed file's next or previous changed block
    /// becomes the current one, and comes into view.
    pub fn move_chunk(&mut self, forward: bool) {
        let Some(preview) = &self.preview else {
            return;
        };
        let count = preview.block_count;
        if count == 0 {
            return;
        }
        let next = match self.current_chunk() {
            Some(chunk) if forward => (chunk + 1) % count,
            Some(chunk) => (chunk + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        if let Ok(lines) = &preview.lines {
            let first = lines.iter().position(|line| line.block == Some(next));
            self.cursor = first;
            let top = first.unwrap_or(0).saturating_sub(CHUNK_CONTEXT);
            self.preview_top.set(top);
        }
    }

    /// `J` / `K`: the next or previous changed line becomes the current one (across blocks,
    /// wrapping around).
    pub fn move_line(&mut self, forward: bool) {
        let Some(Ok(lines)) = self.preview.as_ref().map(|preview| &preview.lines) else {
            return;
        };
        let changed: Vec<usize> = (0..lines.len())
            .filter(|&index| lines[index].id().is_some())
            .collect();
        let (Some(&first), Some(&last)) = (changed.first(), changed.last()) else {
            return;
        };
        self.cursor = Some(match self.cursor {
            Some(at) if forward => changed
                .iter()
                .copied()
                .find(|&index| index > at)
                .unwrap_or(first),
            Some(at) => changed
                .iter()
                .copied()
                .rev()
                .find(|&index| index < at)
                .unwrap_or(last),
            None if forward => first,
            None => last,
        });
    }

    /// A click on line `index` of the previewed diff: it becomes the current line and, if
    /// changed, is ticked in or out.
    pub fn toggle_line_at(&mut self, index: usize) {
        let is_changed = self
            .preview
            .as_ref()
            .and_then(|preview| preview.lines.as_ref().ok()?.get(index))
            .is_some_and(|line| line.id().is_some());
        if is_changed {
            self.cursor = Some(index);
            self.toggle_line();
        }
    }

    /// `x`: the current block in or out of the commit.
    pub fn toggle_chunk(&mut self) {
        let Some(chunk) = self.current_chunk() else {
            return;
        };
        self.toggle_lines(|line| line.block == Some(chunk));
    }

    /// `X`: just the current line in or out of the commit.
    pub fn toggle_line(&mut self) {
        let Some(cursor) = self.cursor else {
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
        let Some(preview) = &self.preview else {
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
            let others = all
                .iter()
                .filter(|id| !picked.contains(id))
                .copied()
                .collect();
            self.excluded.insert(path, others);
            return;
        }
        let left = self.excluded.entry(path.clone()).or_default();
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

    /// Keys go to the message (true: typing after its last char) or the file list (false).
    pub fn edit_message(&mut self, is_editing: bool) {
        self.is_editing_message = is_editing;
        if is_editing {
            self.message.start_typing();
        }
    }

    /// Amend on or off; turned on with no message yet, it starts from the last commit's.
    pub fn toggle_amend(&mut self, last_message: impl FnOnce() -> Option<String>) {
        self.is_amend = !self.is_amend;
        if self.is_amend && self.message.text().trim().is_empty() {
            self.message.set_text(&last_message().unwrap_or_default());
        }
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
            files.push((change.clone(), self.partial_text(root, change)?));
        }
        if files.is_empty() && !self.is_amend {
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
            self.is_editing_message = false;
        }
        self.is_amend = false;
        self.excluded.clear();
        self.cursor = None;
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
        let count = files.len();
        let noun = if count == 1 { "file" } else { "files" };
        Ok(format!("{what} {count} {noun}: {}", self.subject))
    }
}

impl CommitPanel {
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
        let (base, current) = git::change_texts(root, change)?;
        Ok(Some(git::apply_lines(&base, &current, |id| {
            !left.contains(&id)
        })))
    }
}

/// A path's last part as text, for sorting and showing.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// The files of a group as a folder tree: `offset` added to each file's index, so it points
/// into the panel's rows.
fn folder_tree(root: &Path, changes: &[Change], offset: usize) -> FolderNode {
    let mut tree = FolderNode::default();
    for (position, change) in changes.iter().enumerate() {
        let folder = change
            .path
            .parent()
            .and_then(|parent| parent.strip_prefix(root).ok())
            .unwrap_or(Path::new(""));
        // the folder and every folder above it, so a deep file nests under its folders
        let mut node = &mut tree;
        let mut path = PathBuf::new();
        for part in folder.components() {
            path.push(part.as_os_str());
            node = node.folders.entry(path.clone()).or_default();
        }
        node.files.push(offset + position);
    }
    tree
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
        std::fs::remove_dir_all(dir).unwrap();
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
                    "{}{} {}/ {} {}",
                    "  ".repeat(*depth),
                    if *is_open { "▾" } else { "▸" },
                    name,
                    count,
                    if *count == 1 { "file" } else { "files" }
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
        // j and k move over the folder titles too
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
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_sort_ignoring_case_as_folders_do() {
        let dir = git_repository("case-sort", &[("Zed.txt", "z\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("Zed.txt"), "z2\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        let mut panel = CommitPanel::default();
        panel.update(&dir, &git::status(&dir).unwrap());
        assert_eq!(shown(&panel), ["b.txt", "Zed.txt"]);
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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
        // one of the file's two changes left out: [-] although the file is ticked
        panel.move_chunk(true);
        panel.toggle_chunk();
        assert!(panel.is_partial(&dir.join("docs/f.txt")));
        assert_eq!(panel.folder_tick(0), Tick::Some);
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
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

        let ticks = |panel: &CommitPanel| (panel.block_tick(0), panel.block_tick(1));
        panel.move_chunk(true);
        assert_eq!(panel.current_chunk(), Some(0));
        panel.toggle_chunk();
        assert!(panel.is_partial(&path));
        assert_eq!(ticks(&panel), (Tick::None, Tick::All));
        // leaving out every change unticks the file
        panel.move_chunk(true);
        panel.toggle_chunk();
        assert!(!panel.is_checked(&path) && !panel.is_partial(&path));
        // ticking one change of an unticked file ticks only that one
        panel.toggle_chunk();
        assert!(panel.is_partial(&path));
        assert_eq!(ticks(&panel), (Tick::None, Tick::All));
        // one line of a change: J goes on to the added NINE, X leaves just it out
        panel.move_line(true);
        assert_eq!(panel.current_chunk(), Some(1), "still the second change");
        panel.toggle_line();
        assert_eq!(ticks(&panel), (Tick::None, Tick::Some));
        // <Space> takes the whole file again
        panel.toggle_selected();
        panel.toggle_selected();
        assert!(panel.is_checked(&path) && !panel.is_partial(&path));
        std::fs::remove_dir_all(dir).unwrap();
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
        assert_eq!(panel.preview_top.get(), 0, "a new file starts at the top");

        std::fs::write(dir.join("b.txt"), "b3\n").unwrap();
        panel.refresh_preview(&dir, false);
        assert_eq!(shown(&panel).1, "b2", "same file: kept until forced");
        panel.refresh_preview(&dir, true);
        assert_eq!(shown(&panel).1, "b3");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
