//! Keys in, edits out: the dispatcher, the editor and the Project tool window together, plus
//! `.` (repeat last change), which needs the keys of the last change and so can't live in
//! either alone. Keys go to whichever side has focus.

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::KeyCode;

use crate::action::{
    Action, CommitAction, DiffAction, GitAction, MergeAction, PopupAction, ProjectAction,
};
use crate::blame_card::{self, BlameCard};
use crate::branches::{Branches, Request, Row};
use crate::command_picker::CommandPicker;
use crate::commit::{self, CommitPanel, Pane as CommitPane};
use crate::conflicts::Conflicts;
use crate::diff_view::{DiffView, Right};
use crate::editor::{Direction, Editor, WindowId};
use crate::file_dialog::{FileDialog, Request as FileRequest};
use crate::find_in_files::{self, FindInFiles};
use crate::git::blame::Blame;
use crate::git::branch::{self, BranchError};
use crate::git::merge;
use crate::git::remote::{self, Operation, Outcome, Task};
use crate::git::{
    self, FileStatus, GitWatch, LineChanges, Status as GitStatus, history, log, remotes, tag,
};
use crate::git_panel::{GitPanel, Pane};
use crate::graphics::folder_of;
use crate::help::Help;
use crate::input::{Dispatcher, Key, Lookup};
use crate::merge_view::MergeView;
use crate::palette::{self, Needs, Palette, Run, Toggle};
use crate::popup::{Everywhere, EverywhereTab, Popup, QueryInput};
use crate::project::{FileFilter, ProjectTree, Watch};
use crate::prompt_history::PromptHistory;
use crate::recent::RecentFiles;
use crate::settings::{Setting, Settings};
use crate::settings_panel::SettingsPanel;
use crate::text::Position;
use crate::text::counted;
use crate::theme_picker::ThemePicker;
use crate::ui::theme;
use crate::vim::ex::{self, ExCommand};
use crate::vim::{Mode, Range, TextObject, default_keymap};
use crate::which_key::{self, Guide};

/// The keys of a change, without its counts, and the count they came to (`2d3w` → `dw`, 6).
/// A terminal paste has no keys: `pasted` holds its text, and `.` replays that instead.
#[derive(Debug, Default, Clone, PartialEq)]
struct Change {
    keys: Vec<Key>,
    count: Option<usize>,
    pasted: Option<String>,
}

/// The rows a turn of the mouse wheel moves: up is back; None for other mouse events.
fn wheel_rows(kind: MouseKind) -> Option<isize> {
    match kind {
        MouseKind::ScrollUp => Some(-SCROLL_LINES),
        MouseKind::ScrollDown => Some(SCROLL_LINES),
        _ => None,
    }
}

/// Two presses on the same spot within this make a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Lines (or tree rows) one turn of the mouse wheel moves.
const SCROLL_LINES: isize = 3;
/// Lines `<C-d>` / `<C-u>` move the Commit dialog's diff, about half of it.
const PREVIEW_SCROLL: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Drag,
    Release,
    ScrollUp,
    ScrollDown,
}

/// What the mouse is over, as the screen layout tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseTarget {
    /// A place in a window's text.
    Text(WindowId, crate::text::Position),
    /// A window's tab.
    Tab(WindowId, usize),
    TreeRow(usize),
    /// A result in the Search Everywhere popup.
    PopupRow(usize),
    /// The branch in the status bar.
    Branch,
    /// The Project tool window's edge, or the column a drag of it has reached.
    TreeEdge(u16),
    /// A key in the leader's guide.
    WhichKey(usize),
    /// The git blame column of a window, beside line `usize`.
    Annotation(WindowId, usize),
    /// The edge before a window (the divider on its left when `vertical`, otherwise its tab
    /// bar past the tabs), or the column or row `at` a drag of it has reached.
    WindowEdge {
        window: WindowId,
        vertical: bool,
        at: u16,
    },
    /// A line between two of the Git panel's panes, or the column or row a drag of it has
    /// reached.
    GitEdge {
        divider: crate::git_panel::Divider,
        at: u16,
    },
    /// A line of one of the Git panel's panes; `line` counts from the start of that pane's list,
    /// which is the row the panel itself numbers.
    GitRow {
        pane: crate::git_panel::Pane,
        line: usize,
    },
    /// A file or folder in the Commit dialog, or its tick.
    CommitFile {
        row: usize,
        on_tick: bool,
    },
    /// A line (an index into its lines) of the Commit dialog's diff, or its tick.
    CommitDiffLine {
        line: usize,
        on_tick: bool,
    },
    /// The Commit dialog's message.
    CommitMessage,
    /// A key named along the bottom of the Commit dialog or the Git panel: a click presses it.
    Key(Key),
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Editor,
    Project,
    /// Search Everywhere or Replace in Files.
    Popup,
    Commit,
    Diff,
    Merge,
    Git,
}

pub struct Session {
    editor: Editor,
    /// Kept while hidden, so it opens again as it was left.
    project: Option<ProjectTree>,
    is_project_shown: bool,
    /// The project's settings: the view toggles, kept in the project's `.yked` folder.
    settings: Settings,
    /// The global settings file (`~/.yked/settings`), read under the project's own.
    global_store: Option<PathBuf>,
    /// The popup over everything, while one is open.
    popup: Option<Popup>,
    /// The search popup last closed, for `<Space>sR`.
    last_search: Option<Popup>,
    /// Where focus goes back to when the popup closes.
    focus_before_popup: Focus,
    focus: Focus,
    dispatcher: Dispatcher,
    /// The command palette's entries run before, by name.
    palette_history: PromptHistory,
    /// Where a drag in the text began, while the button is held.
    drag_anchor: Option<crate::text::Position>,
    /// Whether the Project tool window's edge is being dragged.
    is_resizing_tree: bool,
    /// Opens a web link in the browser; tests put in one that only records it.
    open_url: fn(&str) -> std::io::Result<()>,
    /// A web link waiting for the answer to "open it?": the next key `y` opens it, any other
    /// declines.
    pending_url: Option<String>,
    /// The file the Project tool window last showed as current, while it is shown.
    followed: Option<PathBuf>,
    /// The keys typed since `q{reg}` began recording.
    macro_keys: Vec<Key>,
    /// The keys macros being played still have to type, as vim's typeahead: a macro played
    /// from a macro puts its keys first, and a failed motion drops them all.
    macro_queue: VecDeque<Key>,
    /// Whether `macro_queue` is being typed.
    is_playing_macro: bool,
    /// The register `@@` plays again.
    last_macro: Option<char>,
    /// The files shown lately, for `<leader>fr` and `<leader>,`.
    recent: RecentFiles,
    /// The file last noted in `recent`, as the buffer names it.
    noted: Option<PathBuf>,
    /// The window whose edge (left when true, otherwise top) is being dragged.
    resizing_window: Option<(WindowId, bool)>,
    /// The Git panel's divider being dragged, and which side of the Log it is.
    resizing_git: Option<crate::git_panel::Divider>,
    /// The last press, to tell a double click.
    last_press: Option<(Instant, MouseTarget)>,
    /// Keys since the editor was last idle in Normal mode, each marked if it was a count digit.
    recording: Vec<(Key, bool)>,
    /// The buffer's revision when the recording began, to tell whether it changed text.
    recording_revision: usize,
    /// False once the recording holds something `.` must not repeat (undo, `.` itself).
    is_repeatable: bool,
    last_change: Change,
    /// The repository's status, while the project is in one.
    git: Option<GitWatch>,
    /// Watches the folders of the open files, which may be outside the project; started once
    /// there is one. None inside when files can't be watched.
    file_watch: OnceCell<Option<Watch>>,
    /// Open files changed on disk: read again at the next tick, once they are written.
    has_changed_files: bool,
    /// Lines of the files on screen changed since the last commit.
    line_changes: LineChanges,
    /// Kept while closed, so ticks and the message stay.
    commit: CommitPanel,
    /// Whether the Commit dialog is open over the editor.
    is_commit_shown: bool,
    /// The side-by-side diff viewer, over everything while open.
    diff_view: Option<DiffView>,
    /// Where focus goes back to when the diff viewer closes.
    focus_before_diff: Focus,
    /// A commit, Update Project, Push or Fetch, while one runs in the background.
    remote: Option<Task>,
    /// The commit `remote` is making, and whether a push follows it.
    committing: Option<(Arc<commit::Request>, bool)>,
    /// The merge window, over the Conflicts dialog while open.
    merge_view: Option<MergeView>,
    /// The Git panel, over the editor while it or what it opened has focus.
    git_panel: Option<GitPanel>,
    /// The files annotated with git blame, by path.
    annotations: HashMap<PathBuf, Blame>,
    /// The commit the annotations were read at; a new one reads them again.
    annotated_at: String,
    /// Files whose blame git is reading in the background.
    blame_reads: Vec<BlameRead>,
    /// When the first key of the sequence being typed was pressed, for the leader's guide.
    sequence_started: Instant,
}

/// What a file's blame is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlameFor {
    /// To show the column.
    Column,
    /// The column shows already, but there is a new commit.
    Update,
    /// The card about one line.
    Card,
}

struct BlameRead {
    /// The file, as its buffer names it.
    path: PathBuf,
    purpose: BlameFor,
    receiver: Receiver<std::io::Result<Blame>>,
}

impl BlameRead {
    fn start(root: &Path, path: &Path, purpose: BlameFor) -> Self {
        let (sender, receiver) = mpsc::channel();
        let (root, file) = (root.to_path_buf(), canonical(path));
        std::thread::spawn(move || drop(sender.send(Blame::read(&root, &file))));
        Self {
            path: path.to_path_buf(),
            purpose,
            receiver,
        }
    }
}

impl Session {
    pub fn new(editor: Editor) -> Self {
        Self {
            editor,
            project: None,
            is_project_shown: false,
            settings: Settings::new(None),
            global_store: None,
            popup: None,
            last_search: None,
            focus_before_popup: Focus::Editor,
            focus: Focus::Editor,
            dispatcher: Dispatcher::new(default_keymap()),
            palette_history: PromptHistory::default(),
            sequence_started: Instant::now(),
            drag_anchor: None,
            is_resizing_tree: false,
            open_url: open_in_browser,
            pending_url: None,
            followed: None,
            macro_keys: Vec::new(),
            macro_queue: VecDeque::new(),
            is_playing_macro: false,
            last_macro: None,
            recent: RecentFiles::default(),
            noted: None,
            resizing_window: None,
            resizing_git: None,
            last_press: None,
            recording: Vec::new(),
            recording_revision: 0,
            is_repeatable: true,
            last_change: Change::default(),
            git: None,
            file_watch: OnceCell::new(),
            has_changed_files: false,
            line_changes: LineChanges::default(),
            commit: CommitPanel::default(),
            is_commit_shown: false,
            diff_view: None,
            focus_before_diff: Focus::Editor,
            remote: None,
            committing: None,
            merge_view: None,
            git_panel: None,
            annotations: HashMap::new(),
            annotated_at: String::new(),
            blame_reads: Vec::new(),
        }
    }

    /// The same session keeping its recent files in `store` between runs.
    /// Keeps the `:` commands, the searched patterns and the palette's last entries in `folder` between runs.
    pub fn with_prompt_history(mut self, folder: PathBuf) -> Self {
        let history = |name| PromptHistory::load(folder.join(name));
        self.editor.set_command_history(history("commands"));
        self.dispatcher.set_search_history(history("searches"));
        self.palette_history = history("palette");
        self
    }

    pub fn with_recent_files(mut self, store: PathBuf) -> Self {
        self.recent = RecentFiles::load(store);
        self.note_recent_file();
        self
    }

    /// The file shown now goes first in the recent files.
    fn note_recent_file(&mut self) {
        let current = self.editor.buffer().path();
        if current == self.noted.as_deref() {
            return;
        }
        self.noted = current.map(Path::to_path_buf);
        if let Some(path) = current {
            let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            self.recent.note(&full);
        }
    }

    /// `<leader>fr`: the recent files that still exist, the one shown now left out.
    fn open_recent_files(&mut self) {
        let current = self
            .noted
            .as_deref()
            .and_then(|path| path.canonicalize().ok());
        let files: Vec<PathBuf> = self
            .recent
            .files()
            .iter()
            .filter(|file| Some(*file) != current.as_ref() && file.is_file())
            .cloned()
            .collect();
        self.open_file_list("Recent Files", &files);
    }

    /// `<leader>,`: the open files, the last shown first, then this one, as LazyVim's
    /// buffer list.
    fn open_tab_switcher(&mut self) {
        let open: Vec<PathBuf> = self
            .editor
            .open_files()
            .into_iter()
            .map(|path| path.canonicalize().unwrap_or(path))
            .collect();
        let mut files: Vec<PathBuf> = self
            .recent
            .files()
            .iter()
            .filter(|file| open.contains(file))
            .cloned()
            .collect();
        files.extend(
            open.into_iter()
                .filter(|file| !files.contains(file))
                .collect::<Vec<_>>(),
        );
        if files.len() > 1 {
            files.swap(0, 1);
        }
        self.open_file_list("Open Files", &files);
    }

    fn open_file_list(&mut self, title: &'static str, files: &[PathBuf]) {
        let mut everywhere =
            Everywhere::listed(&self.project_root(), self.file_filter(), title, files);
        everywhere.files.set_open_texts(self.editor.unsaved_texts());
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// The same session with the Project tool window shown and focused, as `yked dir` starts.
    /// Follows the git status of the repository the project is in, if it is in one.
    pub fn with_git(mut self) -> Self {
        if let Some((watch, error)) = GitWatch::open(&self.project_root()) {
            self.git = Some(watch);
            if let Some(error) = error {
                self.editor.show_message(error);
            } else if let Some(root) = self.git.as_ref().map(GitWatch::root)
                && let Some(warning) = crate::git::trust::warning(root)
            {
                self.editor.show_message(warning);
            }
        }
        self
    }

    pub fn git_status(&self) -> Option<&GitStatus> {
        self.git.as_ref().and_then(GitWatch::status)
    }

    /// Lines changed since the last commit, while the project is in a repository.
    pub fn line_changes(&self) -> Option<&LineChanges> {
        self.git_status().map(|_| &self.line_changes)
    }

    /// Works out again the changed lines of every file shown whose text has changed.
    pub fn update_line_changes(&mut self) {
        let Some(git) = &self.git else {
            return;
        };
        let Some(status) = git.status() else {
            return;
        };
        if status.commit != self.annotated_at {
            self.annotated_at = status.commit.clone();
            for path in self.annotations.keys() {
                self.blame_reads.retain(|read| read.path != *path);
                let read = BlameRead::start(git.root(), path, BlameFor::Update);
                self.blame_reads.push(read);
            }
        }
        for window in self.editor.layout().windows() {
            let buffer = self.editor.window(window).document.buffer();
            if let Some(path) = buffer.path() {
                self.line_changes
                    .update(git.root(), status, path, buffer.revision(), || {
                        buffer.text()
                    });
                if let Some(blame) = self.annotations.get_mut(path) {
                    blame.follow(buffer.revision(), || format!("{}\n", buffer.text()));
                }
            }
        }
    }

    /// The files annotated with git blame, by path.
    pub fn annotations(&self) -> &HashMap<PathBuf, Blame> {
        &self.annotations
    }

    /// `<Space>ga`: annotates the file with git blame, or stops; `<Space>ghb`: a card about the
    /// cursor's line. Git reads the file's history in the background.
    fn blame(&mut self, is_whole_file: bool) {
        let Some(path) = self.editor.buffer().path().map(Path::to_path_buf) else {
            self.editor
                .show_message("Blame: the file isn't saved yet".to_string());
            return;
        };
        let is_shown = self.annotations.contains_key(&path);
        if is_whole_file {
            let reads = self.blame_reads.len();
            self.blame_reads.retain(|read| read.path != path);
            if self.annotations.remove(&path).is_some() || self.blame_reads.len() < reads {
                return;
            }
        }
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Blame: not in a git repository".to_string());
            return;
        };
        let purpose = if is_whole_file {
            BlameFor::Column
        } else {
            let line = self.editor.cursor().pos.line;
            let card = BlameCard::new(path.clone(), line);
            self.open_popup(Popup::Blame(Box::new(card)));
            if is_shown {
                self.fill_blame_card(None);
                return;
            }
            BlameFor::Card
        };
        self.blame_reads
            .push(BlameRead::start(&root, &path, purpose));
    }

    /// The card, from the blame just `read` or else the column's.
    fn fill_blame_card(&mut self, read: Option<Blame>) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        let revision = self.editor.buffer().revision();
        let text = self.edited_text();
        let Some(Popup::Blame(card)) = &mut self.popup else {
            return;
        };
        let mut read = read;
        let blame = read.as_mut().or(self.annotations.get_mut(&card.path));
        if let Some(blame) = blame {
            blame.follow(revision, || text.clone());
            card.fill(&root, blame, &text);
        }
    }

    /// Takes in the blames git has read; true when there was one.
    fn take_blames(&mut self) -> bool {
        let mut done = Vec::new();
        self.blame_reads
            .retain(|read| match read.receiver.try_recv() {
                Ok(blame) => {
                    done.push((read.path.clone(), read.purpose, blame));
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });
        let is_news = !done.is_empty();
        for (path, purpose, blame) in done {
            let is_awaited = purpose != BlameFor::Card
                || matches!(&self.popup, Some(Popup::Blame(card)) if card.path == path);
            match blame {
                _ if !is_awaited => {}
                Ok(blame) if purpose == BlameFor::Card => self.fill_blame_card(Some(blame)),
                Ok(blame) => {
                    self.annotations.insert(path, blame);
                    if purpose == BlameFor::Column {
                        self.editor.show_message(
                            "Blame: click a label for its commit, <Space>ghb for the cursor's line"
                                .to_string(),
                        );
                    }
                }
                Err(error) => {
                    self.annotations.remove(&path);
                    if purpose == BlameFor::Card {
                        self.close_popup();
                    }
                    if purpose != BlameFor::Update {
                        self.editor.show_message(format!("Blame: {error}"));
                    }
                }
            }
        }
        is_news
    }

    /// `<CR>` on the blame card: its commit in the Git panel, or the diff for a line not
    /// committed yet.
    fn open_blamed(&mut self) {
        let Some(Popup::Blame(card)) = &self.popup else {
            return;
        };
        match &card.content {
            blame_card::Content::Commit { commit, .. } => {
                let hash = commit.hash.clone();
                self.close_popup();
                self.show_commit(&hash);
            }
            blame_card::Content::Edited(Some(_)) => {
                self.close_popup();
                self.preview_hunk();
            }
            blame_card::Content::Edited(None) | blame_card::Content::Loading => {}
        }
    }

    /// `]h` / `[h`: the cursor goes to the start of the next or previous changed block,
    /// wrapping around the file.
    fn next_hunk(&mut self, forward: bool) {
        self.update_line_changes();
        let line = self.editor.cursor().pos.line;
        let Some(path) = self.editor.buffer().path() else {
            return;
        };
        let starts: Vec<usize> = self
            .line_changes
            .of(path)
            .iter()
            .map(|hunk| hunk.lines.start)
            .collect();
        let target = if forward {
            starts
                .iter()
                .find(|&&start| start > line)
                .or(starts.first())
        } else {
            starts
                .iter()
                .rev()
                .find(|&&start| start < line)
                .or(starts.last())
        };
        match target {
            Some(&start) => self.editor.go_to(Position::new(start, 0)),
            None => self
                .editor
                .show_message("No changes since the last commit".to_string()),
        }
    }

    /// `]H` / `[H`: the cursor goes to the start of the last or first changed block.
    fn edge_hunk(&mut self, last: bool) {
        self.update_line_changes();
        let Some(path) = self.editor.buffer().path() else {
            return;
        };
        let hunks = self.line_changes.of(path);
        let edge = if last { hunks.last() } else { hunks.first() };
        match edge.map(|hunk| hunk.lines.start) {
            Some(start) => self.editor.go_to(Position::new(start, 0)),
            None => self
                .editor
                .show_message("No changes since the last commit".to_string()),
        }
    }

    /// `ih` needs the current file's changed lines, which the session works out.
    fn hand_changed_lines(&mut self) {
        self.update_line_changes();
        let changed = self.editor.buffer().path().map_or_else(Vec::new, |path| {
            let hunks = self.line_changes.of(path).iter();
            let lines = hunks.map(|hunk| hunk.lines.clone());
            lines.filter(|lines| !lines.is_empty()).collect()
        });
        self.editor.set_changed_lines(changed);
    }

    /// `<Space>ghp`: the diff of the file, at the change under the cursor.
    fn preview_hunk(&mut self) {
        let Some((path, title, base)) = self.edited_file_at_head("Diff") else {
            return;
        };
        let mut view = DiffView::new(&path, title, Right::Editor, &base, &self.edited_text());
        if view.show_change_at(self.editor.cursor().pos.line) {
            self.open_diff(view);
        } else {
            self.editor
                .show_message("No change at the cursor".to_string());
        }
    }

    pub fn with_project(mut self, tree: ProjectTree) -> Self {
        self.project = Some(tree);
        self.is_project_shown = true;
        self.focus = Focus::Project;
        let root = self.project_root();
        self.settings = Settings::for_root(&root, self.global_store.as_deref());
        self.editor.apply_settings(&self.settings);
        let wanted = FileFilter {
            shows_hidden: self.settings.get(Setting::ShowsHidden),
            shows_ignored: self.settings.get(Setting::ShowsIgnored),
        };
        if let Some(tree) = self.project.as_mut()
            && tree.filter() != wanted
            && let Err(error) = tree.set_filter(wanted)
        {
            self.editor.show_message(format!("project: {error}"));
        }
        // the first key already means the open file's row
        self.follow_current_file();
        self
    }

    /// The global settings file: its keys apply everywhere, a project's file over them.
    pub fn with_global_settings(mut self, store: PathBuf) -> Self {
        self.settings = Settings::new(Some(&store));
        self.global_store = Some(store);
        self
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// The settings in force: the toggles and the theme, global under the project's.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The Project tool window, while it is shown.
    pub fn project(&self) -> Option<&ProjectTree> {
        self.project.as_ref().filter(|_| self.is_project_shown)
    }

    fn project_mut(&mut self) -> Option<&mut ProjectTree> {
        self.project.as_mut().filter(|_| self.is_project_shown)
    }

    /// The top folder of the repository, while the project is in one.
    pub fn git_root(&self) -> Option<&Path> {
        self.git.as_ref().map(GitWatch::root)
    }

    /// The Git panel, while open.
    pub fn git_panel(&self) -> Option<&GitPanel> {
        self.git_panel.as_ref()
    }

    /// The merge window, while open.
    pub fn merge_view(&self) -> Option<&MergeView> {
        self.merge_view.as_ref()
    }

    /// The diff viewer, while open.
    pub fn diff_view(&self) -> Option<&DiffView> {
        self.diff_view.as_ref()
    }

    /// The Commit dialog, while open.
    pub fn commit_panel(&self) -> Option<&CommitPanel> {
        self.is_commit_shown.then_some(&self.commit)
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// The popup over everything, while one is open.
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Whether work is running in the background (a text search), so the screen
    /// should be redrawn as results come in.
    /// What runs in the background and its latest progress, for the message line.
    pub fn progress(&self) -> Option<(&'static str, &str)> {
        let task = self.remote.as_ref()?;
        Some((task.label, &task.progress))
    }

    pub fn is_busy(&self) -> bool {
        // copied text is lit up for a moment, and the screen must be drawn when it goes out
        let is_reading = self.remote.is_some() || !self.blame_reads.is_empty();
        if is_reading || self.editor.flash().is_some() {
            return true;
        }
        if self.is_commit_shown && self.commit.is_counting()
            || self.git_panel.as_ref().is_some_and(GitPanel::is_loading)
        {
            return true;
        }
        if let Some(Popup::Branches(branches)) = &self.popup {
            return branches.is_comparing();
        }
        let find = self.popup.as_ref().and_then(Popup::text_search);
        find.is_some_and(FindInFiles::is_searching)
    }

    /// Waits for background work to finish (tests only; the app polls instead).
    #[cfg(test)]
    pub fn wait_for_background(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while (self.remote.is_some()
            || !self.blame_reads.is_empty()
            || (self.is_commit_shown && self.commit.is_counting())
            || self.git_panel.as_ref().is_some_and(GitPanel::is_loading)
            || matches!(&self.popup, Some(Popup::Branches(it)) if it.is_comparing()))
            && Instant::now() < deadline
        {
            self.tick();
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(git) = self.git.as_mut().filter(|git| git.status().is_none()) {
            git.wait();
        }
        if let Some(find) = self.popup.as_mut().and_then(Popup::text_search_mut) {
            find.wait();
        }
    }

    /// Takes in what background work has produced since the last call.
    /// Takes in what background work has found; true when there is something new to draw.
    pub fn tick(&mut self) -> bool {
        if self.editor.expire_flash(Instant::now()) {
            return true;
        }
        if self.take_blames() {
            return true;
        }
        if let Some(task) = &mut self.remote {
            if let Some(outcome) = task.poll() {
                self.remote = None;
                self.editor.reload_changed_files();
                let is_conflict = matches!(outcome, Outcome::Conflicts(_));
                let is_done = matches!(outcome, Outcome::Done(_));
                let (Outcome::Done(message)
                | Outcome::Conflicts(message)
                | Outcome::Failed(message)) = outcome;
                self.editor.show_message(message);
                self.reload_git_panel();
                if is_conflict {
                    self.open_conflicts();
                }
                if let Some((request, then_push)) = self.committing.take() {
                    self.finish_commit(&request, is_done, then_push);
                }
            }
            return true;
        }
        if self.is_commit_shown && self.commit.poll() {
            return true;
        }
        if self.git_panel.as_mut().is_some_and(GitPanel::poll) {
            return true;
        }
        if let Some(Popup::Branches(branches)) = &mut self.popup
            && branches.poll()
        {
            return true;
        }
        if let Some(find) = self.popup.as_mut().and_then(Popup::text_search_mut) {
            find.poll();
            return true;
        }
        // files added or removed outside yked show up in the Project tree
        let is_tree_changed = self.project.as_mut().is_some_and(ProjectTree::take_changes);
        let is_tree_changed = self.reload_files_changed_outside() || is_tree_changed;
        let Some(git) = self.git.as_mut() else {
            return is_tree_changed;
        };
        let Some(is_changed) = git.poll() else {
            return is_tree_changed;
        };
        // files changed on disk (a checkout, a pull in another terminal): reload clean ones
        let reloaded = self.editor.reload_changed_files() > 0;
        if let Some(status) = git.status() {
            self.commit.update(git.root(), status);
        }
        if self.is_commit_shown {
            // files changed on disk, so the diff may have, even with the same status
            self.commit.refresh_preview(git.root(), true);
            self.commit.count_in_background();
        }
        // a commit, checkout or merge, here or in another terminal: the log is read again
        if self
            .git_panel
            .as_ref()
            .is_some_and(|panel| panel.read_at != self.head())
        {
            self.reload_git_panel();
        }
        is_changed || reloaded || self.is_commit_shown || is_tree_changed
    }

    /// Reads open files that another program changed again, in a repository or not; whether
    /// there were any.
    fn reload_files_changed_outside(&mut self) -> bool {
        let files = self.editor.open_files();
        if files.is_empty() && self.file_watch.get().is_none() {
            return false;
        }
        self.file_watch.get_or_init(Watch::start);
        let Some(Some(watch)) = self.file_watch.get_mut() else {
            return false;
        };
        let changed = watch.take();
        let folders = files.iter().map(|file| folder_of(file).to_path_buf());
        // a folder made again came with files whose changes nobody saw
        let is_new = watch.follow(&folders.collect());
        // by name, as the watcher may write a path another way
        let is_open = |path: &PathBuf| {
            files
                .iter()
                .any(|file| file.file_name() == path.file_name())
        };
        let has_changed = is_new || changed.iter().any(is_open);
        std::mem::replace(&mut self.has_changed_files, has_changed)
            && self.editor.reload_changed_files() > 0
    }

    /// Whether background work may bring news without a key being pressed.
    pub fn is_watching(&self) -> bool {
        self.git.is_some() || self.project.is_some() || !self.editor.open_files().is_empty()
    }

    /// The keymap layer keys go to: the editor's mode, or the tree's while it has focus.
    /// `:help`, opened at the section about where it was asked from.
    fn open_help(&mut self) {
        let section = match self.focus {
            Focus::Project => "Project tool window",
            Focus::Git => "Git panel",
            Focus::Diff => "Diff viewer",
            Focus::Merge => "Conflicts and merging",
            Focus::Commit => "Commit dialog",
            Focus::Editor if self.editor.is_previewing() => "Markdown preview",
            Focus::Editor | Focus::Popup => "Start here",
        };
        self.open_popup(Popup::Help(Help::open_at(section)));
    }

    pub fn input_mode(&self) -> Mode {
        match self.focus {
            Focus::Project => Mode::ProjectTree,
            Focus::Popup => Mode::Popup,
            Focus::Commit => match self.commit.pane() {
                CommitPane::Files => Mode::CommitFiles,
                CommitPane::Diff => Mode::CommitDiff,
                CommitPane::Message => Mode::CommitMessage,
            },
            Focus::Diff => Mode::DiffView,
            Focus::Merge => Mode::MergeView,
            Focus::Git
                if self
                    .git_panel
                    .as_ref()
                    .is_some_and(|panel| panel.filtering().is_some()) =>
            {
                Mode::GitFilter
            }
            Focus::Git => Mode::GitPanel,
            Focus::Editor if self.editor.mode() == Mode::Normal && self.editor.is_previewing() => {
                Mode::MarkdownPreview
            }
            Focus::Editor => self.editor.mode(),
        }
    }

    /// The mode the cursor's shape shows: the Commit message box's own vim mode while it is
    /// edited (a bar while typing, a block in Normal mode), otherwise where keys go.
    pub fn cursor_mode(&self) -> Mode {
        if self.focus == Focus::Commit && self.commit.is_editing_message() {
            self.commit.message_box().editor().mode()
        } else {
            self.input_mode()
        }
    }

    pub fn editor_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }

    #[cfg(test)]
    pub fn into_editor(self) -> Editor {
        self.editor
    }

    /// Types `notation` (vim notation, as `crate::testing::keys` reads it).
    #[cfg(test)]
    pub fn press(&mut self, notation: &str) {
        for key in crate::testing::keys(notation) {
            self.handle_key(key);
        }
    }

    /// The `/` or `?` prompt and its pattern, while one is typed.
    pub fn search_prompt(&self) -> Option<(char, &str)> {
        self.dispatcher.search_prompt()
    }

    /// Keys of the command being typed, for the status bar.
    pub fn pending(&self) -> &[Key] {
        self.dispatcher.pending()
    }

    /// The leader's guide, once the keys typed after `<Space>` have waited
    /// `which_key::DELAY` at `now`.
    pub fn which_key(&self, now: Instant) -> Option<Guide> {
        if now < self.sequence_started + which_key::DELAY {
            return None;
        }
        self.next_guide()
    }

    /// How long until the leader's guide shows, while keys typed after `<Space>` wait for it.
    pub fn which_key_wait(&self, now: Instant) -> Option<Duration> {
        let due = self.sequence_started + which_key::DELAY;
        (now < due && self.next_guide().is_some()).then(|| due - now)
    }

    /// Whether a key typed in the Commit dialog's message is one of the dialog's own (`<Tab>`,
    /// Ctrl+C commit, ...) rather than one for the message box.
    fn is_dialog_key(&self, key: Key) -> bool {
        let keymap = self.dispatcher.keymap();
        !self.commit.message_box().is_waiting()
            && matches!(
                keymap.lookup(Mode::CommitMessage, &[key]),
                Lookup::Matched(_)
            )
    }

    fn next_guide(&self) -> Option<Guide> {
        let keymap = self.dispatcher.keymap();
        which_key::guide(keymap, self.input_mode(), self.dispatcher.pending())
    }

    pub fn handle_key(&mut self, key: Key) {
        // a link waits for the answer to opening it: `y` opens, any other key declines
        if let Some(url) = self.pending_url.take() {
            if key == Key::char('y') {
                let message = match (self.open_url)(&url) {
                    Ok(()) => format!("Opened {url}"),
                    Err(error) => format!("Can't open {url}: {error}"),
                };
                self.editor.show_message(message);
            }
            return;
        }
        // a file with kept unsaved text asks for it: `y` loads, `n` or `<Esc>` drops,
        // any other key leaves both alone
        if self.editor.is_offering_recovery() {
            let answer = match key.code {
                KeyCode::Char('y') => Some(true),
                KeyCode::Char('n') | KeyCode::Esc => Some(false),
                _ => None,
            };
            self.editor.apply(&Action::RecoveryAnswer(answer));
            self.note_recent_file();
            return;
        }
        if self.editor.recording_macro().is_some() {
            // `q` in NORMAL mode, with nothing half typed, ends the recording
            if key == Key::char('q') && self.is_idle() && self.focus == Focus::Editor {
                let keys: String = std::mem::take(&mut self.macro_keys)
                    .into_iter()
                    .filter_map(Key::vim_notation)
                    .collect();
                self.editor.set_recording_macro(None, &keys);
                return;
            }
            self.macro_keys.push(key);
        }
        self.type_key(key);
        // nothing left to edit: the tree is where the next file is opened from. Only once the
        // whole key is done, so a macro's other keys never land in the tree
        if self.editor.take_closed_last_tab() && self.focus == Focus::Editor {
            self.show_project();
        }
    }

    /// One key, typed or played by a macro.
    fn type_key(&mut self, key: Key) {
        if self.answer_popup_question(key) {
            return;
        }
        // `s` / `S` labels show: the key picks one
        if self.editor.jump_labels().is_some() && self.focus == Focus::Editor {
            self.editor.apply(&Action::JumpLabelKey(key));
            self.note_recent_file();
            return;
        }
        // `:s/…/…/c` asks about a match: the key answers it
        if self.editor.is_confirming_substitute() && self.focus == Focus::Editor {
            self.editor.apply(&Action::SubstituteAnswer(key));
            self.note_recent_file();
            return;
        }
        let waits = self.editor.waits_for_insert_command();
        self.feed_key(key);
        self.note_recent_file();
        // Ctrl+O in INSERT mode: once its command is complete, typing goes on
        if waits && self.dispatcher.pending().is_empty() && self.focus == Focus::Editor {
            self.editor.end_insert_command();
        }
        self.follow_current_file();
        self.preview_theme();
    }

    /// While the theme picker shows, the screen is drawn with its selected theme.
    fn preview_theme(&self) {
        if let Some(Popup::Theme(picker)) = &self.popup {
            theme::set(picker.chosen().unwrap_or_else(|| self.kept_theme()));
        }
    }

    /// The theme the settings name.
    fn kept_theme(&self) -> crate::ui::palettes::Palette {
        theme::named_or_default(self.settings.theme())
    }

    /// The key that answers a popup's question (replace everything? abort the merge?): the one
    /// that says yes, or any other to take it back. False when nothing is asked.
    fn answer_popup_question(&mut self, key: Key) -> bool {
        if self.merge_view.is_some() {
            return false;
        }
        match &mut self.popup {
            Some(Popup::Replace(find)) if find.is_confirming => {
                find.is_confirming = false;
                if key == Key::plain(KeyCode::Enter) || key == Key::ctrl('a') {
                    self.replace(true);
                }
            }
            Some(Popup::Conflicts(conflicts)) if conflicts.is_aborting => {
                conflicts.is_aborting = false;
                if key == Key::char('a') {
                    self.abort_operation();
                }
            }
            Some(Popup::Palette(palette)) if palette.is_asking => {
                palette.is_asking = false;
                if key == Key::plain(KeyCode::Enter)
                    && let Some(entry) = palette.chosen()
                {
                    self.run_entry(entry);
                }
            }
            _ => return false,
        }
        true
    }

    /// Text the terminal pasted in one piece (bracketed paste). It goes in as text, never as
    /// keys: where it cannot be text (the tree, a half-typed command) it is dropped.
    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let one_line = text.chars().filter(|&c| c != '\n');
        if self.search_prompt().is_some() {
            for c in one_line {
                self.handle_key(Key::char(c));
            }
            return;
        }
        if !self.dispatcher.pending().is_empty() {
            return;
        }
        match self.input_mode() {
            Mode::Normal
            | Mode::Insert
            | Mode::Replace
            | Mode::Visual
            | Mode::VisualLine
            | Mode::VisualBlock
            | Mode::Command => {
                let revision = self.editor.buffer().revision();
                self.editor.apply(&Action::Paste(text.to_string()));
                if self.editor.buffer().revision() != revision {
                    self.last_change = Change {
                        keys: Vec::new(),
                        count: None,
                        pasted: Some(text.to_string()),
                    };
                    // keys typed around the paste must not record a change over it
                    self.recording.clear();
                    self.recording_revision = self.editor.buffer().revision();
                }
            }
            Mode::CommitMessage => self.commit.message_box_mut().paste(&text),
            Mode::Popup => {
                if let Some(popup) = &mut self.popup {
                    one_line.for_each(|c| popup.type_char(c));
                }
                self.preview_theme();
            }
            Mode::GitFilter => {
                if let Some(panel) = &mut self.git_panel {
                    one_line.for_each(|c| panel.type_char(c));
                }
            }
            _ => {}
        }
    }

    fn feed_key(&mut self, key: Key) {
        if self.dispatcher.pending().is_empty() {
            self.sequence_started = Instant::now();
        }
        if self.focus == Focus::Commit
            && self.commit.is_editing_message()
            && !self.is_dialog_key(key)
        {
            if !self.commit.message_box_mut().key(key, &mut self.editor) {
                self.commit_action(CommitAction::Focus(CommitPane::Files));
            }
            return;
        }
        if self.is_idle() {
            self.recording.clear();
            self.recording_revision = self.editor.buffer().revision();
            self.is_repeatable = true;
        }
        let mode = self.input_mode();
        let is_count = self.dispatcher.is_count_key(mode, key);
        self.recording.push((key, is_count));
        for action in self.dispatcher.feed(mode, key) {
            self.perform(action);
        }
        self.drop_git_panel_behind_editor();
        let changed_text = self.editor.buffer().revision() != self.recording_revision;
        if self.is_idle() && changed_text && self.is_repeatable {
            self.last_change = split_counts(&self.recording);
        }
    }

    /// Carries out what a key, or an entry of the command palette, means.
    fn perform(&mut self, action: Action) {
        // on a Markdown page these mean the line it shows, not where the text was left
        if matches!(
            action,
            Action::Blame { .. } | Action::OpenDiff | Action::PreviewHunk | Action::RollBack { .. }
        ) {
            self.editor.follow_page();
        }
        match action {
            Action::Project(action) => self.project_action(action),
            Action::OpenSearch => {
                let everywhere = self.everywhere(self.active_folder());
                self.open_popup(Popup::Everywhere(Box::new(everywhere)));
            }
            Action::OpenHelp => self.open_help(),
            Action::OpenRecentFiles => self.open_recent_files(),
            Action::OpenSettings => self.open_settings(),
            Action::RecordMacro(register) => self.record_macro(register),
            Action::PlayMacro { register, count } => self.play_macro(register, count),
            Action::OpenTabSwitcher => self.open_tab_switcher(),
            Action::SearchWordInFiles => self.search_word_in_files(),
            Action::SearchFileLines => self.search_file_lines(),
            Action::ResumeSearch => self.resume_search(),
            Action::OpenCommandHistory => {
                let picker = CommandPicker::new(self.editor.command_history());
                self.open_popup(Popup::Commands(picker));
            }
            Action::ExecuteCommandLine
                if ex::parse(self.editor.command_line()) == Ok(ExCommand::Help) =>
            {
                self.editor.remember_command_line();
                self.editor.apply(&Action::SetMode(Mode::Normal));
                self.open_help();
            }
            Action::ExecuteCommandLine
                if ex::parse(self.editor.command_line()) == Ok(ExCommand::Settings) =>
            {
                self.editor.remember_command_line();
                self.editor.apply(&Action::SetMode(Mode::Normal));
                self.open_settings();
            }
            Action::OpenPalette => self.open_palette(),
            Action::OpenFindInFiles => self.open_text_search(""),
            Action::OpenReplaceInFiles => self.open_replace_in_files(),
            Action::Popup(action) => self.popup_action(action),
            Action::InsertChar(c)
                if matches!(self.popup, Some(Popup::Conflicts(_)))
                    && self.focus == Focus::Popup =>
            {
                self.conflicts_key(c)
            }
            Action::InsertChar('y')
                if matches!(self.popup, Some(Popup::Blame(_))) && self.focus == Focus::Popup =>
            {
                if let Some(Popup::Blame(card)) = &self.popup
                    && let blame_card::Content::Commit { commit, .. } = &card.content
                {
                    let what = format!("the hash of {}", commit.short_hash());
                    self.editor.copy(commit.hash.clone(), &what);
                }
            }
            // the settings panel has no typed text: j and k move in it
            Action::InsertChar(c @ ('j' | 'k'))
                if matches!(self.popup, Some(Popup::Settings(_))) && self.focus == Focus::Popup =>
            {
                if let Some(popup) = &mut self.popup {
                    popup.move_by(if c == 'j' { 1 } else { -1 });
                }
            }
            Action::InsertChar(c)
                if matches!(self.popup, Some(Popup::Branches(_))) && self.focus == Focus::Popup =>
            {
                if let Some(Popup::Branches(branches)) = &mut self.popup
                    && let Some(request) = branches.key(c)
                {
                    self.run_branch_request(request);
                }
            }
            Action::InsertChar(c) if self.focus == Focus::Popup => {
                if let Some(popup) = &mut self.popup {
                    popup.type_char(c);
                }
            }
            Action::InsertChar(c) if self.focus == Focus::Git => {
                if let Some(panel) = &mut self.git_panel {
                    panel.type_char(c);
                }
            }
            Action::OpenGit { is_file_history } => self.open_git(is_file_history),
            Action::Git(action) => self.git_action(action),
            Action::Blame { is_whole_file } => self.blame(is_whole_file),
            Action::ToggleCommit => self.toggle_commit(),
            Action::Commit(action) => self.commit_action(action),
            Action::OpenDiff => self.open_file_diff(),
            Action::OpenBranches => self.open_branches(),
            Action::Remote(operation) => self.start_remote(operation),
            Action::OpenConflicts => self.open_conflicts(),
            Action::Merge(action) => self.merge_action(action),
            Action::RollBack { whole_file } => self.roll_back(whole_file),
            Action::FollowLink => self.follow_link(true),
            Action::OpenUrlUnderCursor => self.open_url_under_cursor(),
            Action::OpenFileUnderCursor => self.open_file_under_cursor(),
            Action::Diff(action) => self.diff_action(action),
            Action::ToggleProject => self.toggle_project(),
            Action::NextHunk { forward } => self.next_hunk(forward),
            Action::EdgeHunk { last } => self.edge_hunk(last),
            Action::PreviewHunk => self.preview_hunk(),
            Action::FocusWindow(direction) => {
                let is_moved = self.editor.focus_window(direction);
                if !is_moved && direction == Direction::Left && self.is_project_shown {
                    self.focus = Focus::Project;
                }
            }
            Action::FocusEditor => self.focus = Focus::Editor,
            Action::RepeatChange { count } => {
                self.is_repeatable = false;
                self.repeat_change(count);
            }
            Action::Undo | Action::Redo => {
                self.is_repeatable = false;
                self.editor.apply(&action);
            }
            Action::ToggleWhitespace => {
                self.toggle_view(action, Setting::Whitespace, Editor::shows_whitespace);
            }
            Action::ToggleRelativeNumbers => {
                self.toggle_view(action, Setting::RelativeNumbers, Editor::relative_numbers);
            }
            Action::ToggleAutoPairs => {
                self.toggle_view(action, Setting::AutoPairs, Editor::auto_pairs);
            }
            action => {
                if matches!(
                    action,
                    Action::OperateTextObject {
                        object: TextObject::Hunk,
                        ..
                    } | Action::SelectTextObject {
                        object: TextObject::Hunk,
                        ..
                    }
                ) {
                    self.hand_changed_lines();
                }
                self.editor.apply(&action);
            }
        }
    }

    /// Whether a drag in the text is going on; it keeps selecting even outside the text.
    pub fn is_selecting_text(&self) -> bool {
        self.drag_anchor.is_some()
    }

    /// Whether a drag of the Project tool window's edge is going on; it follows the mouse
    /// anywhere.
    pub fn is_resizing_tree(&self) -> bool {
        self.is_resizing_tree
    }

    /// The window whose edge is being dragged, and whether it is its left edge.
    pub fn resizing_window(&self) -> Option<(WindowId, bool)> {
        self.resizing_window
    }

    /// The Git panel's divider being dragged, if any.
    pub fn resizing_git(&self) -> Option<crate::git_panel::Divider> {
        self.resizing_git
    }

    /// A mouse event over `target`; `text_height` is how many lines of text are shown.
    pub fn handle_mouse(
        &mut self,
        kind: MouseKind,
        target: MouseTarget,
        now: Instant,
        text_height: usize,
    ) {
        self.mouse(kind, target, now, text_height);
        self.note_recent_file();
        self.follow_current_file();
    }

    fn mouse(&mut self, kind: MouseKind, target: MouseTarget, now: Instant, text_height: usize) {
        if self.editor.mode() == Mode::Command {
            return;
        }
        // the second press of a double click: the same place, pressed again in time
        let is_double_click = kind == MouseKind::Press
            && self
                .last_press
                .is_some_and(|(at, last)| last == target && now - at < DOUBLE_CLICK);
        // the leader's guide: a click on a key types it; a click anywhere else drops the keys
        if let Some(guide) = self.which_key(now).filter(|_| kind == MouseKind::Press) {
            match target {
                MouseTarget::WhichKey(index) => {
                    if let Some(item) = guide.items.get(index) {
                        self.handle_key(item.key);
                    }
                    return;
                }
                _ => self.dispatcher.cancel(),
            }
        }
        // the keys along the bottom of the diff, the merge window and the Conflicts dialog
        let has_keys = self.diff_view.is_some() || self.popup.is_some();
        if has_keys && let (MouseKind::Press, MouseTarget::Key(key)) = (kind, target) {
            self.handle_key(key);
            return;
        }
        // the merge window covers the Conflicts dialog, which is still open
        if let Some(view) = &mut self.merge_view {
            if let Some(rows) = wheel_rows(kind) {
                view.scroll_by(rows);
            }
            return;
        }
        if self.popup.is_some() {
            self.popup_mouse(kind, target, now);
            return;
        }
        // a press on one of the Git panel's dividers grabs it; the drag that follows moves it,
        // wherever the mouse goes
        if kind == MouseKind::Press
            && let MouseTarget::GitEdge { divider, .. } = target
        {
            self.dispatcher.cancel();
            self.resizing_git = Some(divider);
            return;
        }
        if self.resizing_git.is_some() {
            match (kind, target) {
                (
                    MouseKind::Drag,
                    MouseTarget::GitEdge {
                        divider: grabbed,
                        at,
                    },
                ) if Some(grabbed) == self.resizing_git => {
                    if let Some(panel) = &mut self.git_panel {
                        panel.drag_divider(grabbed, at);
                    }
                }
                (MouseKind::Release, _) => self.resizing_git = None,
                _ => {}
            }
            return;
        }

        // a click on a line of the Git panel: that pane takes focus and the line under the
        // mouse is selected; a double click opens a file's diff, else what can be done with it
        if kind == MouseKind::Press
            && let MouseTarget::GitRow { pane, line } = target
        {
            self.dispatcher.cancel();
            if let Some(panel) = &mut self.git_panel {
                panel.click(pane, line);
            }
            if is_double_click {
                self.git_action(match pane {
                    Pane::Branches | Pane::Log => GitAction::Actions,
                    Pane::Files | Pane::Diff => GitAction::Open,
                });
            }
            // a double click ends the run, so a third press starts over
            self.last_press = (!is_double_click).then_some((now, target));
            return;
        }
        if self.focus == Focus::Git
            && let (MouseKind::Press, MouseTarget::Key(key)) = (kind, target)
        {
            self.handle_key(key);
            return;
        }
        if let Some(view) = &mut self.diff_view {
            if let Some(rows) = wheel_rows(kind) {
                view.scroll_by(rows);
            }
            return;
        }
        if self.is_commit_shown {
            self.commit_mouse(kind, target, now);
            return;
        }
        if let Some(panel) = &mut self.git_panel {
            if let Some(rows) = wheel_rows(kind) {
                match target {
                    MouseTarget::GitRow { pane, .. } => panel.move_in(pane, rows),
                    _ => panel.move_by(rows),
                }
            }
            return;
        }
        match (kind, target) {
            (MouseKind::Press, MouseTarget::Text(window, pos)) => {
                self.dispatcher.cancel();
                self.focus = Focus::Editor;
                self.editor.focus_window_id(window);
                if is_double_click {
                    self.editor.select_word_at(pos);
                } else {
                    self.editor.click(pos);
                    self.drag_anchor = Some(pos);
                }
            }
            (MouseKind::Drag, MouseTarget::Text(_, pos)) => {
                if let Some(anchor) = self.drag_anchor {
                    self.editor.select_to(anchor, pos);
                }
            }
            (MouseKind::ScrollUp, MouseTarget::Text(window, _)) => {
                self.editor.focus_window_id(window);
                self.editor.scroll_by(-SCROLL_LINES, text_height)
            }
            (MouseKind::ScrollDown, MouseTarget::Text(window, _)) => {
                self.editor.focus_window_id(window);
                self.editor.scroll_by(SCROLL_LINES, text_height)
            }
            (MouseKind::Press, MouseTarget::Tab(window, index)) => {
                self.dispatcher.cancel();
                self.editor.activate(window, index);
                self.focus = Focus::Editor;
            }
            (MouseKind::Press, MouseTarget::TreeEdge(_)) => {
                self.dispatcher.cancel();
                self.is_resizing_tree = true;
            }
            (MouseKind::Drag, MouseTarget::TreeEdge(column)) if self.is_resizing_tree => {
                if let Some(tree) = &mut self.project {
                    // the edge is the tool window's last column
                    tree.set_width(column + 1);
                }
            }
            (
                MouseKind::Press,
                MouseTarget::WindowEdge {
                    window, vertical, ..
                },
            ) => {
                self.dispatcher.cancel();
                self.resizing_window = Some((window, vertical));
            }
            (
                MouseKind::Drag,
                MouseTarget::WindowEdge {
                    window,
                    vertical,
                    at,
                },
            ) if self.resizing_window == Some((window, vertical)) => {
                self.editor.drag_window_edge(window, vertical, at);
            }
            (MouseKind::Press, MouseTarget::Annotation(window, line)) => {
                self.dispatcher.cancel();
                self.show_annotated_commit(window, line);
            }
            (MouseKind::Press, MouseTarget::Branch) => {
                self.dispatcher.cancel();
                self.open_branches();
            }
            (MouseKind::Press, MouseTarget::TreeRow(row)) => {
                self.dispatcher.cancel();
                if let Some(tree) = self.project_mut() {
                    tree.select(row);
                    self.focus = Focus::Project;
                }
                if is_double_click {
                    self.project_action(ProjectAction::Toggle);
                }
            }
            (MouseKind::ScrollUp, MouseTarget::TreeRow(_)) => {
                self.move_tree_selection(-SCROLL_LINES)
            }
            (MouseKind::ScrollDown, MouseTarget::TreeRow(_)) => {
                self.move_tree_selection(SCROLL_LINES)
            }
            _ => {}
        }
        // a click (not a drag) on a link in a Markdown preview follows it
        if kind == MouseKind::Release
            && let MouseTarget::Text(_, pos) = target
            && self.drag_anchor == Some(pos)
            && self.editor.is_previewing()
        {
            self.follow_link(false);
        }
        if kind == MouseKind::Release {
            self.drag_anchor = None;
            self.is_resizing_tree = false;
            self.resizing_window = None;
            self.resizing_git = None;
        }
        if kind == MouseKind::Press {
            // a double click ends the run, so a third press starts over
            self.last_press = (!is_double_click).then_some((now, target));
        }
    }

    /// In the Commit dialog: a click selects a file (and leaves the message), one on its
    /// checkbox ticks it, a double click shows its diff, the wheel moves through the files.
    /// A click outside the dialog closes it, as the other popups do.
    fn commit_mouse(&mut self, kind: MouseKind, target: MouseTarget, now: Instant) {
        let is_double_click = kind == MouseKind::Press
            && self
                .last_press
                .is_some_and(|(at, last)| last == target && now - at < DOUBLE_CLICK);
        match (kind, target) {
            (MouseKind::Press, MouseTarget::CommitFile { row, on_tick }) => {
                self.commit.select(row);
                self.commit_action(CommitAction::Focus(CommitPane::Files));
                if on_tick {
                    self.commit_action(CommitAction::Toggle);
                } else if is_double_click {
                    self.commit_action(CommitAction::ShowDiff);
                }
            }
            (MouseKind::Press, MouseTarget::CommitDiffLine { line, on_tick }) => {
                self.commit.focus(CommitPane::Diff);
                if on_tick {
                    self.commit.toggle_line_at(line);
                } else {
                    self.commit.diff.select_line(line);
                }
            }
            (MouseKind::Press, MouseTarget::CommitMessage) => {
                self.commit.focus(CommitPane::Message)
            }
            (MouseKind::Press, MouseTarget::Key(key)) => self.handle_key(key),
            (MouseKind::ScrollUp | MouseKind::ScrollDown, MouseTarget::CommitDiffLine { .. }) => {
                self.commit.scroll_preview(wheel_rows(kind).unwrap_or(0))
            }
            (MouseKind::Press, MouseTarget::Nothing) => self.close_commit(),
            (MouseKind::ScrollUp | MouseKind::ScrollDown, MouseTarget::CommitFile { .. }) => {
                self.commit.move_by(wheel_rows(kind).unwrap_or(0));
                self.refresh_commit_preview();
            }
            _ => {}
        }
        if kind == MouseKind::Press {
            self.last_press = (!is_double_click).then_some((now, target));
        }
    }

    /// Inside the popup: a click selects, a double click opens, the wheel scrolls. A click
    /// anywhere else closes it.
    fn popup_mouse(&mut self, kind: MouseKind, target: MouseTarget, now: Instant) {
        let is_double_click = kind == MouseKind::Press
            && self
                .last_press
                .is_some_and(|(at, last)| last == target && now - at < DOUBLE_CLICK);
        // a click elsewhere takes a question back
        if kind == MouseKind::Press && self.answer_popup_question(Key::plain(KeyCode::Esc)) {
            return;
        }
        let Some(popup) = &mut self.popup else {
            return;
        };
        match (kind, target) {
            (MouseKind::Press, MouseTarget::PopupRow(row)) => {
                popup.select(row);
                if is_double_click {
                    self.popup_action(PopupAction::Open);
                }
            }
            (MouseKind::Press, _) => self.popup_action(PopupAction::Close),
            (MouseKind::ScrollUp, MouseTarget::PopupRow(_)) => popup.move_by(-SCROLL_LINES),
            (MouseKind::ScrollDown, MouseTarget::PopupRow(_)) => popup.move_by(SCROLL_LINES),
            _ => {}
        }
        if kind == MouseKind::Press {
            self.last_press = (!is_double_click).then_some((now, target));
        }
        self.preview_theme();
    }

    /// The folder searches look in: the Project tool window's, or else where yked started.
    fn project_root(&self) -> PathBuf {
        let here = || {
            Path::new(".")
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from("."))
        };
        self.project
            .as_ref()
            .map_or_else(here, |tree| tree.root().to_path_buf())
    }

    /// What searches leave out: as the Project tool window shows (`H`, `I`).
    fn file_filter(&self) -> FileFilter {
        self.project
            .as_ref()
            .map_or_else(FileFilter::default, ProjectTree::filter)
    }

    /// An editor view toggle (`<Space>uW`, `<Space>uL`, `<Space>up`): the editor flips it,
    /// the project's settings keep it.
    fn toggle_view(&mut self, action: Action, setting: Setting, is_on: fn(&Editor) -> bool) {
        self.editor.apply(&action);
        self.settings.set(setting, is_on(&self.editor));
    }

    /// The tree's `H` / `I` filter, kept in the project's settings.
    fn remember_tree_filter(&mut self) {
        let Some(tree) = self.project.as_ref() else {
            return;
        };
        let filter = tree.filter();
        self.settings.set(Setting::ShowsHidden, filter.shows_hidden);
        self.settings
            .set(Setting::ShowsIgnored, filter.shows_ignored);
    }

    /// `<Space>us` / `:settings`: the panel of the project's toggles.
    fn open_settings(&mut self) {
        self.open_popup(Popup::Settings(SettingsPanel::new(&self.settings)));
    }

    /// The theme's row's `<CR>`: every theme as a list to take from.
    fn open_theme_picker(&mut self) {
        self.open_popup(Popup::Theme(ThemePicker::new(self.settings.theme())));
    }

    /// Back to where the picker was opened from: the settings panel, or what is behind it.
    fn leave_theme_picker(&mut self, is_from_settings: bool) {
        if is_from_settings {
            self.open_settings();
        } else {
            self.close_popup();
        }
    }

    /// `Ctrl+P` / `<Space>sC`: the command palette, with what can run now.
    fn open_palette(&mut self) {
        let keymap = self.dispatcher.keymap();
        let items = palette::ENTRIES
            .iter()
            .filter(|entry| self.has(entry.needs))
            .map(|entry| {
                let action = entry.action();
                let keys = action.and_then(|action| keymap.keys_for(Mode::Normal, &action));
                palette::Item {
                    entry,
                    keys: keys.map_or(entry.elsewhere.to_string(), Key::sequence_notation),
                    is_on: self.entry_state(entry),
                }
            })
            .collect();
        let palette = Palette::new(items, self.palette_history.entries());
        self.open_popup(Popup::Palette(palette));
    }

    fn has(&self, needs: Needs) -> bool {
        let has_file = self.editor.buffer().path().is_some();
        match needs {
            Needs::Nothing => true,
            Needs::Project => self.project.is_some(),
            Needs::File => has_file,
            Needs::Preview => self.editor.preview_state().is_some(),
            Needs::Repository => self.git_root().is_some(),
            Needs::FileInRepository => has_file && self.git_root().is_some(),
            Needs::Search => self.last_search.is_some(),
        }
    }

    /// Whether a toggle of the palette is on; none for the other entries.
    fn entry_state(&self, entry: &palette::Entry) -> Option<bool> {
        let Run::Flip(toggle) = entry.run else {
            return None;
        };
        Some(match toggle {
            Toggle::Setting(setting) => self.settings.get(setting),
            Toggle::Tree => self.is_project_shown,
            Toggle::Preview => self.editor.preview_state() == Some(true),
            Toggle::Blame => self.editor.buffer().path().is_some_and(|path| {
                let mut reads = self.blame_reads.iter();
                self.annotations.contains_key(path)
                    || reads
                        .any(|read| read.path == path && matches!(read.purpose, BlameFor::Column))
            }),
        })
    }

    /// Runs an entry of the palette. A toggle leaves it open, to flip another.
    fn run_entry(&mut self, entry: &'static palette::Entry) {
        // `.` never repeats what was picked in a list
        self.is_repeatable = false;
        self.palette_history.add(entry.name);
        if let Run::Flip(toggle) = entry.run {
            self.flip(toggle);
            if let Some(Popup::Palette(mut palette)) = self.popup.take() {
                palette.set_states(|entry| self.entry_state(entry));
                self.popup = Some(Popup::Palette(palette));
            }
            return;
        }
        self.close_popup();
        // the selection is what this one searches for
        let takes_selection = matches!(entry.run, Run::Do(Action::SearchWordInFiles));
        if self.editor.mode() != Mode::Normal && !takes_selection {
            self.editor.apply(&Action::SetMode(Mode::Normal));
        }
        match &entry.run {
            Run::Do(action) => {
                // what changes the tabs or windows goes on there, also from the tree
                if matches!(
                    action,
                    Action::Command(_)
                        | Action::CloseOtherTabs
                        | Action::SplitWindow { .. }
                        | Action::OnlyWindow
                        | Action::EqualizeWindows
                        | Action::Fold(_)
                ) {
                    self.focus = Focus::Editor;
                }
                self.perform(action.clone());
            }
            Run::NewBranch => self.open_branches_as(|mut branches| {
                branches.opened_over_a_list();
                let current = branches.current().to_string();
                branches.name_branch(&current);
                branches
            }),
            Run::Merge => self.open_branches_as(Branches::for_merge),
            Run::Rebase => self.open_branches_as(Branches::for_rebase),
            Run::UndoCommit => {
                let Some(root) = self.git_root() else {
                    return;
                };
                match git::head(root) {
                    Ok(hash) => self.run_branch_request(Request::UndoCommit { hash }),
                    Err(error) => self.editor.show_message(format!("Undo: {error}")),
                }
            }
            Run::ChooseTheme => {
                let mut picker = ThemePicker::new(self.settings.theme());
                picker.is_from_settings = false;
                self.open_popup(Popup::Theme(picker));
            }
            Run::Flip(_) => unreachable!("flipped above"),
        }
    }

    /// Flips a toggle of the palette, which stays open and keeps the keys.
    fn flip(&mut self, toggle: Toggle) {
        match toggle {
            Toggle::Setting(setting) => self.toggle_setting(setting),
            Toggle::Tree if self.is_project_shown => {
                self.is_project_shown = false;
                if self.focus_before_popup == Focus::Project {
                    self.focus_before_popup = Focus::Editor;
                }
            }
            Toggle::Tree => {
                self.show_project();
                self.focus = Focus::Popup;
            }
            Toggle::Preview => self.perform(Action::TogglePreview),
            Toggle::Blame => self.perform(Action::Blame {
                is_whole_file: true,
            }),
        }
    }

    /// Flips one setting from the panel: the editor or the tree takes it, the project keeps it.
    fn toggle_setting(&mut self, setting: Setting) {
        match setting {
            Setting::RelativeNumbers => self.toggle_view(
                Action::ToggleRelativeNumbers,
                setting,
                Editor::relative_numbers,
            ),
            Setting::Whitespace => {
                self.toggle_view(Action::ToggleWhitespace, setting, Editor::shows_whitespace)
            }
            Setting::AutoPairs => {
                self.toggle_view(Action::ToggleAutoPairs, setting, Editor::auto_pairs)
            }
            Setting::ShowsHidden | Setting::ShowsIgnored => {
                let is_hidden = setting == Setting::ShowsHidden;
                if let Some(tree) = self.project.as_mut() {
                    let message = toggle_filter(tree, is_hidden);
                    self.editor.show_message(message);
                }
                self.remember_tree_filter();
            }
        }
        if let Some(Popup::Settings(panel)) = &mut self.popup {
            panel.refresh(&self.settings);
        }
    }

    fn open_popup(&mut self, popup: Popup) {
        self.popup = Some(popup);
        if self.focus != Focus::Popup {
            self.focus_before_popup = self.focus;
        }
        self.focus = Focus::Popup;
    }

    fn popup_action(&mut self, action: PopupAction) {
        if let Some(Popup::File(dialog)) = &self.popup {
            let is_paste = matches!(dialog, FileDialog::Paste { .. });
            match action {
                PopupAction::Open => {
                    // a name already taken keeps the dialog open, to type another
                    if let Some(request) = dialog.open()
                        && self.run_file_request(&request)
                    {
                        self.close_popup();
                        // pasted once: the item is not waiting anymore
                        if is_paste && let Some(tree) = self.project_mut() {
                            tree.set_clipboard(None);
                        }
                    }
                    return;
                }
                PopupAction::Close => {
                    self.close_popup();
                    // cancelling ends the paste too: the item is not waiting anymore
                    if is_paste && let Some(tree) = self.project_mut() {
                        tree.set_clipboard(None);
                    }
                    return;
                }
                _ => {}
            }
        }
        if let Some(Popup::Conflicts(conflicts)) = &self.popup {
            match action {
                PopupAction::Open => {
                    if let Some(file) = conflicts.selected_file().map(Path::to_path_buf) {
                        self.open_merge(&file);
                    }
                    return;
                }
                PopupAction::Close => {
                    self.close_popup();
                    return;
                }
                _ => {}
            }
        }
        if let (Some(Popup::Commands(picker)), PopupAction::Open | PopupAction::NextTab) =
            (&self.popup, action)
        {
            let Some(command) = picker.chosen().map(str::to_string) else {
                return;
            };
            self.close_popup();
            // as if typed, so the commands the session runs (`:help`) work too
            self.editor.apply(&Action::SetMode(Mode::Command));
            self.editor.apply(&Action::Paste(command));
            if action == PopupAction::Open {
                self.handle_key(Key::plain(KeyCode::Enter));
            }
            return;
        }
        if let (Some(Popup::Palette(palette)), PopupAction::Open) = (&mut self.popup, action) {
            if let Some(entry) = palette.chosen() {
                if entry.asks.is_some() {
                    palette.is_asking = true;
                } else {
                    self.run_entry(entry);
                }
            }
            return;
        }
        if let (Some(Popup::Settings(panel)), PopupAction::Open) = (&self.popup, action) {
            match panel.selected() {
                Some(setting) => self.toggle_setting(setting),
                // the theme's row opens the picker of every theme
                None => self.open_theme_picker(),
            }
            return;
        }
        if let (Some(Popup::Theme(picker)), PopupAction::Open) = (&self.popup, action) {
            let is_from_settings = picker.is_from_settings;
            if let Some(chosen) = picker.chosen() {
                self.settings.set_theme(chosen.name);
                theme::set(chosen);
            }
            self.leave_theme_picker(is_from_settings);
            return;
        }
        if let (Some(Popup::Blame(_)), PopupAction::Open) = (&self.popup, action) {
            self.open_blamed();
            return;
        }
        if let (Some(Popup::Theme(picker)), PopupAction::Close) = (&self.popup, action) {
            let is_from_settings = picker.is_from_settings;
            theme::set(self.kept_theme());
            self.leave_theme_picker(is_from_settings);
            return;
        }
        if let Some(Popup::Branches(branches)) = &mut self.popup {
            match action {
                PopupAction::Open => {
                    if let Some(request) = branches.open() {
                        self.run_branch_request(request);
                    }
                    return;
                }
                PopupAction::Close => {
                    if branches.back() {
                        self.close_popup();
                    }
                    return;
                }
                _ => {}
            }
        }
        let Some(popup) = &mut self.popup else {
            return;
        };
        match action {
            PopupAction::Down => popup.move_by(1),
            PopupAction::Up => popup.move_by(-1),
            PopupAction::Backspace => popup.backspace(),
            PopupAction::DeleteWord => popup.delete_word(),
            PopupAction::Clear => popup.clear(),
            PopupAction::MoveCursor { chars } => popup.move_cursor(chars),
            PopupAction::ToggleMatchCase => popup.toggle(|options| options.match_case ^= true),
            PopupAction::ToggleWholeWords => popup.toggle(|options| options.whole_words ^= true),
            PopupAction::ToggleRegex => popup.toggle(|options| options.regex ^= true),
            PopupAction::ToggleDirectory => popup.toggle_directory(),
            PopupAction::NextTab => popup.next_tab_or_field(),
            PopupAction::ReplaceSelected => self.replace(false),
            PopupAction::ReplaceAll => {
                if let Popup::Replace(find) = popup {
                    find.is_confirming = !find.matches().is_empty();
                }
            }
            PopupAction::Close => self.close_popup(),
            PopupAction::Open => {
                let Some((path, at)) = popup.selection() else {
                    return;
                };
                self.close_popup();
                self.editor.open_file(&path);
                if let Some(at) = at {
                    self.editor.go_to(at);
                }
                self.focus = Focus::Editor;
            }
        }
    }

    /// Replace in Files: the selected match, or every match. Files open in a tab change there
    /// (one undo step, unsaved); others are rewritten on disk. Then the search runs again.
    fn replace(&mut self, all: bool) {
        let Some(Popup::Replace(find)) = &mut self.popup else {
            return;
        };
        if find.replacement().is_none() {
            return;
        }
        let targets: Vec<_> = if all {
            find.matches().to_vec()
        } else {
            find.selected_match().cloned().into_iter().collect()
        };
        // which lines of which files, and on each, every match or just one
        let mut by_file: BTreeMap<PathBuf, BTreeMap<usize, Option<usize>>> = BTreeMap::new();
        for found in &targets {
            let only_at = (!all).then_some(found.start);
            by_file
                .entry(found.path.clone())
                .or_default()
                .insert(found.line, only_at);
        }
        // the search read files without unsaved changes from the disk: their tabs must have
        // the same text
        self.editor.reload_changed_files();
        let (mut count, mut files, mut failures) = (0, 0, Vec::new());
        for (path, lines) in by_file {
            let current: Vec<String> = match self.editor.open_document(&path) {
                Some(doc) => lines
                    .keys()
                    .map(|&line| {
                        let buffer = doc.buffer();
                        // a line that went since the search has no match any more
                        if line < buffer.line_count() {
                            buffer.line(line).to_string()
                        } else {
                            String::new()
                        }
                    })
                    .collect(),
                None => match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        let all_lines: Vec<&str> = text.lines().collect();
                        lines
                            .keys()
                            .map(|&line| all_lines.get(line).copied().unwrap_or("").to_string())
                            .collect()
                    }
                    Err(error) => {
                        failures.push(format!("{}: {error}", path.display()));
                        continue;
                    }
                },
            };
            let changes: Vec<(usize, String)> = lines
                .iter()
                .zip(current.iter())
                .filter_map(|((&line, &only_at), text)| {
                    find.replace_line(text, only_at).map(|new| (line, new))
                })
                .collect();
            if changes.is_empty() {
                continue;
            }
            if !self.editor.replace_lines(&path, &changes)
                && let Err(error) = find_in_files::rewrite_lines(&path, &changes)
            {
                failures.push(format!("{}: {error}", path.display()));
                continue;
            }
            files += 1;
            let is_changed = |line| changes.iter().any(|(changed, _)| *changed == line);
            count += targets
                .iter()
                .filter(|found| found.path == path && is_changed(found.line))
                .count();
        }
        self.editor.show_message(if failures.is_empty() {
            format!(
                "Replaced {} in {}",
                counted(count, "occurrence"),
                counted(files, "file")
            )
        } else {
            format!("Replace failed: {}", failures.join(", "))
        });
        find.set_open_texts(self.editor.unsaved_texts());
        find.refresh();
    }

    /// Search Everywhere on its Files tab, knowing what open files hold; `Ctrl+D` limits its
    /// Text tab to `directory`.
    fn everywhere(&self, directory: Option<PathBuf>) -> Everywhere {
        let mut everywhere = Everywhere::new(&self.project_root(), directory, self.file_filter());
        everywhere.text.set_open_texts(self.editor.unsaved_texts());
        everywhere.files.set_open_texts(self.editor.unsaved_texts());
        let current = self.noted.as_deref().map(canonical);
        let recent = self.recent.files().iter().map(PathBuf::as_path);
        let recent = recent.filter(|path| Some(*path) != current.as_deref());
        everywhere.files.set_recent(recent);
        everywhere
    }

    /// `<Space>/`: Search Everywhere on its Text tab, searching for `query`.
    fn open_text_search(&mut self, query: &str) {
        let mut everywhere = self.everywhere(self.active_folder());
        everywhere.tab = EverywhereTab::Text;
        everywhere.text.set_query(query);
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// Replace in Files; it searches what open files hold.
    fn open_replace_in_files(&mut self) {
        let mut find = FindInFiles::open_replace(
            &self.project_root(),
            self.active_folder(),
            self.file_filter(),
        );
        find.set_open_texts(self.editor.unsaved_texts());
        self.open_popup(Popup::Replace(Box::new(find)));
    }

    /// `<Space>sw`: the text search for the word under the cursor, or the selection's first line
    /// in Visual mode.
    fn search_word_in_files(&mut self) {
        let selected = self.editor.selection().and_then(|range| match range {
            Range::Chars { start, end } => {
                let text = self.editor.buffer().text_between(start, end);
                text.lines().next().map(str::to_string)
            }
            Range::Lines { first, .. } => Some(self.editor.buffer().line(first).to_string()),
            Range::Block { .. } => None,
        });
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let word = selected
            .or_else(|| self.editor.page_selection())
            .or_else(|| self.editor.text_under_cursor(is_word));
        let Some(word) = word.map(|word| word.trim_end_matches('\n').to_string()) else {
            self.editor
                .show_message("E348: No string under cursor".to_string());
            return;
        };
        self.editor.apply(&Action::SetMode(Mode::Normal));
        self.open_text_search(&word);
    }

    /// `<Space>sb`: the text search over the current file; `Ctrl+D` widens it to the project.
    fn search_file_lines(&mut self) {
        let Some(path) = self.editor.buffer().path().map(canonical) else {
            self.editor
                .show_message("The file has no name yet".to_string());
            return;
        };
        let mut everywhere = self.everywhere(Some(path));
        everywhere.tab = EverywhereTab::Text;
        everywhere.text.toggle_directory();
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// `<Space>sR`: the last search popup again, searching anew.
    fn resume_search(&mut self) {
        let Some(mut popup) = self.last_search.take() else {
            self.editor.show_message("No search to resume".to_string());
            return;
        };
        if let Some(find) = popup.text_search_mut() {
            find.set_open_texts(self.editor.unsaved_texts());
            find.refresh();
        }
        self.open_popup(popup);
    }

    /// The active file's folder, for the text search's Directory scope.
    fn active_folder(&self) -> Option<PathBuf> {
        let path = self.editor.buffer().path()?;
        let folder = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())?;
        Some(
            folder
                .canonicalize()
                .unwrap_or_else(|_| folder.to_path_buf()),
        )
    }

    /// Creates, renames or deletes a file or folder from the Project tool window; open tabs
    /// of a moved file follow it, those of a deleted one close. The tree shows what is new.
    /// Returns whether it worked; if not, the message line says why.
    fn run_file_request(&mut self, request: &FileRequest) -> bool {
        let root = self.project_root();
        // the open files it moves or deletes, found while they are still there
        let affected = match request {
            FileRequest::Rename { from: path, .. } | FileRequest::Delete(path) => {
                self.editor.open_files_under(path)
            }
            FileRequest::Create { .. } | FileRequest::Copy { .. } => Vec::new(),
            FileRequest::RollBack { change, .. } => {
                // git works on files: the file's unsaved edits are saved first, then rolled
                // back too
                self.editor.save_file(&change.path, true);
                Vec::new()
            }
        };
        // a typed name can climb out (`../../x`) or be absolute: it must land in the project
        let target = match request {
            FileRequest::Create { path, .. }
            | FileRequest::Rename { to: path, .. }
            | FileRequest::Copy { to: path, .. } => Some(path),
            FileRequest::Delete(_) | FileRequest::RollBack { .. } => None,
        };
        if let Some(target) = target.filter(|target| !is_inside(&root, target)) {
            let name = target.display();
            self.editor
                .show_message(format!("project: {name} is outside the project"));
            return false;
        }
        if let Err(error) = request.run() {
            self.editor.show_message(format!("project: {error}"));
            return false;
        }
        let name = |path: &Path| relative_name(&root, path);
        let (message, selected) = match request {
            FileRequest::Create { path, is_folder } => {
                let slash = if *is_folder { "/" } else { "" };
                (format!("Created {}{slash}", name(path)), Some(path))
            }
            FileRequest::Rename { from, to } => {
                for (opened, full) in &affected {
                    let inside = full.strip_prefix(from).unwrap_or(Path::new(""));
                    let moved = if inside.as_os_str().is_empty() {
                        to.clone()
                    } else {
                        to.join(inside)
                    };
                    self.editor.rename_open_file(opened, &moved);
                }
                (format!("Renamed {} to {}", name(from), name(to)), Some(to))
            }
            FileRequest::Copy { from, to } => {
                (format!("Copied {} to {}", name(from), name(to)), Some(to))
            }
            FileRequest::Delete(path) => {
                for (opened, _) in &affected {
                    self.editor.close_open_file(opened);
                }
                (format!("Deleted {}", name(path)), None)
            }
            FileRequest::RollBack { root, change } => {
                self.editor.reload_changed_files();
                if let Ok(status) = git::status(root) {
                    self.commit.update(root, &status);
                }
                self.commit.refresh_preview(root, true);
                self.commit.count_in_background();
                (format!("Rolled back {}", name(&change.path)), None)
            }
        };
        if let Some(tree) = &mut self.project {
            // the watcher would catch up too, but the new name is to be selected now
            let _ = tree.reload();
            if let Some(path) = selected {
                tree.reveal(path);
            }
        }
        self.editor.show_message(message);
        true
    }

    fn close_popup(&mut self) {
        // Search Everywhere and Replace in Files are kept for `<Space>sR`
        if let Some(popup @ (Popup::Everywhere(_) | Popup::Replace(_))) = self.popup.take() {
            self.last_search = Some(popup);
        }
        self.focus = self.focus_before_popup;
    }

    fn move_tree_selection(&mut self, rows: isize) {
        if let Some(tree) = self.project_mut() {
            tree.move_by(rows);
        }
    }

    /// Shown and focused if it wasn't; hidden if it had focus; focused if it was only shown.
    /// `<Space>gc`: opens the Commit dialog over everything, or closes it.
    fn toggle_commit(&mut self) {
        if self.is_commit_shown {
            self.close_commit();
            return;
        }
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Commit: not in a git repository".to_string());
            return;
        };
        // read now: the last status read can be from before a merge or checkout just done
        let fresh = git::status(&root).ok();
        let Some(status) = fresh
            .as_ref()
            .or(self.git.as_ref().and_then(GitWatch::status))
        else {
            return;
        };
        self.commit.update(&root, status);
        self.commit.refresh_preview(&root, true);
        self.commit.count_in_background();
        self.commit.focus(CommitPane::Files);
        self.is_commit_shown = true;
        self.focus_before_popup = self.focus;
        self.focus = Focus::Commit;
    }

    /// Closes the Commit dialog (keeping its ticks and message); focus goes back.
    fn close_commit(&mut self) {
        self.is_commit_shown = false;
        self.focus = self.focus_before_popup;
    }

    fn commit_action(&mut self, action: CommitAction) {
        self.carry_out_commit_action(action);
        self.refresh_commit_preview();
    }

    /// The Commit dialog's diff follows its selection.
    fn refresh_commit_preview(&mut self) {
        if let Some(git) = self.git.as_ref().filter(|_| self.is_commit_shown) {
            self.commit.refresh_preview(git.root(), false);
        }
    }

    fn carry_out_commit_action(&mut self, action: CommitAction) {
        let panel = &mut self.commit;
        match action {
            CommitAction::Down => panel.move_in_pane(true),
            CommitAction::Up => panel.move_in_pane(false),
            CommitAction::Toggle => panel.toggle(),
            CommitAction::ToggleGroup => panel.toggle_group(),
            CommitAction::NextPane => panel.next_pane(),
            CommitAction::Focus(pane) => panel.focus(pane),
            CommitAction::ToggleByLine => panel.toggle_by_line(),
            CommitAction::Back => panel.back(),
            CommitAction::CloseOrUp => panel.close_or_up(),
            CommitAction::Open => {
                if panel.is_folder_selected() {
                    panel.toggle_folder();
                    return;
                }
                let Some(path) = panel.selected_change().map(|change| change.path.clone()) else {
                    return;
                };
                if path.is_file() {
                    self.editor.open_file(&path);
                    self.close_commit();
                    self.focus = Focus::Editor;
                }
            }
            CommitAction::ToggleAmend => {
                let root = self.git.as_ref().map(|git| git.root().to_path_buf());
                panel.toggle_amend(|| git::last_message(&root?));
            }
            CommitAction::RollBack => {
                let (Some(git), Some(change)) = (&self.git, panel.selected_change()) else {
                    return;
                };
                let refusal = match change.status {
                    FileStatus::Untracked => {
                        Some("Roll back: an unversioned file has no commit to go back to")
                    }
                    FileStatus::Conflict => Some("Roll back: resolve the conflicts first"),
                    _ => None,
                };
                match refusal {
                    Some(refusal) => self.editor.show_message(refusal.to_string()),
                    None => {
                        let dialog = FileDialog::roll_back(change, git.root());
                        self.open_popup(Popup::File(dialog));
                    }
                }
            }
            CommitAction::Commit => self.start_commit(false),
            CommitAction::CommitAndPush => self.start_commit(true),
            CommitAction::Close => self.close_commit(),
            CommitAction::ShowDiff => {
                if panel.is_folder_selected() {
                    panel.toggle_folder();
                    return;
                }
                let (Some(git), Some(change)) = (&self.git, panel.selected_change()) else {
                    return;
                };
                let root = git.root();
                match git::change_texts(root, change) {
                    Ok((base, current)) => {
                        let title = relative_name(root, &change.path);
                        let right = Right::WorkingTree;
                        let view = DiffView::new(&change.path, title, right, &base, &current);
                        self.open_diff(view);
                    }
                    Err(reason) => self.editor.show_message(format!("Diff: {reason}")),
                }
            }
            CommitAction::ScrollPreview { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                panel.scroll_preview(if down { half_page } else { -half_page });
            }
        }
    }

    /// The file being edited against the last commit: its full path, its title and its
    /// text at HEAD (empty when not committed yet). None, with the reason shown, otherwise.
    fn edited_file_at_head(&mut self, what: &str) -> Option<(PathBuf, String, String)> {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message(format!("{what}: not in a git repository"));
            return None;
        };
        let Some(path) = self
            .editor
            .buffer()
            .path()
            .and_then(|path| path.canonicalize().ok())
        else {
            self.editor
                .show_message(format!("{what}: the file isn't saved yet"));
            return None;
        };
        let Ok(relative) = path.strip_prefix(&root) else {
            self.editor
                .show_message(format!("{what}: the file is outside the repository"));
            return None;
        };
        let spec = format!("HEAD:{}", relative.to_string_lossy());
        let base = git::run(&root, &["show", &spec]).unwrap_or_default();
        let Ok(base) = String::from_utf8(base) else {
            self.editor
                .show_message(format!("{what}: Binary file: no text to compare"));
            return None;
        };
        let title = relative_name(&root, &path);
        Some((path, title, base))
    }

    /// The editor's text as git has files: with its final line break, which it keeps aside.
    fn edited_text(&self) -> String {
        format!("{}\n", self.editor.buffer().text())
    }

    /// `<Space>gd`: the file being edited, unsaved edits and all, against the last commit.
    fn open_file_diff(&mut self) {
        let Some((path, title, base)) = self.edited_file_at_head("Diff") else {
            return;
        };
        let view = DiffView::new(&path, title, Right::Editor, &base, &self.edited_text());
        self.open_diff(view);
    }

    /// `<Space>ghr` / `<Space>ghR`: the change under the cursor, or every change in the file,
    /// goes back to the last commit's text, as one edit that `u` undoes.
    fn roll_back(&mut self, whole_file: bool) {
        let Some((_, _, base)) = self.edited_file_at_head("Roll back") else {
            return;
        };
        let current = self.edited_text();
        let rows = git::side_by_side(&base, &current);
        let blocks = git::change_blocks(&rows);
        let old: Vec<String> = base.lines().map(str::to_string).collect();
        if whole_file {
            if blocks.is_empty() {
                self.editor
                    .show_message("No changes since the last commit".to_string());
                return;
            }
            let line_count = self.editor.buffer().line_count();
            self.editor.replace_line_range(0..line_count, &old);
            return;
        }
        let line = self.editor.cursor().pos.line;
        // a deletion shows on the line before it (or on the first line)
        let under_cursor = blocks.iter().find(|block| {
            block.new.contains(&line)
                || (block.new.is_empty()
                    && (block.new.start == line + 1 || block.new.start == line))
        });
        match under_cursor {
            Some(block) => self
                .editor
                .replace_line_range(block.new.clone(), &old[block.old.clone()]),
            None => self
                .editor
                .show_message("No change at the cursor".to_string()),
        }
    }

    fn open_diff(&mut self, view: DiffView) {
        self.diff_view = Some(view);
        self.focus_before_diff = self.focus;
        self.focus = Focus::Diff;
    }

    fn diff_action(&mut self, action: DiffAction) {
        let Some(view) = &mut self.diff_view else {
            return;
        };
        match action {
            // the question's answer: x again does it, anything else doesn't
            _ if view.is_asking => {
                view.is_asking = false;
                if action == DiffAction::AskRollBack {
                    self.roll_back_in_diff();
                }
            }
            DiffAction::Next { forward } => {
                if !view.next(forward) {
                    self.editor
                        .show_message("No changes since the last commit".to_string());
                }
            }
            DiffAction::Side { right } => view.sideways.scroll(right),
            DiffAction::ToggleWhole => view.toggle_whole(),
            // on disk there is no undo
            DiffAction::AskRollBack
                if view.right == Right::WorkingTree && view.current_block().is_some() =>
            {
                view.is_asking = true;
            }
            DiffAction::AskRollBack => self.roll_back_in_diff(),
            DiffAction::HalfPage { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                view.scroll_by(if down { half_page } else { -half_page });
            }
            DiffAction::ToEnd { bottom } => view.scroll_to_end(bottom),
            DiffAction::Change { forward } => {
                if !view.jump_to_change(forward) {
                    self.editor
                        .show_message("No changes since the last commit".to_string());
                }
            }
            DiffAction::RollBack => self.roll_back_in_diff(),
            DiffAction::Close => {
                self.diff_view = None;
                self.focus = self.focus_before_diff;
            }
        }
    }

    /// `>>` in the diff viewer: the current change goes back to the last commit's text in the
    /// editor, and the view shows the result.
    fn roll_back_in_diff(&mut self) {
        let Some(view) = &self.diff_view else {
            return;
        };
        if view.right == Right::Commit {
            self.editor
                .show_message("Roll back: this is a commit; history stays as it is".to_string());
            return;
        }
        let Some(block) = view.current_block() else {
            self.editor
                .show_message("Roll back: go to a change first (j)".to_string());
            return;
        };
        if view.right == Right::WorkingTree {
            self.roll_back_on_disk();
            return;
        }
        let lines = view.old_lines(block.old.clone()).to_vec();
        self.editor.replace_line_range(block.new.clone(), &lines);
        let current = self.edited_text();
        if let Some(view) = &mut self.diff_view {
            *view = view.with_current(&current);
        }
    }

    /// `>>` in the diff viewer opened from the Commit dialog: the current change goes back to
    /// the last commit's text in the file on disk; open tabs reload and the view follows.
    fn roll_back_on_disk(&mut self) {
        let Some(view) = &self.diff_view else {
            return;
        };
        let Some(block) = view.current_block().cloned() else {
            return;
        };
        let lines = view.old_lines(block.old.clone()).to_vec();
        let path = view.path.clone();
        // git works on files: the file's unsaved edits are saved first
        self.editor.save_file(&path, false);
        let current = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.editor.show_message(format!("Roll back: {error}"));
                return;
            }
        };
        if !view_shows(&self.diff_view, &current) {
            // saving (or another program) changed the file: show it as it is now
            if let Some(view) = &mut self.diff_view {
                *view = view.with_current(&current);
            }
            self.editor.show_message(
                "Roll back: the file changed; check the diff and press >> again".to_string(),
            );
            return;
        }
        let rolled_back = replace_lines(&current, block.new.clone(), &lines);
        if let Err(error) = std::fs::write(&path, &rolled_back) {
            self.editor.show_message(format!("Roll back: {error}"));
            return;
        }
        self.editor.reload_changed_files();
        if let Some(view) = &mut self.diff_view {
            *view = view.with_current(&rolled_back);
        }
        if let Some(root) = self.git_root().map(Path::to_path_buf) {
            self.commit.refresh_preview(&root, true);
            self.commit.count_in_background();
        }
    }

    /// Commits the ticked files in the background (a slow hook leaves the screen working);
    /// one git operation at a time.
    fn start_commit(&mut self, then_push: bool) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        if self.says_busy() {
            return;
        }
        if self.commit.has_no_message() {
            self.commit.focus(CommitPane::Message);
            let hint = "Type the commit message, then Ctrl+C commits";
            self.editor.show_message(hint.to_string());
            return;
        }
        let request = match self.commit.prepare(&root) {
            Ok(request) => Arc::new(request),
            Err(problem) => {
                self.editor.show_message(problem);
                return;
            }
        };
        let worker = Arc::clone(&request);
        self.remote = Some(Task::spawn("Commit", move |_| match worker.run() {
            Ok(summary) => Outcome::Done(summary),
            Err(problem) => Outcome::Failed(problem),
        }));
        self.committing = Some((request, then_push));
    }

    /// The commit ended: done, the dialog clears and closes (and the push starts, if one
    /// follows); failed, it keeps the ticks and message to try again.
    fn finish_commit(&mut self, request: &commit::Request, is_done: bool, then_push: bool) {
        if !is_done {
            return;
        }
        self.commit.committed(request);
        if self.is_commit_shown && self.focus == Focus::Commit {
            self.close_commit();
        }
        if then_push {
            self.start_remote(Operation::Push);
        }
    }

    /// Whether a git operation is running; if so, the message line says which, as only one
    /// runs at a time.
    fn says_busy(&mut self) -> bool {
        let Some(running) = &self.remote else {
            return false;
        };
        let message = format!("{} is still running", running.label);
        self.editor.show_message(message);
        true
    }

    /// Update Project, Push or Fetch, in the background; one at a time.
    fn start_remote(&mut self, operation: Operation) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message(format!("{}: not in a git repository", operation.label()));
            return;
        };
        if self.says_busy() {
            return;
        }
        // git works on files, so unsaved edits are saved first
        if operation == Operation::Update {
            self.editor.save_all();
        }
        self.remote = Some(Task::start(&root, operation));
    }

    /// Fetch, Push, Prune or sending a tag to a remote, or taking a branch off one: in the
    /// background like Update Project, one operation at a time, with the popup stepping aside
    /// while it runs. True when `request` was one of those.
    fn start_remote_task(&mut self, root: &Path, request: &Request) -> bool {
        if !matches!(
            request,
            Request::FetchRemote { .. }
                | Request::PushRemote { .. }
                | Request::PruneRemote { .. }
                | Request::PushTag { .. }
                | Request::DeleteRemoteBranch { .. }
        ) {
            return false;
        }
        if self.says_busy() {
            return true;
        }
        self.remote = Some(match request {
            Request::FetchRemote { name } => remote::fetch_remote(root, name),
            Request::PushRemote { name } => remote::push_remote(root, name),
            Request::PruneRemote { name } => remote::prune_remote(root, name),
            Request::PushTag { name } => remote::push_tag(root, name),
            Request::DeleteRemoteBranch {
                remote: name,
                branch: name_of_branch,
            } => remote::delete_remote_branch(root, name, name_of_branch),
            _ => unreachable!("asked above"),
        });
        // as with Update Project: the popup steps aside, the message line shows the progress
        self.close_popup();
        true
    }

    /// `<Space>gm`, or when an operation stops at conflicts: the Conflicts dialog.
    fn open_conflicts(&mut self) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Conflicts: not in a git repository".to_string());
            return;
        };
        let files = git::conflicted_files(&root);
        let operation = merge::operation(&root);
        if files.is_empty() && operation == merge::Operation::Other {
            self.editor.show_message("No conflicts".to_string());
            return;
        }
        self.open_popup(Popup::Conflicts(Conflicts::read(&root, files, operation)));
    }

    /// The merge or rebase undone, once that was confirmed.
    fn abort_operation(&mut self) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match merge::abort(&root) {
            Ok(()) => {
                self.close_popup();
                self.editor.reload_changed_files();
                self.editor
                    .show_message("Aborted: back to before it started".to_string());
            }
            Err(error) => {
                self.editor.show_message(error);
                self.refresh_conflicts("");
            }
        }
    }

    /// The Conflicts dialog's letters: `y` / `t` accept a side, `m` merges, `a` asks to abort,
    /// `c` continues a rebase once nothing is left, `j` / `k` move.
    fn conflicts_key(&mut self, key: char) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        let Some(Popup::Conflicts(conflicts)) = &mut self.popup else {
            return;
        };
        if let 'j' | 'k' = key {
            conflicts.move_by(if key == 'j' { 1 } else { -1 });
            return;
        }
        let file = conflicts.selected_file().map(Path::to_path_buf);
        let result = match (key, file) {
            ('y' | 't', Some(file)) => merge::accept(&root, &file, key == 'y'),
            ('m', Some(file)) => {
                self.open_merge(&file);
                return;
            }
            ('a', _) => {
                conflicts.is_aborting = conflicts.operation != merge::Operation::Other;
                return;
            }
            ('c', None)
                if conflicts.operation == merge::Operation::Rebase
                    && conflicts.files().is_empty() =>
            {
                let result = merge::continue_rebase(&root);
                // the next commit's conflicts are another list
                let files = git::conflicted_files(&root);
                if !files.is_empty() {
                    *conflicts = Conflicts::read(&root, files, conflicts.operation);
                }
                result
            }
            _ => return,
        };
        if let Err(error) = result {
            // a rebase that stops at the next commit's conflicts just shows them
            if git::conflicted_files(&root).is_empty() {
                self.editor.show_message(error);
            }
        }
        self.refresh_conflicts(if key == 't' { "theirs" } else { "yours" });
    }

    /// After a file was resolved, `how` it was: the files left; with none, how to finish: a merge
    /// goes on to the Commit dialog, its message ready.
    fn refresh_conflicts(&mut self, how: &'static str) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        self.editor.reload_changed_files();
        let files = git::conflicted_files(&root);
        let operation = merge::operation(&root);
        let is_done = files.is_empty() && operation != merge::Operation::Rebase;
        if let Some(Popup::Conflicts(conflicts)) = &mut self.popup {
            conflicts.refresh(files, operation, how);
        }
        if !is_done {
            return;
        }
        self.close_popup();
        match operation {
            merge::Operation::Merge => {
                if let Some(message) = merge::merge_message(&root) {
                    self.commit.suggest_message(message);
                }
                self.editor.show_message(
                    "All conflicts are resolved: commit to finish the merge".to_string(),
                );
                self.toggle_commit();
            }
            merge::Operation::CherryPick => {
                let message = match merge::continue_pick(&root) {
                    Ok(()) => "All conflicts are resolved: the commit is picked".to_string(),
                    Err(error) => format!("Cherry-pick: {error}"),
                };
                self.reload_git_panel();
                self.editor.show_message(message);
            }
            merge::Operation::Revert => {
                // a revert yked applied is not committed by git: the Commit window does it
                if let Some(message) = history::finish_revert(&root) {
                    self.commit.suggest_message(message);
                }
                self.editor.show_message(
                    "All conflicts are resolved: commit to finish the revert".to_string(),
                );
                self.toggle_commit();
            }
            _ => {
                self.editor
                    .show_message("All conflicts are resolved".to_string());
            }
        }
    }

    /// The merge window for `file`, over the Conflicts dialog.
    fn open_merge(&mut self, file: &Path) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match merge::versions(&root, file) {
            Ok(versions) => {
                let title = relative_name(&root, file);
                self.merge_view = Some(MergeView::new(file, title, merge::sides(&root), &versions));
                self.focus = Focus::Merge;
            }
            Err(reason) => self.editor.show_message(format!("Merge: {reason}")),
        }
    }

    fn merge_action(&mut self, action: MergeAction) {
        let root = self.git_root().map(Path::to_path_buf);
        let Some(view) = &mut self.merge_view else {
            return;
        };
        match action {
            // leaving is asked about: <CR> leaves, anything else stays
            _ if view.is_leaving => {
                view.is_leaving = false;
                if action == MergeAction::Confirm {
                    self.merge_view = None;
                    self.focus = Focus::Popup;
                }
            }
            MergeAction::Take { yours } => view.take(yours),
            MergeAction::Choose(resolution) => view.choose(resolution),
            MergeAction::Undo => view.undo(),
            MergeAction::Side { right } => view.sideways.scroll(right),
            MergeAction::Change { forward } => {
                view.jump(forward);
            }
            MergeAction::HalfPage { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                view.scroll_by(if down { half_page } else { -half_page });
            }
            MergeAction::ToEnd { bottom } => view.scroll_to_end(bottom),
            MergeAction::Close if view.has_choices() => view.is_leaving = true,
            MergeAction::Close => {
                self.merge_view = None;
                self.focus = Focus::Popup;
            }
            MergeAction::Save | MergeAction::Confirm => {
                let left = view.unresolved_count();
                if left > 0 {
                    view.show_unresolved();
                    let left = counted(left, "conflict");
                    let message = format!("{left} left: y yours, t theirs, b both or x neither");
                    self.editor.show_message(message);
                    return;
                }
                let Some(root) = root else {
                    return;
                };
                let (path, text) = (view.path.clone(), view.result_text());
                match merge::resolve(&root, &path, &text) {
                    Ok(()) => {
                        self.merge_view = None;
                        self.focus = Focus::Popup;
                        self.editor
                            .show_message(format!("Resolved {}", relative_name(&root, &path)));
                        self.refresh_conflicts("merged");
                    }
                    Err(error) => self.editor.show_message(format!("Merge: {error}")),
                }
            }
        }
    }

    /// `<Space>gb`: the Git Branches popup.
    fn open_branches(&mut self) {
        self.open_branches_as(|branches| branches);
    }

    /// The Branches popup, as `shape` makes it: to pick a branch for something, say.
    fn open_branches_as(&mut self, shape: impl FnOnce(Branches) -> Branches) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Branches: not in a git repository".to_string());
            return;
        };
        match branch_popup(&root) {
            Ok(popup) => {
                let mut popup = shape(popup);
                popup.compare_in_background(&root);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `<Space>gg`: the Git panel; `<Space>gf`: the current file's history in it.
    fn open_git(&mut self, is_file_history: bool) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Git: not in a git repository".to_string());
            return;
        };
        let path = self
            .editor
            .buffer()
            .path()
            .and_then(|path| path.canonicalize().ok());
        if is_file_history && path.is_none() {
            self.editor
                .show_message("History: the file isn't saved yet".to_string());
            return;
        }
        let path = path.filter(|_| is_file_history);
        match GitPanel::open(&root, path.as_deref()) {
            Ok(mut panel) => {
                panel.read_at = self.head();
                self.git_panel = Some(panel);
                self.focus = Focus::Git;
            }
            Err(error) => self.editor.show_message(format!("Git: {error}")),
        }
    }

    /// The link at a Markdown preview's cursor: a heading on the page (`#usage`), a web
    /// page (opened in the browser), or a file beside this one (opened in a tab). `is_asked`:
    /// typed as `gx`, so having no link there is worth saying.
    fn follow_link(&mut self, is_asked: bool) {
        let Some(target) = self.editor.preview_link() else {
            if is_asked {
                self.editor
                    .show_message("No link at the cursor".to_string());
            }
            return;
        };
        if let Some(anchor) = target.strip_prefix('#') {
            if !self.editor.preview_go_to_anchor(anchor) {
                self.editor
                    .show_message(format!("No heading #{anchor} on this page"));
            }
            return;
        }
        if target.contains("://") || target.contains(':') && !target.contains('/') {
            // only web pages and mail go to the system; other schemes start other programs
            let lower = target.to_lowercase();
            let is_web = ["http://", "https://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme));
            if !is_web {
                self.editor.show_message(format!(
                    "Not opened: {target} (only http, https and mailto links open)"
                ));
                return;
            }
            self.ask_to_open(target);
            return;
        }
        // a file, from this one's folder; what follows # is a heading in it; a wikilink
        // (`[[Other Page]]`) names a Markdown file without its extension
        let (file, heading) = match target.split_once('#') {
            Some((file, heading)) => (file, Some(heading)),
            None => (target.as_str(), None),
        };
        let folder = self
            .editor
            .buffer()
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mut path = folder.join(file);
        if !path.is_file() && path.extension().is_none() {
            path.as_mut_os_string().push(".md");
        }
        if !path.is_file() {
            self.editor.show_message(format!("No file {file}"));
            return;
        }
        // a link can name any path (`/etc/passwd`, `../../x`): only the project's files open
        let root = self.project_root().canonicalize();
        let inside = path
            .canonicalize()
            .ok()
            .filter(|full| root.as_ref().is_ok_and(|root| full.starts_with(root)));
        let Some(full) = inside else {
            self.editor
                .show_message(format!("Not opened: {file} is outside the project"));
            return;
        };
        self.editor.open_file(&full);
        if let Some(heading) = heading {
            self.editor.preview_at_anchor(heading);
        }
    }

    /// `gx`: the web address under the cursor, in the browser.
    fn open_url_under_cursor(&mut self) {
        let word = self.editor.text_under_cursor(|c| !c.is_whitespace());
        let url = word.as_deref().map(|word| {
            word.trim_start_matches(['(', '[', '<', '{', '"', '\'', '`'])
                .trim_end_matches([')', ']', '>', '}', '"', '\'', '`', '.', ',', ';', ':'])
        });
        let is_web = |url: &str| {
            let lower = url.to_lowercase();
            ["http://", "https://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme))
        };
        let Some(url) = url.filter(|url| is_web(url)) else {
            self.editor
                .show_message("No web address under the cursor".to_string());
            return;
        };
        self.ask_to_open(url.to_string());
    }

    /// Asks before a link leaves yked for the browser: the next key `y` opens it.
    fn ask_to_open(&mut self, url: String) {
        self.pending_url = Some(url.clone());
        self.editor
            .show_message(format!("Open {url}? (y or n, any other key declines)"));
    }

    /// `gf`: the file named under the cursor, found from this file's folder or the
    /// project's, as vim's 'path' (`.,,`) does.
    fn open_file_under_cursor(&mut self) {
        // vim's 'isfname'
        let is_part = |c: char| c.is_alphanumeric() || "/.-_+,#$%~=".contains(c);
        let Some(name) = self.editor.text_under_cursor(is_part) else {
            self.editor
                .show_message("E446: No file name under cursor".to_string());
            return;
        };
        let name = name.trim_end_matches(['.', ',']);
        let named = match name.strip_prefix("~/") {
            Some(rest) => std::env::var_os("HOME").map_or_else(
                || PathBuf::from(name),
                |home| PathBuf::from(home).join(rest),
            ),
            None => PathBuf::from(name),
        };
        let folder = self
            .editor
            .buffer()
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let found = folder
            .into_iter()
            .chain([self.project_root()])
            .map(|folder| folder.join(&named))
            .find(|path| path.is_file());
        match found {
            Some(path) => self.editor.open_file(&path),
            None => self
                .editor
                .show_message(format!("E447: Can't find file \"{name}\" in path")),
        }
    }

    /// A click on an annotation: its commit, selected in the Git panel.
    fn show_annotated_commit(&mut self, window: WindowId, line: usize) {
        let buffer = self.editor.window(window).document.buffer();
        let commit = buffer
            .path()
            .and_then(|path| self.annotations.get(path)?.line(line));
        let Some(hash) = commit.map(|commit| commit.hash.clone()) else {
            return;
        };
        self.show_commit(&hash);
    }

    /// The Git panel with commit `hash` selected.
    fn show_commit(&mut self, hash: &str) {
        self.open_git(false);
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        if !panel.select_commit(hash) {
            let short = &hash[..hash.len().min(8)];
            self.editor
                .show_message(format!("Git: commit {short} isn't in the log"));
        }
    }

    /// The checked-out branch and commit and how far from its upstream, to tell when the log
    /// changed.
    fn head(&self) -> String {
        self.git_status().map_or_else(String::new, |status| {
            let GitStatus {
                branch,
                commit,
                behind,
                ahead,
                ..
            } = status;
            format!("{branch} {commit} {behind} {ahead}")
        })
    }

    fn reload_git_panel(&mut self) {
        let head = self.head();
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        panel.read_at = head;
        if let Err(error) = panel.reload() {
            self.editor.show_message(format!("Git: {error}"));
        }
    }

    /// The panel stays open under what it opened (a diff, the Commit dialog, a popup), and
    /// closes once the editor or the tree has focus again.
    fn drop_git_panel_behind_editor(&mut self) {
        if matches!(self.focus, Focus::Editor | Focus::Project) {
            self.git_panel = None;
        }
    }

    fn git_action(&mut self, action: GitAction) {
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        let half_page = PREVIEW_SCROLL as isize;
        match action {
            GitAction::Move { down } => panel.move_by(if down { 1 } else { -1 }),
            GitAction::HalfPage { down } => {
                panel.move_by(if down { half_page } else { -half_page })
            }
            GitAction::ToEnd { bottom } => {
                panel.move_by(if bottom { isize::MAX } else { isize::MIN })
            }
            GitAction::NextPane => panel.next_pane(),
            GitAction::Filter => panel.start_filter(),
            GitAction::Fold { open } => panel.fold(open),
            GitAction::New => self.name_new_ref(),
            GitAction::Actions => match panel.pane {
                Pane::Branches => self.open_branch_actions(),
                Pane::Log | Pane::Files | Pane::Diff => self.open_commit_actions(),
            },
            GitAction::StopFilter { is_kept } => panel.stop_filter(is_kept),
            GitAction::Backspace => panel.backspace(),
            GitAction::MoveCursor { chars } => panel.move_cursor(chars),
            GitAction::TagCommit => self.tag_commit(),
            GitAction::ForcePush => self.ask_force_push(),
            GitAction::Back => {
                if !panel.back() {
                    self.focus = Focus::Editor;
                }
            }
            GitAction::Close => self.focus = Focus::Editor,
            GitAction::Open => match panel.pane {
                Pane::Branches => {
                    let row = panel.branches.selected_row();
                    if !matches!(row, Some(Row::Branch(_) | Row::Tag(_))) {
                        self.open_branch_actions();
                    } else if let Err(error) = panel.toggle_branch_filter() {
                        self.editor.show_message(format!("Git: {error}"));
                    }
                }
                Pane::Log => panel.focus(Pane::Files),
                Pane::Files if panel.selected_file().is_none() => match panel.selected_row() {
                    Some(_) => panel.toggle_folder(),
                    // the line that sums the files up: the whole message is beside it
                    None => panel.focus(Pane::Diff),
                },
                Pane::Files | Pane::Diff => self.open_commit_file_diff(),
            },
        }
    }

    /// `n` in the Git panel: the name of a new branch, tag or remote, as the group the selection
    /// is in; from a commit, of a branch starting there.
    fn name_new_ref(&mut self) {
        let (Some(root), Some(panel)) = (self.git_root(), &self.git_panel) else {
            return;
        };
        let from = panel
            .selected_commit()
            .filter(|_| panel.pane != Pane::Branches);
        let from = from.map(|commit| commit.short_hash().to_string());
        let row = match panel.branches.selected_row() {
            Some(Row::Tag(_) | Row::NewTag) => Row::NewTag,
            Some(Row::Remote(_) | Row::AddRemote) => Row::AddRemote,
            _ => Row::NewBranch,
        };
        match branch_popup(root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                match from {
                    Some(from) => popup.name_branch(&from),
                    None => drop(popup.open_row(row)),
                }
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `<Space>` on a branch, tag or remote in the Git panel: its actions in the Git Branches
    /// popup.
    fn open_branch_actions(&mut self) {
        let (Some(root), Some(row)) = (
            self.git_root(),
            self.git_panel
                .as_ref()
                .and_then(|panel| panel.branches.selected_row()),
        ) else {
            return;
        };
        match branch_popup(root) {
            Ok(mut popup) => {
                // the panel's list may be filtered: find the same line by what it is
                popup.opened_over_a_list();
                let request = popup.open_row(row);
                self.open_popup(Popup::Branches(Box::new(popup)));
                if let Some(request) = request {
                    self.run_branch_request(request);
                }
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `P` in the Git panel: Force Push, asked about first: what the others put on the remote
    /// while we weren't looking goes.
    fn ask_force_push(&mut self) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Force Push: not in a git repository".to_string());
            return;
        };
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                popup.confirm(
                    "Force Push overwrites the remote: its new commits go. Do it?".to_string(),
                    Request::Remote(Operation::ForcePush),
                );
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Force Push: {error}")),
        }
    }

    /// `<Space>` on a commit in the Git panel, or a double click on it: its actions in the
    /// Branches popup.
    fn open_commit_actions(&mut self) {
        let (Some(root), Some(commit)) = (
            self.git_root().map(Path::to_path_buf),
            self.git_panel.as_ref().and_then(GitPanel::selected_commit),
        ) else {
            return;
        };
        let (hash, subject) = (commit.hash.clone(), commit.subject.clone());
        // only the branch's last commit can be taken off it, and the log may be out of date
        let is_head = git::head(&root).is_ok_and(|head| head == hash);
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.open_commit(&hash, &subject, is_head);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Commit: {error}")),
        }
    }

    /// `t` in the Git panel's Log: the Branches popup, straight to typing a tag's name for
    /// the commit under its cursor.
    fn tag_commit(&mut self) {
        let Some(commit) = self.git_panel.as_ref().and_then(GitPanel::selected_commit) else {
            return;
        };
        let at = commit.short_hash().to_string();
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                popup.name_tag(&at);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Tag: {error}")),
        }
    }

    /// `<CR>` on a file of a commit in the Git panel: what the commit changed in it.
    fn open_commit_file_diff(&mut self) {
        let (Some(root), Some(panel)) = (self.git_root(), &self.git_panel) else {
            return;
        };
        let (Some(commit), Some(change)) = (panel.selected_commit(), panel.selected_file()) else {
            return;
        };
        match log::file_texts(root, commit, change) {
            Ok((base, current)) => {
                let before = match commit.parents.first() {
                    Some(parent) => parent[..parent.len().min(8)].to_string(),
                    None => "(nothing before)".to_string(),
                };
                let title = relative_name(root, &change.path);
                let view = DiffView::new(&change.path, title, Right::Commit, &base, &current)
                    .with_titles(before, commit.short_hash().to_string());
                self.open_diff(view);
            }
            Err(reason) => self.editor.show_message(format!("Diff: {reason}")),
        }
    }

    /// Carries out what the Git Branches popup asks; where git refuses with a way out
    /// (local changes, an unmerged branch), the popup asks about it.
    fn run_branch_request(&mut self, request: Request) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        if let Request::Remote(operation) = request {
            self.close_popup();
            self.start_remote(operation);
            return;
        }
        if self.start_remote_task(&root, &request) {
            return;
        }
        // git works on files, so unsaved edits are saved first
        self.editor.save_all();
        let result = match &request {
            Request::Checkout(target) => branch::checkout(&root, target),
            Request::SmartCheckout(target) => branch::smart_checkout(&root, target),
            Request::NewBranch { name, from } => branch::new_branch(&root, name, from),
            Request::Rename { from, to } => branch::rename(&root, from, to),
            Request::Delete { name, force } => branch::delete(&root, name, *force),
            Request::Merge(name) => branch::merge(&root, name),
            Request::Rebase(name) => branch::rebase(&root, name),
            Request::NewTag { name, at } => {
                tag::create(&root, name, at).map_err(BranchError::Failed)
            }
            Request::DeleteTag { name } => tag::delete(&root, name).map_err(BranchError::Failed),
            Request::CheckoutTag { name } => {
                tag::checkout(&root, name).map_err(BranchError::Failed)
            }
            Request::AddRemote { name, url } => {
                remotes::add(&root, name, url).map_err(BranchError::Failed)
            }
            Request::RemoveRemote { name } => {
                remotes::remove(&root, name).map_err(BranchError::Failed)
            }
            Request::UndoCommit { hash } => history::undo_last(&root, hash),
            Request::RevertCommit { hash } => history::revert(&root, hash),
            Request::CherryPickCommit { hash } => history::cherry_pick(&root, hash),
            Request::SetRemoteUrl { name, url } => {
                remotes::set_url(&root, name, url).map_err(BranchError::Failed)
            }
            Request::Remote(_)
            | Request::PushTag { .. }
            | Request::FetchRemote { .. }
            | Request::PushRemote { .. }
            | Request::PruneRemote { .. }
            | Request::DeleteRemoteBranch { .. } => unreachable!("runs in the background"),
        };
        self.editor.reload_changed_files();
        self.reload_git_panel();
        let current = match &self.popup {
            Some(Popup::Branches(branches)) => branches.current().to_string(),
            _ => String::new(),
        };
        let is_revert = result.is_ok() && matches!(request, Request::RevertCommit { .. });
        let message = match (result, request) {
            (Err(BranchError::LocalChanges), Request::Checkout(target)) => {
                let question = format!(
                    "Local changes are in the way of '{}'. Smart Checkout: stash, check out, unstash?",
                    target.name
                );
                if let Some(Popup::Branches(branches)) = &mut self.popup {
                    branches.confirm(question, Request::SmartCheckout(target));
                }
                return;
            }
            (Err(BranchError::NotMerged), Request::Delete { name, .. }) => {
                let question = format!("'{name}' is not fully merged. Delete it anyway?");
                if let Some(Popup::Branches(branches)) = &mut self.popup {
                    branches.confirm(question, Request::Delete { name, force: true });
                }
                return;
            }
            (Err(BranchError::Conflicts), _) => {
                self.close_popup();
                self.open_conflicts();
                return;
            }
            (Err(error), _) => error.to_string(),
            (Ok(()), request) => done_message(&request, &current),
        };
        self.close_popup();
        if is_revert {
            // git applied the opposite without committing it: the Commit window records it
            if let Some(message) = history::finish_revert(&root) {
                self.commit.suggest_message(message);
            }
            self.toggle_commit();
        }
        self.editor.show_message(message);
    }

    fn toggle_project(&mut self) {
        self.is_commit_shown = false;
        if self.is_project_shown && self.focus == Focus::Project {
            self.is_project_shown = false;
            self.focus = Focus::Editor;
            return;
        }
        self.show_project();
    }

    /// Shows the Project tool window and focuses it.
    fn show_project(&mut self) {
        if self.project.is_none() {
            match ProjectTree::open(Path::new(".")) {
                Ok(tree) => self.project = Some(tree),
                Err(error) => {
                    self.editor.show_message(format!("project: {error}"));
                    return;
                }
            }
        }
        self.is_project_shown = true;
        self.focus = Focus::Project;
    }

    /// As LazyVim's explorer: while the Project tool window shows, the file being edited is
    /// selected in it, its folders opened.
    fn follow_current_file(&mut self) {
        let Some(tree) = self.project.as_mut().filter(|_| self.is_project_shown) else {
            // shown again, it finds the file again
            self.followed = None;
            return;
        };
        let current = self.editor.buffer().path();
        if current == self.followed.as_deref() {
            return;
        }
        self.followed = current.map(Path::to_path_buf);
        if let Some(full) = current.and_then(|path| path.canonicalize().ok()) {
            tree.reveal(&full);
        }
    }

    fn project_action(&mut self, action: ProjectAction) {
        let Some(tree) = self.project_mut() else {
            return;
        };
        let selected = tree.selected_entry().map(|entry| entry.path.clone());
        if matches!(action, ProjectAction::Copy | ProjectAction::Cut) {
            if let Some(path) = &selected {
                let is_cut = action == ProjectAction::Cut;
                tree.set_clipboard(Some((path.clone(), is_cut)));
                let name = relative_name(&self.project_root(), path);
                let verb = if is_cut { "Cut" } else { "Copied" };
                self.editor.show_message(format!("{verb} {name}"));
            }
            return;
        }
        if action == ProjectAction::Paste {
            let plan = self
                .project
                .as_ref()
                .filter(|_| self.is_project_shown)
                .and_then(|tree| {
                    let (source, is_cut) = tree.clipboard()?;
                    let folder = tree.folder_for_new();
                    let name = source.file_name()?;
                    let to = folder.join(name);
                    Some((source.to_path_buf(), is_cut, folder, to))
                });
            let Some((source, is_cut, folder, to)) = plan else {
                self.editor
                    .show_message("project: nothing copied or cut yet".to_string());
                return;
            };
            if std::fs::symlink_metadata(&to).is_ok() {
                // a name already taken: ask for a new one, proposed as name-new
                self.open_popup(Popup::File(FileDialog::paste(&source, is_cut, &folder)));
                return;
            }
            // a cut is a move: an open tab of the file follows it, as with `r`
            let request = if is_cut {
                FileRequest::Rename {
                    from: source,
                    to: to.clone(),
                }
            } else {
                FileRequest::Copy {
                    from: source,
                    to: to.clone(),
                }
            };
            if self.run_file_request(&request)
                && let Some(tree) = self.project_mut()
            {
                // pasted once: the item is not waiting to be pasted anymore
                tree.set_clipboard(None);
            }
            return;
        }
        let dialog = match action {
            ProjectAction::Add => Some(FileDialog::new_file(&tree.folder_for_new(), tree.root())),
            ProjectAction::Rename => selected.as_deref().map(FileDialog::rename),
            ProjectAction::Delete => selected
                .as_deref()
                .map(|path| FileDialog::delete(path, tree.root())),
            _ => None,
        };
        if let Some(dialog) = dialog {
            self.open_popup(Popup::File(dialog));
            return;
        }
        let opened = match action {
            ProjectAction::Add
            | ProjectAction::Rename
            | ProjectAction::Delete
            | ProjectAction::Copy
            | ProjectAction::Cut
            | ProjectAction::Paste => return,
            ProjectAction::Refresh => {
                if let Err(error) = tree.reload() {
                    self.editor.show_message(format!("project: {error}"));
                }
                return;
            }
            ProjectAction::ToggleHidden | ProjectAction::ToggleIgnored => {
                let message = toggle_filter(tree, action == ProjectAction::ToggleHidden);
                self.editor.show_message(message);
                self.remember_tree_filter();
                return;
            }
            ProjectAction::Open | ProjectAction::OpenInSplit { .. } => tree.open_selected(),
            ProjectAction::Toggle => tree.toggle_selected(),
            ProjectAction::Down => return tree.move_by(1),
            ProjectAction::Up => return tree.move_by(-1),
            ProjectAction::First => return tree.select_first(),
            ProjectAction::Last => return tree.select_last(),
            ProjectAction::Close => return tree.close_selected(),
            ProjectAction::Hide => {
                self.is_project_shown = false;
                self.focus = Focus::Editor;
                return;
            }
        };
        match opened {
            Ok(Some(path)) => {
                match action {
                    ProjectAction::OpenInSplit { vertical } => {
                        self.editor.split_open(vertical, &path)
                    }
                    _ => self.editor.open_file(&path),
                }
                self.focus = Focus::Editor;
            }
            Ok(None) => {}
            Err(error) => self.editor.show_message(format!("project: {error}")),
        }
    }

    fn is_idle(&self) -> bool {
        self.editor.mode() == Mode::Normal && self.dispatcher.pending().is_empty()
    }

    /// `q{reg}`: the keys typed from now on go into the register at the next `q`.
    fn record_macro(&mut self, register: char) {
        if !register.is_ascii_alphabetic() {
            let message = format!("E354: Invalid register name: '{register}'");
            self.editor.show_message(message);
            return;
        }
        self.macro_keys.clear();
        self.editor.set_recording_macro(Some(register), "");
    }

    /// `@{reg}`: the register's keys, `count` times, go before any keys a macro still has
    /// to type; then they are typed, stopping at the first motion or search that fails.
    fn play_macro(&mut self, register: char, count: Option<usize>) {
        /// A macro that keeps playing itself without failing stops after this many keys.
        const MAX_KEYS: usize = 1_000_000;
        let register = match (register, self.last_macro) {
            ('@', Some(last)) => last,
            ('@', None) => {
                let message = "E748: No previously used register".to_string();
                self.editor.show_message(message);
                return;
            }
            _ => register,
        };
        let text = match self.editor.macro_keys(register) {
            Ok(text) => text,
            Err(message) => {
                self.editor.show_message(message);
                return;
            }
        };
        self.last_macro = Some(register);
        // a line break in the register (a yanked line) is Enter, as in vim
        let keys: Vec<Key> = Key::parse_notation(&text)
            .into_iter()
            .map(|key| match key {
                key if key == Key::char('\n') => Key::plain(KeyCode::Enter),
                key => key,
            })
            .collect();
        let mut queue: VecDeque<Key> = std::iter::repeat_n(keys, count.unwrap_or(1))
            .flatten()
            .collect();
        queue.append(&mut self.macro_queue);
        self.macro_queue = queue;
        if self.is_playing_macro {
            return;
        }
        self.is_playing_macro = true;
        self.editor.take_failure();
        let mut typed = 0;
        while let Some(key) = self.macro_queue.pop_front() {
            self.type_key(key);
            typed += 1;
            if self.editor.take_failure() {
                self.macro_queue.clear();
            } else if typed == MAX_KEYS {
                self.macro_queue.clear();
                let message = "The macro stopped after a million keys".to_string();
                self.editor.show_message(message);
            }
        }
        self.is_playing_macro = false;
    }

    /// Replays the last change; a count given to `.` replaces the change's own.
    fn repeat_change(&mut self, count: Option<usize>) {
        if let Some(pasted) = &self.last_change.pasted {
            self.editor.apply(&Action::Paste(pasted.clone()));
            return;
        }
        let count = count.or(self.last_change.count);
        let digits = count.map(|count| count.to_string()).unwrap_or_default();
        let keys: Vec<Key> = digits
            .chars()
            .map(Key::char)
            .chain(self.last_change.keys.clone())
            .collect();
        for key in keys {
            for action in self.dispatcher.feed(self.editor.mode(), key) {
                self.editor.apply(&action);
            }
        }
    }
}

/// Opens `url` with the system's opener (`open` on macOS, `xdg-open` elsewhere), without
/// waiting for it.
fn open_in_browser(url: &str) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(program)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    // reaped when it ends, so it doesn't linger
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Whether `path` lies inside `root` (and isn't `root` itself), by its parts: it may not exist
/// yet, and each `..` steps back out.
fn is_inside(root: &Path, path: &Path) -> bool {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                if !resolved.pop() {
                    return false;
                }
            }
            std::path::Component::CurDir => {}
            other => resolved.push(other),
        }
    }
    resolved.starts_with(root) && resolved != root
}

/// Whether the diff viewer shows `text` on its right side.
fn view_shows(view: &Option<DiffView>, text: &str) -> bool {
    view.as_ref().is_some_and(|view| view.shows(text))
}

/// `text` with lines `range` replaced by `lines`, keeping its line endings (`\r\n` or `\n`)
/// and whether it ends with one.
fn replace_lines(text: &str, range: std::ops::Range<usize>, lines: &[String]) -> String {
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut all: Vec<&str> = text.lines().collect();
    all.splice(range, lines.iter().map(String::as_str));
    let mut joined = all.join(ending);
    if !joined.is_empty() && (text.ends_with('\n') || text.is_empty()) {
        joined.push_str(ending);
    }
    joined
}

/// Separates count digits from the other keys; separate counts multiply, as they do in vim.
fn split_counts(recording: &[(Key, bool)]) -> Change {
    let mut change = Change::default();
    let mut number: Option<usize> = None;
    for &(key, is_count) in recording {
        if is_count {
            let KeyCode::Char(c) = key.code else { continue };
            let digit = c.to_digit(10).unwrap_or(0) as usize;
            number = Some(number.unwrap_or(0).saturating_mul(10).saturating_add(digit));
            continue;
        }
        if let Some(number) = number.take() {
            change.count = Some(change.count.unwrap_or(1).saturating_mul(number));
        }
        change.keys.push(key);
    }
    change
}

/// The Git Branches popup, listing `root`'s branches, tags and remotes.
fn branch_popup(root: &Path) -> Result<Branches, String> {
    Ok(Branches::new(
        branch::branches(root).map_err(|error| error.to_string())?,
        tag::tags(root)?,
        remotes::remotes(root)?,
    )
    .with_tabs())
}

/// What a branch request did, for the message line.
fn done_message(request: &Request, current: &str) -> String {
    match request {
        Request::Checkout(target) => format!("Checked out '{}'", target.name),
        Request::SmartCheckout(target) => {
            format!("Checked out '{}', local changes kept", target.name)
        }
        Request::NewBranch { name, .. } => format!("Created and checked out '{name}'"),
        Request::Rename { from, to } => format!("Renamed '{from}' to '{to}'"),
        Request::Delete { name, .. } => format!("Deleted branch '{name}'"),
        Request::Merge(name) => format!("Merged '{name}' into '{current}'"),
        Request::Rebase(name) => format!("Rebased '{current}' onto '{name}'"),
        Request::Remote(operation) => format!("{} started", operation.label()),
        Request::NewTag { name, at } if at == "HEAD" => {
            format!("Tagged the last commit '{name}'")
        }
        Request::NewTag { name, at } => format!("Tagged '{at}' '{name}'"),
        Request::DeleteTag { name } => format!("Deleted the tag '{name}'"),
        Request::CheckoutTag { name } => {
            format!("Looking at '{name}', no branch checked out")
        }
        Request::PushTag { name } => format!("Sending '{name}' started"),
        Request::AddRemote { name, url } => format!("Added the remote '{name}' ({url})"),
        Request::RemoveRemote { name } => format!("Removed the remote '{name}'"),
        Request::SetRemoteUrl { name, url } => {
            format!("'{name}' now points at {url}")
        }
        Request::FetchRemote { name } => format!("Fetching '{name}' started"),
        Request::PushRemote { name } => format!("Pushing to '{name}' started"),
        Request::PruneRemote { name } => format!("Pruning '{name}' started"),
        Request::DeleteRemoteBranch { remote, branch } => {
            format!("Taking '{branch}' off '{remote}' started")
        }
        Request::UndoCommit { hash } => format!(
            "Undone: '{}' is off the branch and its changes are here again",
            short(hash)
        ),
        Request::CherryPickCommit { hash } => {
            format!("Cherry-picked '{}' onto {current}", short(hash))
        }
        Request::RevertCommit { hash } => {
            format!(
                "Reverted '{}': its opposite is ready to commit",
                short(hash)
            )
        }
    }
}

/// `hash` as the message line shows it.
fn short(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

/// `path` as shown in titles: from the repository's top folder.
/// `path` in full, as git's paths are; as it is if it can't be resolved.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn relative_name(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// `H` / `I` in the Project tool window: hidden or ignored files on or off, in the tree and
/// in searches; says which, as LazyVim's explorer.
fn toggle_filter(tree: &mut ProjectTree, is_hidden: bool) -> String {
    let mut filter = tree.filter();
    let (shows, what) = if is_hidden {
        (&mut filter.shows_hidden, "Hidden")
    } else {
        (&mut filter.shows_ignored, "Ignored")
    };
    *shows = !*shows;
    let is_shown = *shows;
    if let Err(error) = tree.set_filter(filter) {
        return format!("project: {error}");
    }
    let state = if is_shown { "shown" } else { "left out" };
    format!("{what} files {state} (tree and searches)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Layout;
    use crate::git_panel::Divider;
    use crate::input::Key;
    use crate::testing::{assert_normal, keys};
    use crate::text::{Buffer, Position};

    /// A session on a folder holding `docs/guide.md` and `notes.txt`, as `yked folder` starts,
    /// after typing `notation`.
    fn on_folder(name: &str, notation: &str) -> (Session, crate::testing::TempDir) {
        let root = crate::testing::TempDir::new(&format!("session-{name}"));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/guide.md"), "# Guide\n").unwrap();
        std::fs::write(root.join("notes.txt"), "note\n").unwrap();
        let editor = Editor::for_test(Buffer::default());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&root).unwrap());
        session.press(notation);
        (session, root)
    }

    /// Types `before` into marked `start`, pastes `text`, then types `after`; returns the
    /// marked text and the mode.
    fn after_paste(start: &str, before: &str, text: &str, after: &str) -> (String, Mode) {
        let (buffer, pos) = crate::testing::parse_marked(start);
        let mut session = Session::new(Editor::with_cursor(buffer, pos));
        session.press(before);
        session.paste(text);
        session.press(after);
        let editor = session.editor();
        let text = crate::testing::marked(editor.buffer(), editor.cursor().pos);
        (text, editor.mode())
    }

    #[test]
    fn a_paste_in_insert_mode_keeps_its_indent_without_autoindent() {
        assert_eq!(
            after_paste("    |", "a", "fn a() {\n    b();\n}\n", ""),
            ("    fn a() {\n    b();\n}\n|".to_string(), Mode::Insert)
        );
    }

    #[test]
    fn a_paste_takes_the_terminals_carriage_returns_as_new_lines() {
        assert_eq!(
            after_paste("|", "i", "a\r\nb\rc", "<Esc>"),
            ("a\nb\n|c".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_paste_in_normal_mode_goes_after_the_cursor_and_undoes_in_one_step() {
        assert_eq!(
            after_paste("|ab", "", "x\ny", ""),
            ("a|x\nyb".to_string(), Mode::Normal)
        );
        assert_eq!(
            after_paste("|ab", "", "x\ny", "u"),
            ("|ab".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_paste_in_visual_mode_replaces_the_selection() {
        assert_eq!(
            after_paste("|abc d", "ve", "xy", ""),
            ("x|y d".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_paste_on_the_command_line_drops_its_line_breaks() {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("a")));
        session.handle_key(Key::char(':'));
        session.paste("e x\n");
        assert_eq!(session.editor().command_line(), "e x");
    }

    #[test]
    fn dot_repeats_a_terminal_paste() {
        // the paste has no keys to record, so `.` replays its text instead
        assert_eq!(
            after_paste("|ab", "", "x", "."),
            ("ax|xb".to_string(), Mode::Normal)
        );
        assert_eq!(
            after_paste("|", "i", "ab", "<Esc>."),
            ("aba|b".to_string(), Mode::Normal)
        );
        // a command line paste changes no buffer, so `.` has nothing to repeat
        assert_eq!(
            after_paste("|a", ":", "e w", "<Esc>."),
            ("|a".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_paste_in_insert_mode_undoes_apart_from_the_typing_around_it() {
        let cases = [
            ("<Esc>u", "typed\npaste|d"),
            ("<Esc>uu", "typed\n|"),
            ("<Esc>uuu", "|"),
            ("<Esc>uuu<C-r><C-r>", "typed\n|pasted"),
        ];
        for (after, expected) in cases {
            assert_eq!(
                after_paste("|", "ityped<CR>", "pasted", &format!(" more{after}")),
                (expected.to_string(), Mode::Normal),
                "{after}"
            );
        }
    }

    #[test]
    fn a_paste_goes_into_the_search_prompt_as_one_line() {
        assert_eq!(
            after_paste("|ab\nx b", "/", "b\n", "<CR>"),
            ("a|b\nx b".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_paste_types_the_popups_query_and_never_runs_tree_keys() {
        let (mut session, _root) = on_folder("paste", "");
        assert_eq!(session.focus(), Focus::Project);
        session.paste("dd:q\n");
        assert!(session.popup().is_none(), "`d` would ask to delete");
        assert!(!session.editor().should_quit());

        session.press("  ");
        session.paste("notes\n");
        let Some(Popup::Everywhere(everywhere)) = session.popup() else {
            panic!("Search Everywhere is open");
        };
        assert_eq!(everywhere.query(), "notes");
    }

    #[test]
    fn h_and_i_in_the_tree_take_hidden_and_ignored_files_into_the_tree_and_searches() {
        let (mut session, root) = on_folder("filter", "");
        std::fs::write(root.join(".env"), "SECRET=1\n").unwrap();
        std::fs::write(root.join(".gitignore"), "build/\n").unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();
        std::fs::write(root.join("build/out.txt"), "").unwrap();
        let rows = |session: &Session| -> Vec<String> {
            let tree = session.project().unwrap();
            tree.entries()
                .iter()
                .map(|entry| entry.name.clone())
                .collect()
        };
        let files_found = |session: &mut Session| {
            session.press("  ");
            let Some(Popup::Everywhere(everywhere)) = session.popup() else {
                panic!("Search Everywhere is open");
            };
            let count = everywhere.files.file_count();
            session.handle_key(Key::plain(KeyCode::Esc));
            count
        };
        session.handle_key(Key::char('u'));
        assert_eq!(rows(&session), ["docs", "notes.txt"], "left out at first");
        assert_eq!(files_found(&mut session), 2);

        session.handle_key(Key::char('H'));
        assert_eq!(
            session.editor().status(),
            Some("Hidden files shown (tree and searches)")
        );
        assert_eq!(rows(&session), ["docs", ".env", ".gitignore", "notes.txt"]);
        // the toggle kept the settings, so `.yked` is in the project now; the tree read it
        // in before the file was written, so it joins at the reading `I` triggers
        assert_eq!(files_found(&mut session), 5);

        session.handle_key(Key::char('I'));
        assert_eq!(rows(&session)[0], ".yked");
        assert_eq!(files_found(&mut session), 6);
        // text is searched in both kinds too: `.env` and the ignored `build/`
        std::fs::write(root.join("build/out.txt"), "SECRET\n").unwrap();
        session.press(" /SECRET");
        let find = session.popup.as_mut().and_then(Popup::text_search_mut);
        let find = find.expect("the Text tab is open");
        find.wait();
        assert_eq!(find.files_with_matches(), 2);
        session.handle_key(Key::plain(KeyCode::Esc));

        session.handle_key(Key::char('H'));
        assert_eq!(
            session.editor().status(),
            Some("Hidden files left out (tree and searches)")
        );
        assert_eq!(files_found(&mut session), 3);
    }

    #[test]
    fn lines_are_numbered_from_the_top_until_a_setting_says_otherwise() {
        assert!(!Editor::for_test(Buffer::default()).relative_numbers());
        let dir = crate::testing::TempDir::new("settings-numbers");
        let open = || {
            Session::new(Editor::for_test(Buffer::default()))
                .with_project(ProjectTree::open(dir.path()).unwrap())
        };
        assert!(!open().editor().relative_numbers());
        open().press("<Esc> uL");
        assert!(open().editor().relative_numbers(), "kept by the project");
    }

    #[test]
    fn a_project_opens_with_the_settings_it_keeps() {
        let dir = crate::testing::TempDir::new("settings-open");
        std::fs::create_dir_all(dir.path().join(".yked")).unwrap();
        std::fs::write(
            dir.path().join(".yked/settings"),
            "whitespace = true\nrelative_numbers = true\n",
        )
        .unwrap();
        let session = Session::new(Editor::for_test(Buffer::from_text("a")))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        assert!(session.editor().shows_whitespace());
        assert!(session.editor().relative_numbers());
    }

    #[test]
    fn the_tree_shows_what_the_project_settings_allow() {
        let dir = crate::testing::TempDir::new("settings-tree");
        std::fs::write(dir.path().join(".secret"), "x\n").unwrap();
        std::fs::create_dir_all(dir.path().join(".yked")).unwrap();
        std::fs::write(dir.path().join(".yked/settings"), "shows_hidden = true\n").unwrap();
        let session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        let shown: Vec<&str> = session
            .project()
            .unwrap()
            .entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(shown.contains(&".secret"), "{shown:?}");
    }

    #[test]
    fn a_view_toggle_is_kept_and_comes_back_next_run() {
        let dir = crate::testing::TempDir::new("settings-toggle");
        let mut session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        session.press("<Esc> uW");
        assert!(session.editor().shows_whitespace());
        let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
        assert!(kept.contains("whitespace = true"), "{kept}");
        let again = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        assert!(again.editor().shows_whitespace());
    }

    #[test]
    fn the_tree_filter_toggle_is_kept() {
        let dir = crate::testing::TempDir::new("settings-filter-keep");
        let mut session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        session.press("H");
        let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
        assert!(kept.contains("shows_hidden = true"), "{kept}");
    }

    #[test]
    fn the_settings_panel_toggles_and_keeps() {
        let dir = crate::testing::TempDir::new("settings-panel");
        let mut session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        session.press("<Esc> us");
        assert!(matches!(session.popup(), Some(Popup::Settings(_))));
        // the first row is relative line numbers, off: Enter turns it on and keeps it
        session.press("<CR>");
        assert!(session.editor().relative_numbers());
        let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
        assert!(kept.contains("relative_numbers = true"), "{kept}");
        // down to whitespace, off: Enter turns it on
        session.press("<Down>");
        session.press("<CR>");
        assert!(session.editor().shows_whitespace());
        // and the panel draws the new state
        session.press("<Up>");
        session.press("<CR>");
        assert!(!session.editor().relative_numbers());
        session.press("<Esc>");
        assert!(session.popup().is_none());
    }

    #[test]
    fn j_and_k_move_in_the_settings_panel() {
        let mut session = Session::new(Editor::for_test(Buffer::default()));
        session.press("<Esc> us");
        let selected = |session: &Session| match session.popup() {
            Some(Popup::Settings(panel)) => panel.selected(),
            _ => panic!("the settings panel closed"),
        };
        session.press("jj");
        assert_eq!(selected(&session), Some(Setting::AutoPairs));
        session.press("k");
        assert_eq!(selected(&session), Some(Setting::Whitespace));
        // past the toggles: the theme's row
        session.press("jjjjjj");
        assert_eq!(selected(&session), None);
    }

    #[test]
    fn the_theme_row_opens_a_picker_that_takes_the_theme() {
        // the theme is process-wide: the default goes back even when the test fails
        struct DefaultBack;
        impl Drop for DefaultBack {
            fn drop(&mut self) {
                crate::ui::theme::set(crate::ui::palettes::standard());
            }
        }
        let _back = DefaultBack;
        let dir = crate::testing::TempDir::new("settings-theme-picker");
        let mut session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        session.press("<Esc> us");
        // down past the five toggles to the theme's row; Enter opens the picker
        session.press("<Down><Down><Down><Down><Down><CR>");
        assert!(matches!(session.popup(), Some(Popup::Theme(_))));
        // the screen has the selected theme's colours until Esc puts the kept one back
        let active = || crate::ui::theme::active().name;
        session.press("<Down>");
        assert_eq!(active(), "catppuccin-latte");
        assert_eq!(session.settings().theme(), "graphite");
        session.press("<Esc>");
        assert_eq!(active(), "graphite");
        session.press("<Down><Down><Down><Down><Down><CR>");
        // typing narrows the list; Enter takes the theme and goes back to the settings
        session.press("nord");
        session.press("<CR>");
        assert_eq!(session.settings().theme(), "nord");
        assert_eq!(crate::ui::theme::active().name, "nord");
        assert!(matches!(session.popup(), Some(Popup::Settings(_))));
        let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
        assert!(kept.contains("theme = nord"), "{kept}");
        // Esc from the picker also goes back to the settings, and from there out
        session.press("<Down><Down><Down><Down><Down><CR>");
        assert!(matches!(session.popup(), Some(Popup::Theme(_))));
        session.press("<Esc>");
        assert!(matches!(session.popup(), Some(Popup::Settings(_))));
        session.press("<Esc>");
        assert!(session.popup().is_none());
    }

    #[test]
    fn the_global_settings_apply_under_the_project_ones() {
        let dir = crate::testing::TempDir::new("settings-global");
        std::fs::write(dir.path().join("global-settings"), "whitespace = true\n").unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let session = Session::new(Editor::for_test(Buffer::default()))
            .with_global_settings(dir.path().join("global-settings"))
            .with_project(ProjectTree::open(&root).unwrap());
        assert!(session.editor().shows_whitespace());
    }

    #[test]
    fn the_settings_command_opens_the_panel() {
        let dir = crate::testing::TempDir::new("settings-cmd");
        let mut session = Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap());
        session.press(":settings<CR>");
        assert!(matches!(session.popup(), Some(Popup::Settings(_))));
    }

    /// A session on the repository `dir` with `buffer` open, once git's first status is in.
    fn on_repository(dir: &std::path::Path, buffer: Buffer) -> Session {
        let mut session = Session::new(Editor::for_test(buffer))
            .with_project(ProjectTree::open(dir).unwrap())
            .with_git();
        session.wait_for_background();
        session
    }

    fn open_file(session: &Session) -> Option<String> {
        let path = session.editor().buffer().path()?;
        Some(path.file_name()?.to_string_lossy().into_owned())
    }

    #[test]
    fn the_tree_starts_on_the_open_file() {
        let (_session, root) = on_folder("tree-start", "");
        let editor = Editor::for_test(Buffer::open(&root.join("docs/guide.md")).unwrap());
        let session = Session::new(editor).with_project(ProjectTree::open(&root).unwrap());
        let tree = session.project().unwrap();
        assert_eq!(
            tree.selected_entry().unwrap().path,
            root.join("docs/guide.md")
        );
    }

    #[test]
    fn files_are_added_renamed_and_deleted_from_the_tree() {
        let (mut session, root) = on_folder("file-ops", "");
        let selected = |session: &Session| {
            let tree = session.project().unwrap();
            tree.selected_entry().unwrap().path.clone()
        };

        // `a` on the docs folder: a file in a new folder there, selected once made
        session.press("a");
        assert!(matches!(session.popup(), Some(Popup::File(_))));
        session.press("src/x.rs<CR>");
        assert!(root.join("docs/src/x.rs").is_file());
        assert!(session.popup().is_none());
        assert_eq!(session.focus(), Focus::Project);
        assert_eq!(selected(&session), root.join("docs/src/x.rs"));
        assert_eq!(session.editor().status(), Some("Created docs/src/x.rs"));
        // on a file: beside it; a name ending in / is a folder
        session.press("anew/<CR>");
        assert!(root.join("docs/src/new").is_dir());
        // a name taken keeps the dialog open to type another
        session.press("Ganotes.txt<CR>");
        assert!(session.popup().is_some());
        let status = session.editor().status().unwrap_or_default();
        assert!(status.contains("already exists"), "{status}");
        session.press("<Esc>");
        assert_eq!(session.focus(), Focus::Project);

        // an open file with unsaved changes follows its rename
        session.press("lAhi<Esc> er<C-u>renamed.md<CR>");
        let renamed = root.join("renamed.md");
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "note\n");
        assert_eq!(session.editor().buffer().path(), Some(renamed.as_path()));
        assert_eq!(session.editor().buffer().line(0).to_string(), "notehi");
        assert_eq!(selected(&session), renamed);

        // deleting asks first; Esc keeps it, Enter deletes it and closes its tab
        session.press("d<Esc>");
        assert!(renamed.exists());
        session.press("d<CR>");
        assert!(!renamed.exists());
        assert_eq!(session.editor().buffer().path(), None, "its tab closed");
        assert_eq!(session.editor().status(), Some("Deleted renamed.md"));
        // a folder goes with what is in it
        session.press("ggd<CR>");
        assert!(!root.join("docs").exists());
    }

    #[test]
    fn a_copied_item_is_pasted_once_then_left_alone() {
        let (mut session, root) = on_folder("copy-paste", "");
        session.press("p");
        assert_eq!(
            session.editor().status(),
            Some("project: nothing copied or cut yet")
        );

        // `y` on notes.txt copies it
        session.press("jy");
        assert_eq!(session.editor().status(), Some("Copied notes.txt"));

        // pasting onto the same folder asks for a name, proposed as notes-new.txt; Esc
        // cancels and nothing is made
        session.press("p");
        let Some(Popup::File(dialog)) = session.popup() else {
            panic!("the new-name dialog is open");
        };
        assert_eq!(dialog.text(), Some("notes-new.txt"));
        session.press("<Esc>");
        assert!(!root.join("notes-new.txt").exists(), "Esc cancels it");

        // cancelling ends the paste too: the item is not waiting anymore
        session.press("p");
        assert_eq!(
            session.editor().status(),
            Some("project: nothing copied or cut yet")
        );

        // copy again and paste into a free spot: once, and selected where it landed
        session.press("y");
        session.press("kp");
        assert!(root.join("docs/notes.txt").is_file());
        assert!(
            root.join("notes.txt").is_file(),
            "a copy keeps the original"
        );
        assert_eq!(
            session.editor().status(),
            Some("Copied notes.txt to docs/notes.txt")
        );
        assert_eq!(
            session.project().unwrap().selected_entry().unwrap().path,
            root.join("docs/notes.txt")
        );

        // pasted once: the item is not waiting anymore
        session.press("p");
        assert_eq!(
            session.editor().status(),
            Some("project: nothing copied or cut yet")
        );
    }

    #[test]
    fn a_cut_pasted_onto_a_taken_name_moves_it_under_the_new_one() {
        let (mut session, root) = on_folder("cut-paste-new", "");
        session.press("jx");
        session.press("p");
        let Some(Popup::File(dialog)) = session.popup() else {
            panic!("the new-name dialog is open");
        };
        assert_eq!(dialog.text(), Some("notes-new.txt"));
        // typing another name is allowed
        session.press("<C-u>kept.txt<CR>");
        assert!(!root.join("notes.txt").exists(), "it moved");
        assert_eq!(
            std::fs::read_to_string(root.join("kept.txt")).unwrap(),
            "note\n"
        );
        assert_eq!(
            session.editor().status(),
            Some("Renamed notes.txt to kept.txt")
        );
        // the cut is gone: pasting again has nothing to paste
        session.press("p");
        assert_eq!(
            session.editor().status(),
            Some("project: nothing copied or cut yet")
        );
    }

    #[test]
    fn a_cut_item_is_moved_and_not_left_behind() {
        let (mut session, root) = on_folder("cut-paste", "");
        session.press("jx");
        assert_eq!(session.editor().status(), Some("Cut notes.txt"));
        session.press("kp");
        assert!(!root.join("notes.txt").exists(), "moved, not copied");
        assert!(root.join("docs/notes.txt").is_file());
        assert_eq!(
            session.editor().status(),
            Some("Renamed notes.txt to docs/notes.txt")
        );
        // the cut is gone: pasting again has nothing to paste
        session.press("p");
        assert_eq!(
            session.editor().status(),
            Some("project: nothing copied or cut yet")
        );
    }

    #[test]
    fn new_and_renamed_files_stay_inside_the_project() {
        let (mut session, root) = on_folder("file-escape", "");
        let outside = root.with_extension("escaped");
        let _ = std::fs::remove_file(&outside);
        let name = outside.file_name().unwrap().to_string_lossy().into_owned();
        // `a` on docs/: two folders up is beside the project, an absolute path anywhere
        for typed in [format!("../../{name}"), outside.display().to_string()] {
            session.press(&format!("a{typed}<CR>"));
            assert!(!outside.exists(), "made outside: {typed}");
            let status = session.editor().status().unwrap_or_default();
            assert!(status.contains("outside the project"), "{status}");
            assert!(
                session.popup().is_some(),
                "the dialog stays to type another"
            );
            session.handle_key(Key::plain(KeyCode::Esc));
        }
        // a rename can't move a file out either
        session.press(&format!("Gr<C-u>../{name}<CR>"));
        assert!(!outside.exists() && root.join("notes.txt").exists());
    }

    #[test]
    fn the_tree_follows_the_current_file_and_u_reads_it_again() {
        let (mut session, root) = on_folder("follow", "");
        let selected = |session: &Session| {
            let tree = session.project().unwrap();
            tree.selected_entry().unwrap().path.clone()
        };
        let guide = root.join("docs/guide.md");
        session.press(&format!("<Esc>:e {}<CR>", guide.display()));
        assert_eq!(
            selected(&session),
            guide,
            "its folder opened, the file selected"
        );

        // hidden, it doesn't follow; shown again, it finds the file
        session.press(" e e");
        assert!(session.project().is_none());
        let notes = root.join("notes.txt");
        session.press(&format!(":e {}<CR>", notes.display()));
        session.press(" e");
        assert_eq!(selected(&session), notes);

        // `u`: files made outside show at once
        std::fs::write(root.join("fresh.txt"), "").unwrap();
        session.press("u");
        let tree = session.project().unwrap();
        assert!(tree.entries().iter().any(|entry| entry.name == "fresh.txt"));
    }

    #[test]
    fn ctrl_z_in_the_tree_asks_to_suspend_and_keeps_the_tree_focused() {
        let (mut session, _root) = on_folder("suspend", "<C-z>");
        assert_eq!(session.focus(), Focus::Project);
        assert!(session.editor_mut().take_suspend());
    }

    #[test]
    fn the_leader_shows_its_guide_after_a_pause() {
        let (mut session, _root) = on_folder("which-key", "<Esc> ");
        let later = Instant::now() + which_key::DELAY;
        assert_eq!(session.which_key(Instant::now()), None, "not at once");
        let wait = session.which_key_wait(Instant::now()).unwrap();
        assert!(wait <= which_key::DELAY);
        let guide = session.which_key(later).expect("after the pause");
        assert_eq!(guide.typed, "<Space>");
        assert_eq!(
            session.which_key_wait(later),
            None,
            "nothing left to wait for"
        );

        // a group shows what follows it; <Esc> drops the keys and the guide
        session.handle_key(Key::char('g'));
        assert_eq!(session.which_key(later).unwrap().typed, "<Space>g");
        session.handle_key(Key::plain(KeyCode::Esc));
        assert_eq!(session.which_key(later), None);
        assert_eq!(session.which_key_wait(Instant::now()), None);

        // other keys have no guide
        session.handle_key(Key::char('g'));
        assert_eq!(session.which_key(later), None);
    }

    #[test]
    fn a_click_in_the_leaders_guide_types_its_key() {
        let (mut session, _root) = on_folder("which-key-click", "<Esc> ");
        assert_eq!(session.focus(), Focus::Editor);
        let later = Instant::now() + which_key::DELAY;
        let guide = session.which_key(later).unwrap();
        let project = guide
            .items
            .iter()
            .position(|item| item.label == "Project Tree")
            .unwrap();
        session.handle_mouse(MouseKind::Press, MouseTarget::WhichKey(project), later, 10);
        assert_eq!(session.focus(), Focus::Project, "<Space>e focuses the tree");
        assert!(session.pending().is_empty());

        // a click anywhere else drops the keys
        session.handle_key(Key::char(' '));
        let later = Instant::now() + which_key::DELAY;
        assert!(session.which_key(later).is_some());
        session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, later, 10);
        assert!(session.pending().is_empty());
        assert_eq!(session.which_key(later), None);
    }

    #[test]
    fn files_added_outside_show_up_in_the_tree() {
        let (mut session, root) = on_folder("tree-watch", "");
        assert!(
            session.is_watching(),
            "the event loop wakes up for the tree"
        );
        std::fs::create_dir_all(root.join("docs/guides")).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let has_it = |session: &Session| {
            let tree = session.project().unwrap();
            tree.entries().iter().any(|entry| entry.name == "docs")
        };
        while !has_it(&session) && Instant::now() < deadline {
            session.tick();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(has_it(&session));
    }

    #[test]
    fn a_folder_opens_with_the_tree_focused() {
        let (session, _root) = on_folder("start", "");
        assert_eq!(session.focus(), Focus::Project);
        assert_eq!(session.input_mode(), Mode::ProjectTree);
        assert_eq!(session.project().unwrap().entries().len(), 2);
    }

    #[test]
    fn opening_a_file_from_the_tree_focuses_the_editor() {
        let (session, _root) = on_folder("open", "jl");
        assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
        assert_eq!(session.focus(), Focus::Editor);
        assert_eq!(session.editor().tabs().0.len(), 1);

        // into a folder and to the file inside it, which opens in a second tab
        let (session, _root) = on_folder("open", "jl<C-h>kll<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        assert_eq!(session.editor().tabs().0.len(), 2);
    }

    #[test]
    fn tree_keys_do_not_reach_the_editor() {
        let (session, _root) = on_folder("keys", "jlx<C-h>dd");
        // `x` deleted in the editor; `dd` in the tree did nothing
        assert_eq!(session.editor().buffer().line(0).to_string(), "ote");
    }

    #[test]
    fn leader_e_and_alt_1_show_hide_and_focus_the_tree() {
        let (session, _root) = on_folder("toggle", " e");
        assert!(session.project().is_none());
        assert_eq!(session.focus(), Focus::Editor);

        let (session, _root) = on_folder("toggle", " e e");
        assert!(session.project().is_some());
        assert_eq!(session.focus(), Focus::Project);

        // shown but unfocused: the toggle focuses it rather than hiding it
        let (session, _root) = on_folder("toggle", "<Esc> e");
        assert!(session.project().is_some());
        assert_eq!(session.focus(), Focus::Project);

        // Alt-1 is not a key for it any more
        let (session, _root) = on_folder("toggle", "<Esc><M-1>");
        assert_eq!(session.focus(), Focus::Editor);

        let (session, _root) = on_folder("toggle", "q");
        assert!(session.project().is_none());
    }

    #[test]
    fn ctrl_h_moves_left_through_windows_then_into_the_tree() {
        let (session, _root) = on_folder("windows", "jl<C-w>v<C-h>");
        assert_eq!(session.focus(), Focus::Editor);
        let left = session.editor().layout().windows()[0];
        assert_eq!(session.editor().active_window(), left);

        let (session, _root) = on_folder("windows", "jl<C-w>v<C-h><C-h>");
        assert_eq!(session.focus(), Focus::Project);
    }

    #[test]
    fn ctrl_v_and_ctrl_s_open_the_tree_file_in_a_split() {
        let (session, _root) = on_folder("split-open", "j<C-v>");
        let editor = session.editor();
        assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
        assert_eq!(session.focus(), Focus::Editor);
        assert!(matches!(
            editor.layout(),
            Layout::Split { vertical: true, .. }
        ));
        assert_eq!(editor.active_window(), editor.layout().windows()[1]);
        // only the opened file, not the tabs of the window it split from
        assert_eq!(editor.tabs().0.len(), 1);

        let (session, _root) = on_folder("split-open", "j<C-s>");
        let editor = session.editor();
        assert!(matches!(
            editor.layout(),
            Layout::Split {
                vertical: false,
                ..
            }
        ));

        // a folder just expands
        let (session, _root) = on_folder("split-open", "<C-v>");
        assert_eq!(session.editor().layout().windows().len(), 1);
        assert_eq!(session.project().unwrap().entries().len(), 3);
    }

    #[test]
    fn the_gutter_follows_edits_and_bracket_h_jumps_between_changes() {
        let committed = "a\nb\nc\nd\ne\nf\n";
        let dir = crate::testing::git_repository("hunks", &[("f.txt", committed)]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
        // the first line changed, a line added after the fourth, the last one deleted
        session.press("<Esc>ccA<Esc>jjjoNEW<Esc>jjdd");
        session.update_line_changes();
        let path = dir.join("f.txt");
        let kinds: Vec<_> = session
            .line_changes()
            .unwrap()
            .of(&path)
            .iter()
            .map(|hunk| (hunk.lines.clone(), hunk.kind))
            .collect();
        use crate::git::HunkKind::*;
        assert_eq!(kinds, [(0..1, Modified), (4..5, Added), (6..6, Deleted)]);

        let line = |session: &Session| session.editor().cursor().pos.line;
        session.press("gg]h");
        assert_eq!(line(&session), 4);
        session.press("]h");
        assert_eq!(
            line(&session),
            5,
            "a deletion at the end lands on the last line"
        );
        session.press("[h[h");
        assert_eq!(line(&session), 0);
        session.press("[h");
        assert_eq!(line(&session), 5, "wraps around to the last change");
    }

    #[test]
    fn hunk_keys_jump_to_the_ends_select_a_change_and_preview_it() {
        let committed = "a\nb\nc\nd\ne\nf\n";
        let dir = crate::testing::git_repository("hunk-keys", &[("f.txt", committed)]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
        // the second line changed, two lines added after the fourth
        session.press("<Esc>jccB<Esc>jjoX<CR>Y<Esc>");
        let line = |session: &Session| session.editor().cursor().pos.line;
        session.press("gg]H");
        assert_eq!(line(&session), 4, "]H: the last change");
        session.press("[H");
        assert_eq!(line(&session), 1, "[H: the first change");
        // ih: the changed lines, whole
        session.press("5Gdih");
        assert_eq!(session.editor().buffer().text(), "a\nB\nc\nd\ne\nf");
        session.press("u6Gvih");
        assert_eq!(session.editor().mode(), Mode::VisualLine);
        session.press("d");
        assert_eq!(session.editor().buffer().text(), "a\nB\nc\nd\ne\nf");
        session.press("u1Gdih");
        assert_eq!(
            session.editor().buffer().line_count(),
            8,
            "no change on the line"
        );
        // <Space>ghp: the diff, at the change under the cursor
        session.press("5G ghp");
        assert_eq!(session.input_mode(), Mode::DiffView);
        let view = session.diff_view().unwrap();
        assert_eq!(
            view.current_block().map(|block| block.new.clone()),
            Some(4..6)
        );
    }

    #[test]
    fn the_commit_window_commits_ticked_files_with_the_typed_message() {
        let dir = crate::testing::git_repository("commit-window", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        let mut session = on_repository(&dir, Buffer::default());

        session.press(" gc");
        assert_eq!(session.input_mode(), Mode::CommitFiles);
        assert!(
            session.project().is_some(),
            "a dialog over the tree, which stays"
        );
        // Esc: the message's Normal mode, then the file list; Esc again closes the dialog,
        // keeping what was typed; focus goes back to the tree
        session.press("iAdd new<Esc><Esc><Esc>");
        assert!(session.commit_panel().is_none());
        assert_eq!(session.focus(), Focus::Project);
        // tick the unversioned file too, finish the message and commit with `c`
        session.press(" gcj i<CR><CR>With a body<C-c>");
        session.wait_for_background();
        assert_eq!(
            session.editor().status(),
            Some("Committed 2 files: Add new")
        );
        assert!(session.commit_panel().is_none(), "committing closes it");
        assert_eq!(git::status(&dir).unwrap().changes(), []);
        assert_eq!(
            git::last_message(&dir).as_deref(),
            Some("Add new\n\nWith a body")
        );

        // a click outside closes it
        session.press(" gc");
        session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, Instant::now(), 10);
        assert!(session.commit_panel().is_none());
    }

    #[test]
    fn an_undone_commit_and_a_deleted_file_leave_the_commit_window() {
        let dir = crate::testing::git_repository("commit-undone-deleted", &[("a.txt", "a\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        let listed = |session: &Session| -> Vec<String> {
            session
                .commit_panel()
                .unwrap()
                .rows()
                .iter()
                .map(|change| {
                    change
                        .path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        };

        // a new file made in the Project tree, committed, and that commit undone in the Git panel
        session.press("anew.txt<CR>");
        session.press(" gcj ithe bad one<C-c>");
        session.wait_for_background();
        assert_eq!(git::last_message(&dir).as_deref(), Some("the bad one"));
        session.press(" gg <CR><Esc>");
        session.wait_for_background();
        assert_eq!(git::last_message(&dir).as_deref(), Some("start"));

        // undone, its changes come back: the file is offered for a commit
        session.press(" gc");
        assert_eq!(listed(&session), ["new.txt"]);
        // deleted in the Project tree, so nothing of it is left
        session.press("<Esc> ed<CR>");
        assert!(!dir.join("new.txt").exists(), "the tree deleted it");
        session.wait_for_background();

        session.press(" gc");
        assert_eq!(
            listed(&session),
            Vec::<String>::new(),
            "a file that is not there is not offered"
        );
    }

    #[test]
    fn the_diff_viewer_opens_from_the_editor_and_the_commit_dialog() {
        let dir = crate::testing::git_repository("diff-view", &[("a.txt", "one\ntwo\n")]);
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        let sides = |session: &Session| -> Vec<(Option<String>, Option<String>)> {
            let view = session.diff_view().unwrap();
            (0..view.rows().len())
                .map(|index| {
                    let text =
                        |side: Option<crate::diff_view::Side>| side.map(|s| s.text.to_string());
                    (text(view.old_side(index)), text(view.new_side(index)))
                })
                .collect()
        };

        // the editor's unsaved text against the last commit
        session.press("<Esc>jccTWO<Esc> gd");
        assert_eq!(session.input_mode(), Mode::DiffView);
        assert_eq!(session.diff_view().unwrap().title, "a.txt");
        assert_eq!(
            sides(&session),
            [
                (Some("one".into()), Some("one".into())),
                (Some("two".into()), Some("TWO".into()))
            ]
        );
        session.press("q");
        assert!(session.diff_view().is_none());
        assert_eq!(session.focus(), Focus::Editor);

        // <CR> on a file in the Commit dialog; q goes back to the dialog
        session.press(" gc<CR>");
        assert_eq!(sides(&session), [(None, Some("new".into()))]);
        session.press("q");
        assert_eq!(session.focus(), Focus::Commit);
        assert!(session.commit_panel().is_some());
    }

    #[test]
    fn the_git_panel_shows_the_log_and_opens_commits_branches_and_the_commit_dialog() {
        let dir = crate::testing::git_repository("git-panel", &[("a.txt", "one\n")]);
        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        crate::testing::commit_all(&dir, "second");
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        let selected = |session: &Session| {
            let panel = session.git_panel().unwrap();
            panel.selected_commit().unwrap().subject.clone()
        };

        session.press("<Esc> gg");
        assert_eq!(session.input_mode(), Mode::GitPanel);
        assert_eq!(selected(&session), "second");

        // a commit's file, then its diff in that commit; q comes back to the panel
        session.press("<Tab><CR>");
        let view = session.diff_view().unwrap();
        assert_eq!(view.title, "a.txt");
        assert_eq!(view.old_side(0).unwrap().text, "one");
        assert_eq!(view.new_side(0).unwrap().text, "two");
        session.press("q");
        assert_eq!(session.input_mode(), Mode::GitPanel);

        // the filter types; <Esc> clears it
        session.press("/sta");
        assert_eq!(session.input_mode(), Mode::GitFilter);
        assert_eq!(selected(&session), "start");
        session.press("<Esc>");
        assert_eq!(session.git_panel().unwrap().shown().count(), 2);

        // the Commit dialog over the panel, and back
        session.press("c");
        assert_eq!(session.focus(), Focus::Commit);
        session.press("<Esc>");
        assert_eq!(session.focus(), Focus::Git);

        // <Space> on a branch: its actions in the Git Branches popup; checking out a new
        // branch reads the panel again
        session.press("<Tab><Tab><Tab>");
        let branches = &session.git_panel().unwrap().branches;
        let main = branches
            .rows()
            .iter()
            .position(|row| matches!(row, crate::branches::Row::Branch(_)))
            .unwrap();
        let pickable_before = branches
            .rows()
            .iter()
            .take(main)
            .filter(|row| !matches!(row, crate::branches::Row::Title(_)))
            .count();
        session.press(&"j".repeat(pickable_before));
        session.press(" ");
        assert!(matches!(session.popup(), Some(Popup::Branches(_))));
        // the current branch's first action: New Branch from it
        session.press("<CR>topic<CR>");
        assert!(session.popup().is_none());
        assert_eq!(session.focus(), Focus::Git);
        let panel = session.git_panel().unwrap();
        let (newest, _) = panel.shown().next().unwrap();
        assert_eq!(newest.refs, ["topic", "main"]);

        session.press("q");
        assert!(session.git_panel().is_none());
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn blame_shows_each_lines_commit_and_follows_edits() {
        let dir = crate::testing::git_repository("blame-keys", &[("a.txt", "one\ntwo\n")]);
        std::fs::write(dir.join("a.txt"), "one\nTWO\n").unwrap();
        crate::testing::commit_all(&dir, "change two");
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());

        let card = |session: &Session| -> String {
            let Some(Popup::Blame(card)) = session.popup() else {
                panic!("the card is open: {:?}", session.editor().status());
            };
            match &card.content {
                blame_card::Content::Commit { message, .. } => message.clone(),
                blame_card::Content::Edited(_) => "edited".to_string(),
                blame_card::Content::Loading => "loading".to_string(),
            }
        };
        session.press("<Esc>j ghb");
        assert_eq!(card(&session), "loading");
        session.wait_for_background();
        assert_eq!(card(&session), "change two");
        // y copies the hash, <CR> goes to the commit
        session.press("y");
        let status = session.editor().status().unwrap_or_default();
        assert!(status.starts_with("Copied the hash of "), "{status}");
        session.press("<CR>");
        assert!(session.popup().is_none());
        let panel = session.git_panel().unwrap();
        assert_eq!(panel.selected_commit().unwrap().subject, "change two");
        session.press("q");

        // the column: a label for each run of lines, also those typed since
        session.press(" gaOnew<Esc>");
        session.wait_for_background();
        session.update_line_changes();
        let backend = ratatui::backend::TestBackend::new(100, 6);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                let screen = crate::ui::Screen {
                    annotations: Some(session.annotations()),
                    ..crate::ui::Screen::of(session.editor())
                };
                crate::ui::render(frame, &screen);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(buffer, y);
        assert!(row(1).starts_with("▎yked  just now"), "{}", row(1));
        assert!(row(2).starts_with("▎not committed "), "{}", row(2));
        assert!(row(3).starts_with("▎t     just now"), "{}", row(3));
        assert!(row(3).contains("TWO"), "{}", row(3));

        // the card now has its blame at hand, also for the line typed
        session.press(" ghb");
        assert_eq!(card(&session), "edited");
        session.press("<CR>");
        assert!(session.diff_view().is_some());
        session.press("q");

        session.press(" ghB");
        assert!(session.annotations().is_empty(), "again: hidden");
        // hidden while git still reads: it doesn't come back
        session.press(" ga ga");
        session.wait_for_background();
        assert!(session.annotations().is_empty());
    }

    #[test]
    fn annotations_are_read_again_after_a_commit() {
        let dir = crate::testing::git_repository("blame-commit", &[("a.txt", "one\n")]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        session.press("<Esc> gaotwo<Esc>:w<CR>");
        session.wait_for_background();
        let summary = |session: &Session| {
            let blame = session.annotations().values().next().unwrap();
            blame.line(1).map(|commit| commit.summary.clone())
        };
        session.update_line_changes();
        assert_eq!(summary(&session), None);
        crate::testing::commit_all(&dir, "add two");
        let deadline = Instant::now() + Duration::from_secs(10);
        while summary(&session).is_none() && Instant::now() < deadline {
            session.tick();
            session.update_line_changes();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(summary(&session).as_deref(), Some("add two"));
    }

    #[test]
    fn blame_says_why_there_is_none() {
        let dir = crate::testing::git_repository("blame-none", &[("a.txt", "one\n")]);
        std::fs::write(dir.join("new.txt"), "new\n").unwrap();
        let mut session = on_repository(&dir, Buffer::open(&dir.join("new.txt")).unwrap());
        for keys in ["<Esc> ghb", " ga"] {
            session.press(keys);
            session.wait_for_background();
            assert!(session.popup().is_none() && session.annotations().is_empty());
            let status = session.editor().status().unwrap_or_default();
            assert!(status.starts_with("Blame: "), "{status}");
        }
    }

    #[test]
    fn changes_roll_back_from_the_editor_and_the_diff_viewer() {
        let committed = "a\nb\nc\nd\ne\n";
        let dir = crate::testing::git_repository("roll-back", &[("f.txt", committed)]);
        let session_on = |keys_typed: &str| {
            let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
            session.press(&format!("<Esc>{keys_typed}"));
            session
        };
        let text = |session: &Session| session.editor().buffer().text();
        // B on line 2, a new line after d, e deleted
        let edits = "jccB<Esc>jjoNEW<Esc>jdd";
        assert_eq!(text(&session_on(edits)), "a\nB\nc\nd\nNEW");

        // the change under the cursor only, as one undo step
        let session = session_on(&format!("{edits}ggj ghr"));
        assert_eq!(text(&session), "a\nb\nc\nd\nNEW");
        let session = session_on(&format!("{edits}ggj ghru"));
        assert_eq!(text(&session), "a\nB\nc\nd\nNEW");
        // every change
        assert_eq!(text(&session_on(&format!("{edits} ghR"))), "a\nb\nc\nd\ne");
        let session = session_on("gg ghr");
        assert_eq!(session.editor().status(), Some("No change at the cursor"));

        // in the viewer: jump to the second change, roll it back, and the view follows
        let mut session = session_on(&format!("{edits} gd]c]c>>"));
        assert_eq!(text(&session), "a\nB\nc\nd\ne");
        assert_eq!(session.diff_view().unwrap().change_count(), 1);
        session.press("q");
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn x_rolls_a_change_back_and_asks_first_on_disk() {
        let dir = crate::testing::git_repository("x-roll-back", &[("f.txt", "1\n2\n")]);
        std::fs::write(dir.join("f.txt"), "ONE\n2\n").unwrap();
        let on_disk = || std::fs::read_to_string(dir.join("f.txt")).unwrap();
        // in the editor it can be undone: at once
        let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
        session.press("<Esc> gdjx");
        assert_eq!(session.editor().buffer().line(0).to_string(), "1");
        session.press("qu");
        // on disk: x asks, any key but x keeps the change
        session.press(" gc<CR>jx");
        assert!(session.diff_view().unwrap().is_asking);
        session.press("<Esc>");
        let view = session
            .diff_view()
            .expect("the question closes, not the diff");
        assert!(!view.is_asking);
        assert_eq!(on_disk(), "ONE\n2\n");
        session.press("xx");
        assert_eq!(on_disk(), "1\n2\n");
        // the keys along the bottom are clickable
        let close = MouseTarget::Key(Key::plain(KeyCode::Esc));
        session.handle_mouse(MouseKind::Press, close, Instant::now(), 10);
        assert!(session.diff_view().is_none());
    }

    #[test]
    fn a_twice_aborts_a_merge() {
        let dir = crate::testing::git_repository("merge-abort", &[("a.txt", "a\n")]);
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
        crate::testing::commit_all(&dir, "theirs");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "yours\n").unwrap();
        crate::testing::commit_all(&dir, "yours");
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gbother ma");
        let text = || std::fs::read_to_string(dir.join("a.txt")).unwrap();
        assert!(text().contains("<<<<<<<"), "not before the second a");
        session.press("a");
        assert!(session.popup().is_none());
        assert_eq!(text(), "yours\n");
    }

    #[test]
    fn leaving_a_merge_with_choices_made_asks_first() {
        let dir = crate::testing::git_repository(
            "merge-leave",
            &[("a.txt", "a\nb\nc\n"), ("b.txt", "b\n")],
        );
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
        std::fs::write(dir.join("b.txt"), "theirs\n").unwrap();
        crate::testing::commit_all(&dir, "theirs");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
        std::fs::write(dir.join("b.txt"), "yours\n").unwrap();
        crate::testing::commit_all(&dir, "yours");
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gbother m");
        let conflicts = |session: &Session| -> Vec<(String, Option<&'static str>)> {
            let Some(Popup::Conflicts(conflicts)) = session.popup() else {
                panic!("the Conflicts dialog is open");
            };
            assert_eq!(conflicts.sides.what, "merging other into main");
            let rows = conflicts.rows().iter();
            rows.map(|row| (row.detail.clone(), row.resolved)).collect()
        };
        let one = || "1 conflict".to_string();
        assert_eq!(conflicts(&session), [(one(), None), (one(), None)]);

        // nothing chosen yet: q just leaves
        session.press("<CR>q");
        assert!(session.merge_view().is_none());
        session.press("<CR>");
        let sides = &session.merge_view().unwrap().sides;
        assert_eq!(
            (sides.yours.as_str(), sides.theirs.as_str()),
            ("main", "other")
        );
        // the wheel scrolls it, not the list behind it
        session.handle_mouse(
            MouseKind::ScrollDown,
            MouseTarget::PopupRow(0),
            Instant::now(),
            10,
        );
        assert!(session.merge_view().unwrap().top.get() > 0);
        session.press("tq");
        assert!(session.merge_view().unwrap().is_leaving);
        session.press("<Esc>");
        let view = session.merge_view().expect("<Esc> stays");
        assert_eq!((view.is_leaving, view.unresolved_count()), (false, 0));
        session.press("q<CR>");
        assert!(session.merge_view().is_none(), "<CR> leaves");
        let marked = std::fs::read_to_string(dir.join("a.txt")).unwrap();
        assert!(marked.contains("<<<<<<<"), "nothing was saved");

        // u takes a choice back; <CR> saves once all are made
        session.press("<CR>yu<CR>");
        assert!(session.merge_view().is_some(), "a conflict is left");
        session.press("b<CR>");
        assert!(session.merge_view().is_none());
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "a\nYOURS\nTHEIRS\nc\n"
        );
        // `a` asks before it aborts; another key takes the question back
        let is_asking = |session: &Session| matches!(session.popup(), Some(Popup::Conflicts(list)) if list.is_aborting);
        session.press("a");
        assert!(is_asking(&session));
        session.press("<Esc>");
        assert!(!is_asking(&session) && session.popup().is_some());
        // the resolved file stays listed; the next one is selected
        assert_eq!(
            conflicts(&session),
            [(one(), Some("merged")), (one(), None)]
        );
        session.press("t");
        assert!(session.commit_panel().is_some(), "on to the commit");
        assert_eq!(
            std::fs::read_to_string(dir.join("b.txt")).unwrap(),
            "theirs\n"
        );
    }

    #[test]
    fn only_the_ticked_changes_of_a_file_are_committed() {
        let committed = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let dir = crate::testing::git_repository("partial-commit", &[("f.txt", committed)]);
        let edited = "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n";
        std::fs::write(dir.join("f.txt"), edited).unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        // second change out, then commit
        session.press(" gc<Tab>j <Tab>Change one<Esc><Esc>c");
        session.wait_for_background();
        assert_eq!(
            session.editor().status(),
            Some("Committed 1 file: Change one")
        );
        let at_head = git::run(&dir, &["show", "HEAD:f.txt"]).unwrap();
        assert_eq!(
            String::from_utf8(at_head).unwrap(),
            "ONE\n2\n3\n4\n5\n6\n7\n8\n9\n"
        );
        assert_eq!(std::fs::read_to_string(dir.join("f.txt")).unwrap(), edited);
    }

    #[test]
    fn double_greater_in_the_commit_dialogs_diff_rolls_back_on_disk() {
        let committed = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let dir = crate::testing::git_repository("disk-roll-back", &[("f.txt", committed)]);
        std::fs::write(dir.join("f.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n").unwrap();
        let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
        // the file's diff from the Commit dialog: the file on disk, not the editor's text
        session.press("<Esc> gc<CR>]c>>");
        let on_disk = std::fs::read_to_string(dir.join("f.txt")).unwrap();
        assert_eq!(on_disk, "1\n2\n3\n4\n5\n6\n7\n8\nNINE\n");
        assert_eq!(
            session.editor().buffer().line(0).to_string(),
            "1",
            "the tab reloaded"
        );
        assert!(
            session.diff_view().unwrap().shows(&on_disk),
            "the view follows"
        );
        // back in the dialog, one change is left
        session.handle_key(Key::char('q'));
        assert_eq!(
            session
                .commit_panel()
                .unwrap()
                .preview()
                .unwrap()
                .block_count,
            1
        );
    }

    #[test]
    fn replacing_lines_keeps_the_line_endings() {
        let old = ["a".to_string()];
        assert_eq!(replace_lines("x\r\ny\r\n", 1..2, &old), "x\r\na\r\n");
        assert_eq!(
            replace_lines("x\ny", 1..2, &old),
            "x\na",
            "no final line break"
        );
        assert_eq!(
            replace_lines("x\n", 1..1, &old),
            "x\na\n",
            "a line put back"
        );
    }

    #[test]
    fn single_lines_of_a_change_are_committed() {
        let dir = crate::testing::git_repository("line-commit", &[("f.txt", "1\n2\n3\n")]);
        let edited = "1\nTWO\nnew\n3\n";
        std::fs::write(dir.join("f.txt"), edited).unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        // the change: 2 removed, TWO and new added; line by line from the 2 down to "new"
        session.press(" gc<Tab>vjj ");
        let panel = session.commit_panel().unwrap();
        assert_eq!(
            panel.file_tick(&dir.join("f.txt")),
            crate::commit::Tick::Some
        );
        // a click on a line's tick column ticks it too: "new" in and out again
        let line = panel.diff.current_line().unwrap();
        let click = MouseTarget::CommitDiffLine {
            line,
            on_tick: true,
        };
        for _ in 0..2 {
            session.handle_mouse(MouseKind::Press, click, Instant::now(), 10);
        }
        session.press("iJust TWO<Esc><Esc>c");
        session.wait_for_background();
        let at_head = git::run(&dir, &["show", "HEAD:f.txt"]).unwrap();
        assert_eq!(String::from_utf8(at_head).unwrap(), "1\nTWO\n3\n");
        assert_eq!(std::fs::read_to_string(dir.join("f.txt")).unwrap(), edited);
    }

    #[test]
    fn dragging_a_git_panel_divider_resizes_its_panes() {
        use MouseKind::*;
        let dir = crate::testing::git_repository("panel-drag", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg");
        let body = ratatui::layout::Rect::new(1, 3, 148, 32);
        let sizes = |session: &Session| {
            let areas = session.git_panel().unwrap().areas(body);
            (areas.branches.unwrap().width, areas.log.unwrap().height)
        };
        let mouse = |session: &mut Session, kind, divider, at| {
            let target = MouseTarget::GitEdge { divider, at };
            session.handle_mouse(kind, target, Instant::now(), 10);
        };
        assert_eq!(sizes(&session), (30, 14));
        for (divider, from, to) in [(Divider::Branches, 31, 45), (Divider::Commit, 17, 23)] {
            mouse(&mut session, Press, divider, from);
            assert_eq!(session.resizing_git(), Some(divider));
            mouse(&mut session, Drag, divider, to);
            mouse(&mut session, Release, divider, to);
            assert_eq!(session.resizing_git(), None);
        }
        assert_eq!(sizes(&session), (44, 20), "the panes follow the mouse");
        mouse(&mut session, Drag, Divider::Branches, 5);
        assert_eq!(
            sizes(&session),
            (44, 20),
            "a drag that did not start on a divider moves nothing"
        );
    }

    #[test]
    fn force_push_from_the_panel_asks_first_and_then_sends_the_branch() {
        let (dir, _theirs) = crate::testing::git_repository_with_remote("panel-force-push");
        let bare = dir.with_extension("remote.git");
        std::fs::write(dir.join("a.txt"), "1\n2\n3\nmine\n").unwrap();
        crate::testing::commit_all(&dir, "mine");
        let mut session = on_repository(&dir, Buffer::default());
        let subjects = || {
            let said = crate::git::run(&bare, &["log", "--format=%s"]).unwrap();
            String::from_utf8(said).unwrap()
        };
        // `P` asks first, and <Esc> says no: the remote keeps what it has
        session.press(" ggP<Esc>");
        assert!(session.popup().is_none(), "one <Esc> is back at the panel");
        assert!(!subjects().contains("mine"), "nothing was sent");
        session.press("P<CR>");
        session.wait_for_background();
        assert!(subjects().contains("mine"), "{}", subjects());
    }

    #[test]
    fn clicking_add_remote_in_the_panel_picks_it_and_opens_nothing() {
        use MouseKind::*;
        let dir = crate::testing::git_repository("panel-click-operation", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg<Tab><Tab><Tab>");
        session.handle_mouse(
            Press,
            MouseTarget::GitRow {
                pane: Pane::Branches,
                // after main under its title, and the tags' title and New Tag…
                line: 5,
            },
            Instant::now(),
            10,
        );
        assert!(session.popup().is_none(), "it waits for <Enter>");
        assert_eq!(
            session.git_panel().unwrap().branches.selected_row(),
            Some(Row::AddRemote),
            "the line under the mouse is picked all the same"
        );
    }

    #[test]
    fn undoing_the_last_commit_from_the_log_keeps_its_changes() {
        let dir = crate::testing::git_repository("undo-from-log", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        crate::testing::commit_all(&dir, "added a line");
        let mut session = on_repository(&dir, Buffer::default());
        // the panel opens on the Log; <Space> asks about the commit under its cursor, Enter
        // takes Undo
        session.press(" gg <CR>");
        let subject = subject_of_head(&dir);
        assert_eq!(subject, "start", "the commit is off the branch");
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "1\n2\n",
            "its changes are here again"
        );
        assert!(session.git_panel().is_some(), "the panel stays open");
    }

    #[test]
    fn reverting_a_commit_from_the_log_leaves_it_to_be_committed() {
        let dir = crate::testing::git_repository("revert-from-log", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        crate::testing::commit_all(&dir, "added a line");
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        crate::git::run(&dir, &["add", "b.txt"]).unwrap();
        crate::testing::commit_all(&dir, "and a file");
        let mut session = on_repository(&dir, Buffer::default());
        // one line down: the older commit, which can only be reverted
        session.press(" ggj <CR>");
        assert_eq!(subject_of_head(&dir), "and a file", "nothing was committed");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n");
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b\n");
        // the Commit window is open with the change ticked and git's own message ready
        let panel = session.commit_panel().unwrap();
        assert_eq!(panel.rows().len(), 1, "the reverted file is offered");
        assert!(
            panel
                .message_box()
                .text()
                .starts_with("Revert \"added a line\""),
            "{}",
            panel.message_box().text()
        );
        // and it is the Commit window that makes the commit
        session.press("<C-c>");
        session.wait_for_background();
        assert_eq!(subject_of_head(&dir), "Revert \"added a line\"");
    }

    /// The last commit's subject, as git has it.
    fn subject_of_head(dir: &std::path::Path) -> String {
        let one = crate::git::run(dir, &["log", "-1", "--format=%s"]).unwrap();
        String::from_utf8(one).unwrap().trim().to_string()
    }

    #[test]
    fn one_esc_from_typing_a_new_name_is_back_at_the_panel() {
        let dir = crate::testing::git_repository("panel-new-names", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg<Tab><Tab><Tab>");
        // n on main, on New Tag… and on Add Remote… names one of its kind
        for (down, kind) in [("", "branch"), ("j", "tag"), ("jj", "remote")] {
            session.press(&format!("gg{down}n"));
            let Some(Popup::Branches(popup)) = session.popup() else {
                panic!("{kind}: a name is asked for");
            };
            let crate::branches::Stage::Name { naming, .. } = popup.stage() else {
                panic!("{kind}: a name is asked for");
            };
            let expected = match kind {
                "branch" => matches!(naming, crate::branches::Naming::NewBranch { .. }),
                "tag" => matches!(naming, crate::branches::Naming::NewTag { .. }),
                _ => matches!(naming, crate::branches::Naming::AddRemote),
            };
            assert!(expected, "{kind}: {naming:?}");
            session.press("na<Esc>");
            assert!(session.popup().is_none(), "{down}: one <Esc> is enough");
            assert!(
                session.git_panel().is_some(),
                "{down}: the panel stays open"
            );
            assert_eq!(session.focus(), Focus::Git, "{down}");
        }
        assert_eq!(
            crate::git::branch::branches(&dir).unwrap().len(),
            1,
            "nothing was created"
        );
    }

    #[test]
    fn one_esc_from_a_refs_actions_view_is_back_at_the_panel() {
        let dir = crate::testing::git_repository("panel-one-esc", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        // the Branches pane, narrowed to the branch, then <Space> on it
        session.press(" gg<Tab><Tab><Tab>/main<CR> ");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the branch's actions opened");
        };
        assert!(matches!(
            popup.stage(),
            crate::branches::Stage::Commands { .. }
        ));
        session.press("<Esc>");
        assert!(session.popup().is_none(), "one <Esc> is enough");
        assert!(session.git_panel().is_some(), "the panel stays open");
        assert_eq!(session.focus(), Focus::Git);
    }

    #[test]
    fn clicking_a_panel_commit_selects_it_and_a_double_click_asks_what_to_do_with_it() {
        use MouseKind::*;
        let dir = crate::testing::git_repository("panel-click-log", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        crate::testing::commit_all(&dir, "later");
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg");
        let start = Instant::now();
        let commit = MouseTarget::GitRow {
            pane: Pane::Log,
            line: 1,
        };
        session.handle_mouse(Press, commit, start, 10);
        assert!(session.popup().is_none(), "the commit shows under the log");
        let panel = session.git_panel().unwrap();
        assert_eq!(
            (panel.selected(), panel.pane),
            (1, Pane::Log),
            "under the mouse"
        );
        session.handle_mouse(Press, commit, start + Duration::from_millis(50), 10);
        // the older commit: one line down, which can't be undone
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the double click asked what to do with the commit");
        };
        assert!(matches!(
            popup.stage(),
            crate::branches::Stage::Commands {
                target: crate::branches::Target::Commit,
                ..
            }
        ));
        let labels = popup.command_labels(crate::branches::Target::Commit);
        assert!(labels.iter().all(|label| !label.starts_with("Undo")));
    }

    #[test]
    fn clicking_a_panel_ref_selects_it_and_a_double_click_shows_its_actions() {
        use MouseKind::*;
        let dir = crate::testing::git_repository("panel-click-ref", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg<Tab><Tab><Tab>");
        // the first branch line: after the Local group title
        let branch = MouseTarget::GitRow {
            pane: Pane::Branches,
            line: 1,
        };
        let start = Instant::now();
        session.handle_mouse(Press, branch, start, 10);
        let panel = session.git_panel().unwrap();
        assert_eq!(panel.branches.selected_row(), Some(Row::Branch(0)));
        session.handle_mouse(Press, branch, start + Duration::from_millis(50), 10);
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the double click opened its actions");
        };
        assert!(matches!(
            popup.stage(),
            crate::branches::Stage::Commands { .. }
        ));
    }

    #[test]
    fn space_on_a_filtered_ref_opens_that_ref_and_not_the_line_it_fell_on() {
        let dir = crate::testing::git_repository("refs-filter-enter", &[("a.txt", "1\n")]);
        crate::git::tag::create(&dir, "v1", "HEAD").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        // filter to the tag (its first line, where main was) and open it
        session.press(" gg<Tab><Tab><Tab>/v1<CR> ");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the tag's actions opened");
        };
        let crate::branches::Stage::Commands { target, .. } = popup.stage() else {
            panic!("one <Space> reached the actions");
        };
        assert_eq!(*target, crate::branches::Target::Tag(0));
        assert_eq!(popup.name(*target), "v1");
    }

    #[test]
    fn a_commit_is_picked_branched_from_and_looked_at_from_the_log() {
        let dir = crate::testing::git_repository("log-actions", &[("a.txt", "1\n")]);
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        git::run(&dir, &["add", "b.txt"]).unwrap();
        crate::testing::commit_all(&dir, "add b");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("c.txt"), "c\n").unwrap();
        git::run(&dir, &["add", "c.txt"]).unwrap();
        crate::testing::commit_all(&dir, "add c");
        let mut session = on_repository(&dir, Buffer::default());
        // the filter finds the other branch's commit; <Space> p picks it
        session.press(" gg/add b<CR> p");
        assert!(session.popup().is_none());
        assert_eq!(subject_of_head(&dir), "add b");
        let status = session.editor().status().unwrap_or_default();
        assert!(status.starts_with("Cherry-picked '"), "{status}");
        // n: a branch from the commit under the cursor, checked out
        session.press("/<Esc>/start<CR>nfrom-start<CR>");
        assert_eq!(git::branch::branches(&dir).unwrap()[0].name, "from-start");
        assert_eq!(subject_of_head(&dir), "start");
    }

    #[test]
    fn enter_and_esc_go_into_a_commit_and_back_out() {
        let dir = crate::testing::git_repository("panel-steps", &[("src/a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        let pane = |session: &Session| session.git_panel().unwrap().pane;
        session.press(" gg<CR>");
        assert_eq!(pane(&session), Pane::Files);
        // up on the folder: <CR> closes it; on the line summing up: to the whole message
        session.press("k<CR>");
        assert_eq!(
            session.git_panel().unwrap().details().unwrap().rows.len(),
            1
        );
        session.press("k<CR>");
        assert_eq!(pane(&session), Pane::Diff);
        session.press("<Esc><Esc>");
        assert_eq!(pane(&session), Pane::Log);
        session.press("<Esc>");
        assert!(session.git_panel().is_none());
        // q closes from anywhere
        session.press(" gg<CR>q");
        assert!(session.git_panel().is_none());
    }

    #[test]
    fn typing_in_the_git_panel_filters_the_refs_of_the_branches_pane() {
        let dir = crate::testing::git_repository("refs-filter-keys", &[("a.txt", "1\n")]);
        crate::git::tag::create(&dir, "v1", "HEAD").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gg<Tab><Tab><Tab>/v1");
        assert_eq!(session.input_mode(), Mode::GitFilter, "keys type");
        let panel = session.git_panel().unwrap();
        assert_eq!(panel.filtering(), Some(Pane::Branches));
        assert_eq!(panel.branches.query(), "v1");
        assert_eq!(panel.branches.rows(), [Row::Title("Tags"), Row::Tag(0)]);
        assert_eq!(panel.filter(), "", "the log's filter stays empty");
        // <Esc> clears the filter, <Esc> again closes the panel
        session.press("<Esc><Esc>");
        assert!(session.git_panel().is_none());
    }

    #[test]
    fn a_tag_marks_the_commit_under_the_cursor_of_the_git_log() {
        let dir = crate::testing::git_repository("log-tag", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        crate::testing::commit_all(&dir, "later");
        let mut session = on_repository(&dir, Buffer::default());

        session.press(" ggj");
        let at = session
            .git_panel()
            .unwrap()
            .selected_commit()
            .unwrap()
            .hash
            .clone();
        session.press("tv1.0<CR>");
        assert!(session.popup().is_none(), "the popup closed");
        let expected = format!("Tagged '{}' 'v1.0'", &at[..8]);
        assert_eq!(session.editor().status(), Some(expected.as_str()));
        let tags = git::run(&dir, &["tag", "-l"]).unwrap();
        assert_eq!(String::from_utf8(tags).unwrap().trim(), "v1.0");
        let marked = git::run(&dir, &["rev-parse", "v1.0"]).unwrap();
        assert_eq!(String::from_utf8(marked).unwrap().trim(), at);
        let head = git::run(&dir, &["rev-parse", "HEAD"]).unwrap();
        assert_ne!(
            String::from_utf8(head).unwrap().trim(),
            at,
            "an older commit than the last one was marked"
        );
    }

    #[test]
    fn a_tag_is_deleted_and_a_remote_readdressed_from_the_popup() {
        let dir = crate::testing::git_repository("tag-remote-popup", &[("a.txt", "1\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        let listed = |dir: &std::path::Path, args: &[&str]| {
            let out = git::run(dir, args).unwrap();
            String::from_utf8(out).unwrap().trim().to_string()
        };

        // New Tag, typed in the popup: the last commit gets the mark
        session.press(" gb<Tab>v2.0<CR>");
        assert_eq!(listed(&dir, &["tag", "-l"]), "v2.0");
        assert_eq!(
            session.editor().status(),
            Some("Tagged the last commit 'v2.0'")
        );

        // the tag's actions: Delete, which is asked about first
        session.press(" gb<Tab>v2.0<CR>d");
        assert_eq!(
            listed(&dir, &["tag", "-l"]),
            "v2.0",
            "the question is shown"
        );
        session.press("<CR>");
        assert_eq!(listed(&dir, &["tag", "-l"]), "");
        assert_eq!(session.editor().status(), Some("Deleted the tag 'v2.0'"));

        // Add Remote: its name, then where it is
        session.press(" gb<Tab><Tab>fork<CR>https://example.org/fork<CR>");
        assert_eq!(
            listed(&dir, &["remote"]),
            "fork",
            "{}",
            session.editor().status().unwrap_or_default()
        );
        assert_eq!(
            listed(&dir, &["config", "--get", "remote.fork.url"]),
            "https://example.org/fork"
        );
    }

    #[test]
    fn fetching_one_named_remote_runs_in_the_background() {
        let (mine, theirs) = crate::testing::git_repository_with_remote("named-fetch");
        std::fs::write(theirs.join("a.txt"), "theirs\n").unwrap();
        git::run(
            &theirs,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qam",
                "theirs",
            ],
        )
        .unwrap();
        git::run(&theirs, &["push", "-q"]).unwrap();
        let mut session = on_repository(&mine, Buffer::default());

        // the Remotes tab, filtered to 'origin': its actions, Fetch first
        session.press(" gb<Tab><Tab>origin<CR><CR>");
        assert_eq!(session.progress().map(|(name, _)| name), Some("Fetch"));
        assert!(session.popup().is_none(), "the popup steps aside");
        assert_eq!(session.focus(), Focus::Project, "focus where it was");
        session.wait_for_background();
        assert_eq!(session.editor().status(), Some("Fetched from 'origin'"));
        let subject = git::run(&mine, &["log", "-1", "--format=%s", "origin/main"]).unwrap();
        assert_eq!(String::from_utf8(subject).unwrap().trim(), "theirs");

        // the same from the Git panel's Branches pane: the panel stays open under it
        session.press(" gg<Tab><Tab><Tab>");
        while !matches!(
            session.git_panel().unwrap().branches.selected_row(),
            Some(crate::branches::Row::Remote(_))
        ) {
            session.handle_key(Key::char('j'));
        }
        session.press("<CR><CR>");
        assert_eq!(session.progress().map(|(name, _)| name), Some("Fetch"));
        assert_eq!(session.focus(), Focus::Git, "back in the Git panel");
        session.wait_for_background();
        assert!(session.git_panel().is_some(), "the panel stays");
    }

    #[test]
    fn branches_are_made_and_checked_out_from_the_popup() {
        let dir = crate::testing::git_repository("branch-popup", &[("a.txt", "main\n")]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        let current = |dir: &std::path::Path| {
            let head = git::run(dir, &["branch", "--show-current"]).unwrap();
            String::from_utf8(head).unwrap().trim().to_string()
        };

        // a name no branch has creates one
        session.press("<Esc> gbtopic<CR>");
        assert_eq!(current(&dir), "topic");
        assert_eq!(
            session.editor().status(),
            Some("Created and checked out 'topic'")
        );
        assert!(session.popup().is_none());

        // topic changes a.txt; the open file follows checkouts
        std::fs::write(dir.join("a.txt"), "topic\n").unwrap();
        git::run(
            &dir,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qam",
                "topic",
            ],
        )
        .unwrap();
        session.editor_mut().reload_changed_files();
        // Enter switches at once
        session.press(" gbmain<CR>");
        assert_eq!(current(&dir), "main");
        assert_eq!(
            session.editor().buffer().text(),
            "main",
            "the open file reloaded"
        );

        // local changes in the way: Smart Checkout is offered and carries them across
        std::fs::write(dir.join("a.txt"), "mine\n").unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        git::run(&dir, &["add", "b.txt"]).unwrap();
        session.press(" gbtopic<CR>");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the popup asks");
        };
        assert!(matches!(
            popup.stage(),
            crate::branches::Stage::Confirm { .. }
        ));
        session.press("<Esc>");
        assert_eq!(current(&dir), "main", "Esc says no");
    }

    #[test]
    fn the_branches_open_at_once_and_are_compared_in_the_background() {
        let dir = crate::testing::git_repository("branch-behind", &[("a.txt", "a\n")]);
        git::branch::new_branch(&dir, "old", "main").unwrap();
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press("<Esc> gb");
        assert!(
            session.is_busy(),
            "the screen is drawn again when it is told"
        );
        session.wait_for_background();
        assert!(!session.is_busy());
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the popup is open");
        };
        assert_eq!(popup.base(), Some("main"));
        assert_eq!(popup.distance(popup.branch(1)), Some((0, 0)));

        // pasted text is a name, whatever it has in it
        session.paste("old d");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the popup is open");
        };
        assert_eq!(popup.query(), "old d");
    }

    #[test]
    fn j_and_k_move_among_a_branchs_actions_but_type_in_the_list() {
        let dir = crate::testing::git_repository("branch-jk", &[("a.txt", "a\n")]);
        git::branch::new_branch(&dir, "jk", "main").unwrap();
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press("<Esc> gbjk jjk");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the popup is open");
        };
        let crate::branches::Stage::Commands { selected, .. } = popup.stage() else {
            panic!("jk was typed, and found the branch");
        };
        assert_eq!(*selected, 1);
    }

    #[test]
    fn an_unmerged_branch_is_deleted_only_when_confirmed() {
        let dir = crate::testing::git_repository("branch-delete", &[("a.txt", "a\n")]);
        git::branch::new_branch(&dir, "work", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "work\n").unwrap();
        git::run(
            &dir,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qam",
                "work",
            ],
        )
        .unwrap();
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        // Space on the work branch: its actions, `d` is Delete
        session.press("<Esc> gbwork d");
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("the popup asks");
        };
        assert!(matches!(
            popup.stage(),
            crate::branches::Stage::Confirm { .. }
        ));
        session.press("<CR>");
        assert_eq!(session.editor().status(), Some("Deleted branch 'work'"));
        let left = git::run(&dir, &["branch", "--list", "work"]).unwrap();
        assert!(left.is_empty());
    }

    #[test]
    fn update_project_brings_in_their_commits_and_reloads_the_file() {
        let (mine, theirs) = crate::testing::git_repository_with_remote("session-update");
        std::fs::write(theirs.join("a.txt"), "ONE\n2\n3\n").unwrap();
        let identity = [
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ];
        let mut commit = identity.to_vec();
        commit.extend(["commit", "-qam", "theirs"]);
        git::run(&theirs, &commit).unwrap();
        git::run(&theirs, &["push", "-q"]).unwrap();

        let mut session = on_repository(&mine, Buffer::open(&mine.join("a.txt")).unwrap());
        session.press("<Esc> gu");
        assert_eq!(
            session.progress().map(|(name, _)| name),
            Some("Update Project")
        );
        session.wait_for_background();
        assert_eq!(
            session.editor().status(),
            Some("Updated: 1 commit from origin/main")
        );
        assert_eq!(session.editor().buffer().line(0).to_string(), "ONE");
    }

    #[test]
    fn a_file_outside_git_changed_by_another_program_is_read_again() {
        let dir = crate::testing::TempDir::new("reload-outside-git");
        let path = dir.join("a.txt");
        std::fs::write(&path, "a\n").unwrap();
        let mut session = Session::new(Editor::for_test(Buffer::open(&path).unwrap()));
        assert!(session.is_watching());
        let ticks = |session: &mut Session, text: &str, patience: u64| {
            let deadline = Instant::now() + Duration::from_millis(patience);
            while session.editor().buffer().text() != text && Instant::now() < deadline {
                session.tick();
                std::thread::sleep(Duration::from_millis(20));
            }
            session.editor().buffer().text()
        };
        ticks(&mut session, "never", 100); // watched from the first tick on
        std::fs::write(&path, "b\n").unwrap();
        assert_eq!(ticks(&mut session, "b", 5000), "b");
        // as editors save: a new file renamed over the old one
        std::fs::write(dir.join("new"), "c\n").unwrap();
        std::fs::rename(dir.join("new"), &path).unwrap();
        assert_eq!(ticks(&mut session, "c", 5000), "c");
        // the text of a file that went stays, to be saved again
        std::fs::remove_file(&path).unwrap();
        assert_eq!(ticks(&mut session, "", 500), "c");
    }

    #[test]
    fn a_merge_stops_at_conflicts_which_are_resolved_and_committed() {
        let dir = crate::testing::git_repository("resolve", &[("a.txt", "a\nb\nc\n")]);
        let identity = [
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ];
        let commit_all = |message: &str| {
            let mut args = identity.to_vec();
            args.extend(["commit", "-qam", message]);
            git::run(&dir, &args).unwrap();
        };
        git::branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
        commit_all("theirs");
        git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
        commit_all("yours");

        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        // Space on the other branch: its actions, `m` is Merge
        session.press("<Esc> gbother m");
        let Some(Popup::Conflicts(conflicts)) = session.popup() else {
            panic!("the Conflicts dialog opens by itself");
        };
        assert_eq!(conflicts.files(), [dir.join("a.txt")]);

        // merge window: the conflict is current; take yours, then theirs too, and save
        session.press("<CR>");
        assert_eq!(session.input_mode(), Mode::MergeView);
        assert_eq!(session.merge_view().unwrap().unresolved_count(), 1);
        session.press("<C-s>");
        assert!(
            session.merge_view().is_some(),
            "not saved while a conflict is left"
        );
        session.press(">><lt><lt><C-s>");
        assert!(session.merge_view().is_none());
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "a\nYOURS\nTHEIRS\nc\n"
        );
        assert_eq!(
            session.editor().buffer().line(2).to_string(),
            "THEIRS",
            "reloaded"
        );

        // nothing left: the Commit dialog, its message the merge's
        let panel = session.commit_panel().expect("the Commit dialog opens");
        assert!(
            panel
                .message_box()
                .text()
                .starts_with("Merge branch 'other'")
        );
        session.press("c");
        session.wait_for_background();
        let parents = git::run(&dir, &["rev-list", "--parents", "-n1", "HEAD"]).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&parents).split_whitespace().count(),
            3
        );
        assert_eq!(git::merge::operation(&dir), git::merge::Operation::Other);
    }

    #[test]
    fn a_commit_runs_in_the_background_and_a_rejected_one_keeps_the_dialog() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::testing::git_repository("commit-background", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        // a pre-commit hook that says no while .git/reject exists, and otherwise waits for
        // .git/go (5 s at most)
        let hooks = dir.join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        let hook = hooks.join("pre-commit");
        let script = "#!/bin/sh\n\
            if [ -f .git/reject ]; then echo 'lint failed' >&2; exit 1; fi\n\
            i=0\n\
            while [ ! -f .git/go ] && [ $i -lt 100 ]; do sleep 0.05; i=$((i+1)); done\n";
        std::fs::write(&hook, script).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        git::run(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]).unwrap();
        std::fs::write(dir.join(".git/reject"), "").unwrap();
        let mut session = on_repository(&dir, Buffer::default());

        // the hook says no: the dialog stays, with its message, and tells why
        session.press(" gciFix<Esc><Esc>c");
        session.wait_for_background();
        let status = session.editor().status().unwrap_or_default().to_string();
        assert!(status.starts_with("Commit failed"), "{status}");
        assert!(status.contains("lint failed"), "{status}");
        let panel = session.commit_panel().expect("still open");
        assert_eq!(panel.message_box().text(), "Fix");

        // a slow hook: keys are taken while it runs, and a second commit waits its turn
        std::fs::remove_file(dir.join(".git/reject")).unwrap();
        session.press("c");
        assert_eq!(session.progress().map(|(name, _)| name), Some("Commit"));
        assert_eq!(git::last_message(&dir).as_deref(), Some("start"));
        session.press("c");
        assert_eq!(session.editor().status(), Some("Commit is still running"));
        std::fs::write(dir.join(".git/go"), "").unwrap();
        session.wait_for_background();
        assert_eq!(session.editor().status(), Some("Committed 1 file: Fix"));
        assert!(session.commit_panel().is_none(), "committing closes it");
        assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
    }

    #[test]
    fn d_in_the_commit_dialog_rolls_a_file_back_once_confirmed() {
        let dir = crate::testing::git_repository("commit-roll-back", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        // an unsaved edit in the editor goes too
        session.press("<Esc>Ax<Esc> gc");
        // Esc keeps the changes
        session.press("d");
        assert!(matches!(session.popup(), Some(Popup::File(_))));
        session.press("<Esc>");
        assert_eq!(session.focus(), Focus::Commit);
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a2\n");

        session.press("d<CR>");
        assert_eq!(session.editor().status(), Some("Rolled back a.txt"));
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
        assert_eq!(session.editor().buffer().line(0).to_string(), "a");
        assert!(!session.editor().buffer().is_dirty());
        assert_eq!(session.focus(), Focus::Commit, "back in the dialog");
        let panel = session.commit_panel().unwrap();
        let names: Vec<_> = panel
            .rows()
            .iter()
            .map(|change| change.path.clone())
            .collect();
        assert_eq!(names, [dir.join("new.txt")]);

        // an unversioned file has nothing to go back to
        session.press("d");
        assert!(session.popup().is_none());
        let status = session.editor().status().unwrap_or_default();
        assert!(status.contains("unversioned"), "{status}");
    }

    #[test]
    fn clicking_an_annotation_shows_its_commit_in_the_git_panel() {
        let dir = crate::testing::git_repository("annotation-click", &[("a.txt", "one\n")]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        crate::testing::commit_all(&dir, "add two");
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        session.press("<Esc> ghB");
        session.wait_for_background();
        let tip = session.editor().status().unwrap_or_default();
        assert!(tip.contains("click a label for its commit"), "{tip}");
        let window = session.editor().active_window();
        let target = MouseTarget::Annotation(window, 0);
        session.handle_mouse(MouseKind::Press, target, Instant::now(), 10);
        assert_eq!(session.focus(), Focus::Git);
        let panel = session.git_panel().unwrap();
        assert_eq!(panel.selected_commit().unwrap().subject, "start");
    }

    #[test]
    fn enter_on_a_branch_limits_the_git_log_to_it() {
        let dir = crate::testing::git_repository("log-branch", &[("a.txt", "a\n")]);
        let mut session = on_repository(&dir, Buffer::default());
        session.press("<Esc> gg<Tab><Tab><Tab>");
        // down the Branches pane to the first branch
        while !matches!(
            session.git_panel().unwrap().branches.selected_row(),
            Some(crate::branches::Row::Branch(_))
        ) {
            session.handle_key(Key::char('j'));
        }
        session.press("<CR>");
        assert_eq!(session.git_panel().unwrap().branch(), Some("main"));
        session.press("<CR>");
        assert_eq!(session.git_panel().unwrap().branch(), None);
    }

    thread_local! {
        static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Stands in for the browser: notes what it was asked to open.
    fn record_url(url: &str) -> std::io::Result<()> {
        OPENED.with_borrow_mut(|opened| opened.push(url.to_string()));
        Ok(())
    }

    #[test]
    fn links_open_only_web_pages_and_files_inside_the_project() {
        let base = crate::testing::TempDir::new("unsafe-links");
        std::fs::create_dir_all(base.join("project/docs")).unwrap();
        let dir = base.join("project");
        std::fs::write(base.join("outside.md"), "secret\n").unwrap();
        std::fs::write(dir.join("top.md"), "# Top\n").unwrap();
        // the absolute path outside the project is a file that exists on every system, so the
        // answer is "outside the project" and not "there is no such file"
        let outside = base.join("outside.md").display().to_string();
        let page = format!(
            "[a](evil://x) [b](file:///etc/hostname) [c]({outside}) [d](../../outside.md) [e](../top.md)\n"
        );
        std::fs::write(dir.join("docs/a.md"), page).unwrap();
        let editor = Editor::for_test(Buffer::open(&dir.join("docs/a.md")).unwrap());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
        session.open_url = record_url;
        session.press("<Esc><Tab>");
        let backend = ratatui::backend::TestBackend::new(80, 12);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
            })
            .unwrap();
        let a = dir.join("docs/a.md");
        // a scheme other than http, https or mailto is not handed to the system
        session.press("gx");
        assert!(OPENED.with_borrow(Vec::is_empty));
        assert!(
            session
                .editor()
                .status()
                .unwrap_or_default()
                .contains("evil://x")
        );
        session.press("wgx");
        assert!(
            OPENED.with_borrow(Vec::is_empty),
            "file:// is not a web page"
        );
        // files outside the project stay closed, an absolute path too
        for _ in 0..2 {
            session.press("wgx");
            assert_eq!(session.editor().buffer().path(), Some(a.as_path()));
            let status = session.editor().status().unwrap_or_default();
            assert!(status.contains("outside the project"), "{status}");
        }
        // up a folder, still inside: opens
        session.press("wgx");
        let top = dir.join("top.md");
        assert_eq!(session.editor().buffer().path(), Some(top.as_path()));
    }

    #[test]
    fn a_web_link_opens_only_when_confirmed() {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("see https://x.dev/a")));
        session.open_url = record_url;
        session.press("wgx");
        assert!(OPENED.with_borrow(Vec::is_empty));
        assert!(
            session
                .editor()
                .status()
                .unwrap_or_default()
                .starts_with("Open https://x.dev/a?"),
            "{:?}",
            session.editor().status()
        );
        // any key but `y` declines it
        session.press("n");
        assert!(OPENED.with_borrow(Vec::is_empty));
        session.press("gxy");
        assert_eq!(OPENED.with_borrow(Clone::clone), ["https://x.dev/a"]);
    }

    /// A file on disk whose unsaved text from a previous session is kept, in an editor
    /// about to open it.
    fn offering_session(dir: &crate::testing::TempDir) -> Session {
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "on disk\n").unwrap();
        crate::recovery::Recovery::new(dir.path().join("kept")).store(&file, "kept text");
        let mut editor =
            Editor::for_test(Buffer::default()).with_recovery_folder(dir.path().join("kept"));
        editor.open_file(&file);
        Session::new(editor)
    }

    #[test]
    fn y_loads_the_text_kept_from_a_previous_session() {
        let dir = crate::testing::TempDir::new("recovery-yes");
        let mut session = offering_session(&dir);
        assert!(session.editor().is_offering_recovery());
        session.press("y");
        assert!(!session.editor().is_offering_recovery());
        assert_eq!(session.editor().buffer().text(), "kept text");
        assert!(session.editor().buffer().is_dirty());
    }

    #[test]
    fn n_drops_the_text_kept_from_a_previous_session() {
        let dir = crate::testing::TempDir::new("recovery-no");
        let mut session = offering_session(&dir);
        session.press("n");
        assert!(!session.editor().is_offering_recovery());
        assert_eq!(session.editor().buffer().text(), "on disk");
        let kept = crate::recovery::Recovery::new(dir.path().join("kept"));
        assert!(!kept.has(&dir.path().join("a.txt")));
    }

    #[test]
    fn a_repository_that_can_run_programs_warns_when_it_opens() {
        let dir = crate::testing::git_repository("trust-warn", &[("a.txt", "a\n")]);
        crate::git::run(dir.path(), &["config", "core.sshCommand", "ssh"]).unwrap();
        let session = on_repository(dir.path(), Buffer::from_text("a\n"));
        let status = session.editor().status().unwrap_or_default();
        assert!(status.contains("can run programs"), "{status}");
    }

    #[test]
    fn gx_opens_the_web_address_under_the_cursor() {
        let text = "see (https://x.dev/a). or ftp://y";
        let mut session = Session::new(Editor::for_test(Buffer::from_text(text)));
        session.open_url = record_url;
        session.press("wwgxy");
        assert_eq!(OPENED.with_borrow(Clone::clone), ["https://x.dev/a"]);
        session.press("$gx");
        assert_eq!(OPENED.with_borrow(Vec::len), 1);
        assert_eq!(
            session.editor().status(),
            Some("No web address under the cursor")
        );
    }

    #[test]
    fn gf_opens_the_file_named_under_the_cursor() {
        let dir = crate::testing::TempDir::new("gf");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "mod b; // see src/b.rs, c.rs\n").unwrap();
        std::fs::write(dir.join("src/b.rs"), "b\n").unwrap();
        std::fs::write(dir.join("src/c.rs"), "c\n").unwrap();
        let open = |keys: &str| {
            let editor = Editor::for_test(Buffer::open(&dir.join("src/a.rs")).unwrap());
            let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
            // the Project tool window has focus at first
            session.press("<Esc>");
            session.press(keys);
            session
        };
        // from the project's folder, and from the file's own
        let session = open("fsWgf");
        assert_eq!(
            session.editor().buffer().path(),
            Some(dir.join("src/b.rs").as_path())
        );
        let session = open("$gf");
        assert_eq!(
            session.editor().buffer().path(),
            Some(dir.join("src/c.rs").as_path())
        );
        let session = open("gf");
        assert_eq!(
            session.editor().status(),
            Some("E447: Can't find file \"mod\" in path")
        );
        let session = open("f;lgf");
        assert_eq!(
            session.editor().status(),
            Some("E446: No file name under cursor")
        );
    }

    #[test]
    fn leader_keys_work_on_a_markdown_preview_at_the_page_s_cursor() {
        let text = "# Title\n\nfirst words\n\nsecond line\n";
        let dir = crate::testing::git_repository("preview-leader", &[("a.md", text)]);
        let changed = text.replace("second", "changed");
        std::fs::write(dir.join("a.md"), &changed).unwrap();
        let on_page = |keys: &str| {
            let mut session = on_repository(&dir, Buffer::open(&dir.join("a.md")).unwrap());
            let draw = |session: &Session| {
                let backend = ratatui::backend::TestBackend::new(60, 12);
                let mut terminal = ratatui::Terminal::new(backend).unwrap();
                terminal
                    .draw(|frame| {
                        crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
                    })
                    .unwrap();
            };
            session.press("<Esc><Tab>");
            draw(&session);
            session.press(keys);
            draw(&session);
            session
        };

        // every leader key of the text is one of the page's too
        let keymap = crate::vim::default_keymap();
        let leader = |mode: Mode| {
            let mut keys: Vec<String> = keymap
                .sequences()
                .into_iter()
                .filter(|(of, keys)| *of == mode && keys[0] == Key::char(' '))
                .map(|(_, keys)| Key::sequence_notation(&keys))
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(leader(Mode::MarkdownPreview), leader(Mode::Normal));

        assert!(matches!(on_page("  ").popup(), Some(Popup::Everywhere(_))));
        assert_eq!(text_popup(&on_page(" /")).query(), "");
        assert_eq!(on_page(" gc").focus(), Focus::Commit);

        // the word, or the selection, on the page
        for (keys, word) in [("/first<CR> sw", "first"), ("/words<CR>vll sw", "wor")] {
            let session = on_page(keys);
            assert_eq!(text_popup(&session).query(), word, "{keys}");
        }

        // git keys act on the line the page's cursor came from
        let is_edited = |keys: &str| {
            let mut session = on_page(keys);
            session.wait_for_background();
            match session.popup() {
                Some(Popup::Blame(card)) => {
                    assert!(!matches!(card.content, blame_card::Content::Loading));
                    matches!(card.content, blame_card::Content::Edited(_))
                }
                _ => panic!("the blame card is open"),
            }
        };
        assert!(is_edited("/changed<CR> ghb"));
        assert!(!is_edited("/first<CR> ghb"));
        assert_eq!(on_page("/changed<CR> ghp").focus(), Focus::Diff);
        let rolled_back = on_page("/changed<CR> ghr");
        assert_eq!(rolled_back.editor().buffer().text(), text.trim_end());
        assert!(rolled_back.editor().is_previewing());
    }

    #[test]
    fn a_place_opened_in_a_previewed_file_shows_on_its_page() {
        let dir = crate::testing::TempDir::new("preview-go-to");
        let text: String = (0..40).map(|n| format!("line {n}\n\n")).collect();
        std::fs::write(dir.join("a.md"), text).unwrap();
        let mut editor = Editor::for_test(Buffer::open(&dir.join("a.md")).unwrap());
        editor.apply(&Action::TogglePreview);
        let draw = |editor: &Editor| {
            let backend = ratatui::backend::TestBackend::new(60, 12);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| {
                    crate::ui::render(frame, &crate::ui::Screen::of(editor));
                })
                .unwrap();
            crate::testing::screen_rows(terminal.backend().buffer()).join("\n")
        };
        assert!(!draw(&editor).contains("line 30"));
        editor.go_to(Position::new(60, 0));
        assert!(draw(&editor).contains("line 30"));
        editor.apply(&Action::TogglePreview);
        assert_eq!(editor.cursor().pos, Position::new(60, 0));
    }

    #[test]
    fn closing_the_last_tab_goes_to_the_project_tree() {
        let dir = crate::testing::TempDir::new("last-tab");
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        let opened = || {
            let mut editor = Editor::for_test(Buffer::open(&dir.join("a.txt")).unwrap());
            editor.open(Buffer::open(&dir.join("b.txt")).unwrap());
            let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
            session.press("<Esc>");
            session
        };
        for close in [" bd", ":bd<CR>", ":q<CR>"] {
            let mut session = opened();
            session.press(close);
            assert_eq!(session.focus(), Focus::Editor, "{close}: a tab is left");
            session.press(close);
            assert_eq!(session.focus(), Focus::Project, "{close}");
            // and from there the tree's keys open a file again
            session.press("gg<CR>");
            assert_eq!(session.focus(), Focus::Editor, "{close}");
        }

        // a hidden tree shows again
        let mut session = opened();
        session.press(" e e bd bd");
        assert!(session.project().is_some(), "the tree shows");
        assert_eq!(session.focus(), Focus::Project);

        // a new file is for typing in, and a refused close changes nothing
        let mut session = opened();
        session.press(" bd fn");
        assert_eq!(session.focus(), Focus::Editor);
        let mut session = opened();
        session.press(" bdx bd");
        assert_eq!(session.focus(), Focus::Editor);

        // the keys left in a macro still go to the text, never to the tree
        let mut session = opened();
        session.press(" bd");
        session.editor.set_recording_macro(Some('a'), "");
        session.editor.set_recording_macro(None, " bdix<Esc>");
        session.press("@a");
        assert_eq!(session.editor().buffer().text(), "x");
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn windows_tabs_and_the_tree_are_reachable_from_a_markdown_preview() {
        let dir = crate::testing::TempDir::new("preview-windows");
        std::fs::write(dir.join("a.md"), "# A\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        let previewing = || {
            let mut editor = Editor::for_test(Buffer::open(&dir.join("b.txt")).unwrap());
            editor.open(Buffer::open(&dir.join("a.md")).unwrap());
            let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
            session.press("<Esc><Tab>");
            assert_eq!(session.input_mode(), Mode::MarkdownPreview);
            session
        };
        let shown = |session: &Session| {
            let path = session.editor().buffer().path().unwrap();
            path.file_name().unwrap().to_string_lossy().into_owned()
        };

        // a file beside the page: each key leaves the page, which stays rendered
        for (away, back) in [
            ("<C-l>", "<C-h>"),
            ("<C-w>l", "<C-w>h"),
            ("<C-w>w", "<C-w>w"),
        ] {
            let mut session = previewing();
            session.press(&format!(":vs {}<CR>", dir.join("b.txt").display()));
            session.press("<C-h>");
            assert_eq!(session.input_mode(), Mode::MarkdownPreview);
            session.press(away);
            assert_eq!(shown(&session), "b.txt", "{away}");
            assert_eq!(session.input_mode(), Mode::Normal, "{away}");
            session.press(back);
            assert_eq!(shown(&session), "a.md", "{back}");
            assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{back}");
        }

        // the tree, from the leftmost window
        for keys in ["<C-h>", " e"] {
            let mut session = previewing();
            session.press(keys);
            assert_eq!(session.focus(), Focus::Project, "{keys}");
            session.press("<C-l>");
            assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{keys}");
        }

        // the tabs of this window
        for (away, back) in [("H", "L"), ("[b", "]b")] {
            let mut session = previewing();
            session.press(away);
            assert_eq!(shown(&session), "b.txt", "{away}");
            session.press(back);
            assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{back}");
        }
    }

    #[test]
    fn links_on_a_markdown_preview_open_pages_headings_and_files() {
        let dir = crate::testing::TempDir::new("links");
        let page = "[site](https://x.dev) [b](b.md) [down](#usage)\n\n## Usage\n\ntext\n";
        std::fs::write(dir.join("a.md"), page).unwrap();
        std::fs::write(dir.join("b.md"), "# B\n").unwrap();
        let editor = Editor::for_test(Buffer::open(&dir.join("a.md")).unwrap());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
        session.open_url = record_url;
        // drawing lays the page out and notes where its links are
        let draw = |session: &Session| {
            let backend = ratatui::backend::TestBackend::new(60, 12);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| {
                    crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
                })
                .unwrap();
        };
        let page_cursor = |session: &Session| {
            let editor = session.editor();
            let content = editor.window(editor.active_window());
            content.view.preview.as_ref().unwrap().cursor.get()
        };
        session.press("<Esc><Tab>");
        draw(&session);

        session.press("gxy");
        assert_eq!(OPENED.with_borrow(Vec::clone), ["https://x.dev"]);
        assert_eq!(session.editor().status(), Some("Opened https://x.dev"));
        // a heading on the page
        session.press("ww<CR>");
        assert_eq!(page_cursor(&session).line, 2, "at 'Usage'");
        session.press("gx");
        assert_eq!(session.editor().status(), Some("No link at the cursor"));
        // a click (no drag) on a link follows it
        let window = session.editor().active_window();
        let on_site = MouseTarget::Text(window, Position::new(0, 1));
        let now = Instant::now();
        session.handle_mouse(MouseKind::Press, on_site, now, 10);
        session.handle_mouse(MouseKind::Release, on_site, now, 10);
        session.press("y");
        assert_eq!(OPENED.with_borrow(Vec::len), 2);
        // a file beside this one opens in a tab
        session.press("wgx");
        assert_eq!(
            session.editor().buffer().path(),
            Some(dir.join("b.md").as_path())
        );

        // a heading in another file: its page opens there; a wikilink names a .md file
        let page = "[part](c.md#second-part) [[c]]\n";
        std::fs::write(dir.join("d.md"), page).unwrap();
        std::fs::write(dir.join("c.md"), "# C\n\ntext\n\n## Second part\n").unwrap();
        let open_d = format!(":e {}<CR><Tab>", dir.join("d.md").display());
        session.press(&open_d);
        draw(&session);
        session.press("gx");
        let c = dir.join("c.md");
        assert_eq!(session.editor().buffer().path(), Some(c.as_path()));
        assert!(session.editor().is_previewing());
        draw(&session);
        assert_eq!(page_cursor(&session).line, 5, "at 'Second part'");
        // back to d.md's tab, which still shows its page: the wikilink at the end
        session.press(&format!("<Tab>:e {}<CR>", dir.join("d.md").display()));
        assert!(session.editor().is_previewing());
        draw(&session);
        session.press("$gx");
        assert_eq!(session.editor().buffer().path(), Some(c.as_path()));
    }

    #[test]
    fn rolling_back_a_file_saves_no_other() {
        let dir =
            crate::testing::git_repository("roll-back-one", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        // b.txt edited in the editor, not saved
        let open_b = format!("<Esc>:e {}<CR>Ax<Esc>", dir.join("b.txt").display());
        session.press(&format!("{open_b} gcd<CR>"));
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
        assert_eq!(
            std::fs::read_to_string(dir.join("b.txt")).unwrap(),
            "b\n",
            "b.txt saved"
        );
        assert!(session.editor().buffer().is_dirty(), "b.txt still unsaved");
    }

    #[test]
    fn commit_and_push_pushes_what_was_committed() {
        let (mine, _) = crate::testing::git_repository_with_remote("commit-push");
        let mut session = on_repository(&mine, Buffer::default());
        let pushed = |dir: &Path| {
            let subject = git::run(dir, &["log", "-1", "--format=%s", "origin/main"]).unwrap();
            String::from_utf8(subject).unwrap().trim().to_string()
        };
        // Ctrl+P while typing the message, P in the file list
        for (edit, notation, subject) in [
            ("ONE\n", " gciFirst<C-p>", "First"),
            ("TWO\n", " gciSecond<Esc><Esc>P", "Second"),
        ] {
            std::fs::write(mine.join("a.txt"), edit).unwrap();
            session.press(notation);
            session.wait_for_background();
            assert_eq!(
                session.editor().status(),
                Some("Pushed 1 commit to origin/main")
            );
            assert!(session.commit_panel().is_none());
            assert_eq!(pushed(&mine), subject);
        }
    }

    #[test]
    fn clicking_files_in_the_commit_dialog_selects_ticks_and_shows_their_diff() {
        let dir =
            crate::testing::git_repository("commit-mouse", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gci");
        let start = Instant::now();
        let press = |session: &mut Session, row, on_tick, after_ms| {
            let target = MouseTarget::CommitFile { row, on_tick };
            let at = start + Duration::from_millis(after_ms);
            session.handle_mouse(MouseKind::Press, target, at, 10);
        };
        let panel = |session: &Session| session.commit_panel().unwrap().selected();

        // a click on a file selects it, its diff shows and keys go back to the list
        press(&mut session, 1, false, 0);
        assert_eq!(panel(&session), 1);
        assert_eq!(session.input_mode(), Mode::CommitFiles);
        let preview = session.commit_panel().unwrap().preview().unwrap();
        assert_eq!(preview.path, dir.join("b.txt"));
        // a click on its checkbox unticks it
        press(&mut session, 1, true, 1000);
        assert!(
            !session
                .commit_panel()
                .unwrap()
                .is_checked(&dir.join("b.txt"))
        );
        // the wheel moves through the files
        session.handle_mouse(
            MouseKind::ScrollUp,
            MouseTarget::CommitFile {
                row: 1,
                on_tick: false,
            },
            start,
            10,
        );
        assert_eq!(panel(&session), 0);
        // a double click shows the file's diff side by side
        press(&mut session, 0, false, 2000);
        assert!(session.diff_view().is_none());
        press(&mut session, 0, false, 2100);
        assert!(session.diff_view().is_some());
    }

    #[test]
    fn c_without_a_message_goes_to_the_message() {
        let dir = crate::testing::git_repository("commit-no-message", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gcc");
        assert_eq!(session.input_mode(), Mode::CommitMessage);
        assert!(session.progress().is_none(), "nothing is committed");
        session.press("Fix<C-c>");
        session.wait_for_background();
        assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
    }

    #[test]
    fn the_commit_windows_panes_message_and_keys_can_be_clicked() {
        let dir = crate::testing::git_repository("commit-clicks", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        session.press(" gc");
        assert!(session.is_busy(), "the lines are being counted");
        session.wait_for_background();
        assert_eq!(session.commit_panel().unwrap().ticked(), (1, 1, 1));
        let click = |session: &mut Session, target| {
            session.handle_mouse(MouseKind::Press, target, Instant::now(), 10);
        };
        let line = |line| MouseTarget::CommitDiffLine {
            line,
            on_tick: false,
        };
        click(&mut session, line(1));
        assert_eq!(session.input_mode(), Mode::CommitDiff);
        assert_eq!(session.commit_panel().unwrap().diff.current_line(), Some(1));
        click(&mut session, MouseTarget::CommitMessage);
        assert_eq!(session.input_mode(), Mode::CommitMessage);
        session.press("Fix");
        click(&mut session, MouseTarget::Key(Key::ctrl('c')));
        session.wait_for_background();
        assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
    }

    #[test]
    fn text_copied_in_the_commit_message_pastes_in_the_editor() {
        let dir = crate::testing::git_repository("message-copy", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        let mut session = on_repository(&dir, Buffer::default());
        // from the editor, so closing the dialog goes back there
        session.press("<Esc> gciFix parser<Esc>");
        assert_eq!(session.cursor_mode(), Mode::Normal, "a block cursor");
        assert_eq!(session.input_mode(), Mode::CommitMessage);
        // copy "parser", leave the message and the dialog, paste in the editor
        session.press("bvey<Esc><Esc>P");
        assert!(session.commit_panel().is_none());
        assert_eq!(session.editor().buffer().text(), "parser");
    }

    #[test]
    fn the_commit_window_needs_a_repository() {
        let mut session = Session::new(Editor::for_test(Buffer::default()));
        session.press(" gc");
        assert!(session.commit_panel().is_none());
        assert_eq!(
            session.editor().status(),
            Some("Commit: not in a git repository")
        );
    }

    #[test]
    fn clicking_in_another_window_focuses_it() {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("ab\ncd")));
        session.handle_key(Key::ctrl('w'));
        session.handle_key(Key::char('v'));
        let left = session.editor().layout().windows()[0];
        let at = MouseTarget::Text(left, crate::text::Position::new(1, 1));
        session.handle_mouse(MouseKind::Press, at, Instant::now(), 10);
        assert_eq!(session.editor().active_window(), left);
        assert_eq!(
            session.editor().cursor().pos,
            crate::text::Position::new(1, 1)
        );
    }

    #[test]
    fn the_tree_keeps_its_state_while_hidden() {
        let (session, _root) = on_folder("keep", "l e e");
        assert_eq!(session.project().unwrap().entries().len(), 3);
    }

    fn text(line: usize, col: usize) -> MouseTarget {
        MouseTarget::Text(1, crate::text::Position::new(line, col))
    }

    /// A session on `text` after the mouse events, each `ms` milliseconds after the first.
    fn after_mouse(text: &str, events: &[(MouseKind, MouseTarget, u64)]) -> Session {
        let mut session = Session::new(Editor::for_test(Buffer::from_text(text)));
        let start = Instant::now();
        for &(kind, target, ms) in events {
            session.handle_mouse(kind, target, start + Duration::from_millis(ms), 10);
        }
        session
    }

    #[test]
    fn dragging_the_trees_edge_resizes_it() {
        use MouseKind::*;
        let (mut session, _root) = on_folder("resize", "");
        let width = |session: &Session| session.project().unwrap().width();
        let start = Instant::now();
        let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
        mouse(Press, MouseTarget::TreeEdge(31));
        mouse(Drag, MouseTarget::TreeEdge(44));
        mouse(Release, MouseTarget::TreeEdge(44));
        assert_eq!(width(&session), 45, "the edge follows the mouse");
        let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
        mouse(Press, MouseTarget::TreeEdge(44));
        mouse(Drag, MouseTarget::TreeEdge(2));
        mouse(Release, MouseTarget::TreeEdge(2));
        assert_eq!(width(&session), 16, "never narrower than that");
        let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
        mouse(Drag, MouseTarget::TreeEdge(30));
        assert_eq!(width(&session), 16, "a drag that didn't start on the edge");
    }

    #[test]
    fn dragging_a_windows_edge_resizes_the_split() {
        use MouseKind::*;
        let mut session = Session::new(Editor::for_test(Buffer::from_text("a")));
        session.press("<C-w>v");
        let right = session.editor().active_window();
        let widths = |session: &Session| -> Vec<u16> {
            let editor = session.editor();
            let arranged = editor.layout().arrange(editor.windows_area.get());
            arranged.iter().map(|(_, area)| area.width).collect()
        };
        let edge = |at| MouseTarget::WindowEdge {
            window: right,
            vertical: true,
            at,
        };
        let start = Instant::now();
        let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
        // 80 columns: 40 | 39, the divider at column 40
        mouse(Press, edge(40));
        mouse(Drag, edge(25));
        mouse(Release, edge(25));
        assert_eq!(widths(&session), [25, 54], "the divider follows the mouse");
        let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
        mouse(Drag, edge(60));
        assert_eq!(
            widths(&session),
            [25, 54],
            "a drag that didn't start on the edge"
        );
    }

    #[test]
    fn dragging_selects_text_in_visual_mode() {
        use MouseKind::*;
        let session = after_mouse(
            "hello world\nsecond",
            &[
                (Press, text(0, 2), 0),
                (Drag, text(0, 5), 10),
                (Drag, text(1, 3), 20),
                (Release, text(1, 3), 30),
            ],
        );
        assert_eq!(session.editor().mode(), Mode::Visual);
        assert_eq!(
            session.editor().selection(),
            Some(crate::vim::Range::Chars {
                start: crate::text::Position::new(0, 2),
                end: crate::text::Position::new(1, 4),
            })
        );
    }

    #[test]
    fn a_click_moves_the_cursor_and_ends_a_selection() {
        use MouseKind::*;
        let session = after_mouse(
            "hello world",
            &[
                (Press, text(0, 0), 0),
                (Drag, text(0, 4), 10),
                (Release, text(0, 4), 20),
                (Press, text(0, 8), 1000),
            ],
        );
        assert_eq!(session.editor().mode(), Mode::Normal);
        assert_eq!(session.editor().cursor().pos.col, 8);
        // a press without a drag selects nothing
        assert!(
            after_mouse("ab", &[(Press, text(0, 1), 0), (Release, text(0, 1), 10)])
                .editor()
                .selection()
                .is_none()
        );
    }

    #[test]
    fn a_double_click_selects_the_word() {
        use MouseKind::*;
        let events = [
            (Press, text(0, 7), 0),
            (Release, text(0, 7), 50),
            (Press, text(0, 7), 150),
        ];
        let session = after_mouse("hello world", &events);
        assert_eq!(
            session.editor().selection(),
            Some(crate::vim::Range::Chars {
                start: crate::text::Position::new(0, 6),
                end: crate::text::Position::new(0, 11),
            })
        );
        // too slow, or somewhere else: just two clicks
        let slow = [(Press, text(0, 7), 0), (Press, text(0, 7), 900)];
        assert!(
            after_mouse("hello world", &slow)
                .editor()
                .selection()
                .is_none()
        );
    }

    #[test]
    fn the_wheel_scrolls_and_keeps_the_cursor_in_view() {
        let text: String = (0..30).map(|n| format!("line {n}\n")).collect();
        let session = after_mouse(&text, &[(MouseKind::ScrollDown, text_target(), 0); 2]);
        assert_eq!(session.editor().view().viewport.get().top, 6);
        // scrolloff: 4 lines above the cursor
        assert_eq!(session.editor().cursor().pos.line, 10);
        let session = after_mouse(&text, &[(MouseKind::ScrollUp, text_target(), 0)]);
        assert_eq!(session.editor().view().viewport.get().top, 0);
    }

    fn text_target() -> MouseTarget {
        text(0, 0)
    }

    #[test]
    fn a_click_cancels_a_half_typed_command() {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("abc")));
        session.handle_key(Key::char('d'));
        session.handle_mouse(MouseKind::Press, text(0, 2), Instant::now(), 10);
        session.handle_key(Key::char('l'));
        assert_eq!(session.editor().buffer().line(0).to_string(), "abc");
        assert_eq!(session.editor().cursor().pos.col, 2);
    }

    #[test]
    fn clicking_the_tree_selects_and_double_clicking_opens() {
        let (mut session, _root) = on_folder("click", "<Esc>");
        let start = Instant::now();
        session.handle_mouse(MouseKind::Press, MouseTarget::TreeRow(1), start, 10);
        assert_eq!(session.focus(), Focus::Project);
        assert_eq!(session.project().unwrap().selected(), 1);
        assert!(session.editor().buffer().path().is_none());

        session.handle_mouse(
            MouseKind::Press,
            MouseTarget::TreeRow(1),
            start + Duration::from_millis(100),
            10,
        );
        assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn clicking_a_tab_switches_to_it() {
        let (mut session, _root) = on_folder("tabs", "jl<C-h>kll<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        session.handle_mouse(MouseKind::Press, MouseTarget::Tab(1, 0), Instant::now(), 10);
        assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
    }

    fn files_popup(session: &Session) -> &crate::search::FileSearch {
        match session.popup() {
            Some(Popup::Everywhere(everywhere)) => &everywhere.files,
            _ => panic!("Search Everywhere is not open"),
        }
    }

    #[test]
    fn q_records_keys_and_at_plays_them_until_a_motion_fails() {
        assert_normal(&[
            (
                "|apple\nbanana\ncherry",
                "qaI-<Esc>A;<Esc>jq2@a",
                "-apple;\n-banana;\n-cherry|;",
            ),
            // a count stops early once j fails on the last line
            ("|a\nb\nc\nd", "qaxjq10@a", "\n\n\n|"),
            // @@ plays the last register again
            ("|a\na\na", "qqxjq@q@@", "\n\n|"),
            // a yanked line plays too, its line break as Enter
            ("|xx\nabcd\nz", "\"byyj@b", "xx\ncd\n|z"),
            // a macro playing another one
            ("|@b\nxx\nabcd", "\"ayyj\"bylj@a", "@b\nxx\n|bcd"),
        ]);
    }

    #[test]
    fn q_ends_recording_only_in_normal_mode_and_capitals_add_to_a_register() {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
        session.press("qa");
        assert_eq!(session.editor().recording_macro(), Some('a'));
        // q typed as text, then the q that ends the recording
        session.press("iq<Esc>q");
        assert_eq!(session.editor().recording_macro(), None);
        session.press("\"ap");
        assert_eq!(session.editor().buffer().text(), "qiq<Esc>");

        let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
        session.press("qaxqqAyyq\"ap");
        assert_eq!(session.editor().buffer().text(), "xyy");

        let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
        session.press("q!");
        assert_eq!(session.editor().recording_macro(), None);
        assert_eq!(
            session.editor().status(),
            Some("E354: Invalid register name: '!'")
        );
        session.press("@@");
        assert_eq!(
            session.editor().status(),
            Some("E748: No previously used register")
        );
    }

    fn listed(session: &Session) -> Vec<String> {
        files_popup(session)
            .results()
            .iter()
            .map(|result| result.path.clone())
            .collect()
    }

    #[test]
    fn leader_fr_lists_the_files_opened_lately_and_keeps_them_between_runs() {
        let (session, root) = on_folder("recent", "");
        let store = root.join("state/recent");
        let mut session = session.with_recent_files(store.clone());
        session.press("<Esc>  guide<CR>  notes<CR> fr");
        // the file shown now is left out
        assert_eq!(listed(&session), ["docs/guide.md"]);
        session.press("<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));

        let editor = Editor::for_test(Buffer::default());
        let mut again = Session::new(editor)
            .with_project(ProjectTree::open(&root).unwrap())
            .with_recent_files(store);
        again.press("<Esc> fr");
        assert_eq!(listed(&again), ["docs/guide.md", "notes.txt"]);
    }

    #[test]
    fn search_everywhere_starts_with_the_files_shown_lately() {
        let (mut session, _root) = on_folder("everywhere-recent", "<Esc>  guide<CR>  notes<CR>");
        session.press("  ");
        // not the one shown now, which stays with the rest
        assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
        assert_eq!(
            files_popup(&session).rows()[0],
            crate::search::Row::Title("Recent")
        );
        session.press("<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    }

    #[test]
    fn leader_comma_lists_the_open_files_the_one_shown_before_first() {
        let (mut session, _root) = on_folder("switcher", "<Esc>  guide<CR>  notes<CR>");
        session.press(" ,");
        assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
        session.press("<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        // typing narrows the list, and Tab doesn't switch to searching text
        session.press(" ,not<Tab>");
        assert_eq!(listed(&session), ["notes.txt"]);
    }

    #[test]
    fn leader_space_finds_and_opens_a_file() {
        let (session, _root) = on_folder("search", "<Esc>  guide<CR>");
        assert!(session.popup().is_none());
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        assert_eq!(session.focus(), Focus::Editor);

        let (session, _root) = on_folder("search", " ff");
        assert_eq!(session.focus(), Focus::Popup);
        assert_eq!(session.input_mode(), Mode::Popup);
        assert_eq!(files_popup(&session).results().len(), 2);
    }

    #[test]
    fn typing_in_the_popup_edits_the_query_not_the_text() {
        let (session, _root) = on_folder("query", "jl  notes<BS><BS>tq<C-n><C-p>");
        assert_eq!(files_popup(&session).query(), "nottq");
        assert_eq!(session.editor().buffer().line(0).to_string(), "note");
    }

    #[test]
    fn search_everywhere_moves_its_cursor_like_a_popup_input() {
        let (mut session, _root) = on_folder("search-cursor", "");
        session.press("  notes");
        assert_eq!(files_popup(&session).query(), "notes");
        // Left twice, then typing: the letter goes where the cursor is
        session.press("<Left><Left>X");
        assert_eq!(files_popup(&session).query(), "notXes");
        session.press("<End><BS>");
        assert_eq!(files_popup(&session).query(), "notXe");
        session.press("<Home>M");
        assert_eq!(files_popup(&session).query(), "MnotXe");
    }

    #[test]
    fn the_rename_dialog_moves_its_cursor_and_types_there() {
        let (mut session, _root) = on_folder("rename-cursor", "");
        fn typed(session: &Session) -> Option<&str> {
            match session.popup() {
                Some(Popup::File(dialog)) => dialog.text(),
                _ => panic!("the rename dialog is open"),
            }
        }
        session.press("jr");
        assert_eq!(typed(&session), Some("notes.txt"));
        // the cursor starts behind the name; Left moves through it, typing goes there
        session.press("<Left><Left><Left><Left>X");
        assert_eq!(typed(&session), Some("notesX.txt"));
        session.press("<BS>");
        assert_eq!(typed(&session), Some("notes.txt"));
        session.press("<Esc>");
    }

    #[test]
    fn the_git_filter_moves_its_cursor_like_a_popup_input() {
        let dir = crate::testing::git_repository("filter-cursor", &[("a.txt", "start\n")]);
        let mut session = on_repository(&dir, Buffer::from_text(""));
        session.press(" gg/start");
        assert_eq!(session.input_mode(), Mode::GitFilter);
        // Left twice, then typing: the letter goes where the cursor is
        session.press("<Left><Left>X");
        assert_eq!(session.git_panel().unwrap().filter(), "staXrt");
        session.press("<Esc>");
    }

    #[test]
    fn closing_the_popup_returns_focus_where_it_was() {
        let (session, _root) = on_folder("close", "  x<Esc>");
        assert!(session.popup().is_none());
        assert_eq!(session.focus(), Focus::Project);
        let (session, _root) = on_folder("close", "<Esc>  x<C-c>");
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn the_mouse_picks_results_and_a_click_outside_closes_the_popup() {
        let (mut session, _root) = on_folder("search-mouse", "  ");
        let start = Instant::now();
        session.handle_mouse(MouseKind::Press, MouseTarget::PopupRow(1), start, 10);
        assert_eq!(files_popup(&session).selected(), 1);
        session.handle_mouse(
            MouseKind::Press,
            MouseTarget::PopupRow(1),
            start + Duration::from_millis(100),
            10,
        );
        assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));

        let (mut session, _) = on_folder("search-mouse", "  ");
        session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, start, 10);
        assert!(session.popup().is_none());
    }

    fn text_popup(session: &Session) -> &FindInFiles {
        let find = session.popup().and_then(Popup::text_search);
        find.expect("no popup is searching text")
    }

    /// Types `before`, lets the search finish, then types `after`.
    fn find_then(session: &mut Session, before: &str, after: &str) {
        session.press(before);
        session.wait_for_background();
        session.press(after);
    }

    #[test]
    fn find_in_files_jumps_to_the_match() {
        let (mut session, _root) = on_folder("find", "<Esc>");
        find_then(&mut session, " /guide", "");
        let find = text_popup(&session);
        assert_eq!(find.matches().len(), 1);
        assert_eq!(find.matches()[0].relative, "docs/guide.md");

        find_then(&mut session, "", "<CR>");
        assert!(session.popup().is_none());
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        assert_eq!(session.editor().cursor().pos, Position::new(0, 2));
        assert!(session.editor().view().center_cursor.get());
    }

    #[test]
    fn leader_sw_finds_the_word_under_the_cursor_or_the_selection_in_files() {
        let (mut session, _root) = on_folder("search-word", "<Esc>  guide<CR>");
        find_then(&mut session, "w sw", "");
        assert_eq!(text_popup(&session).query(), "Guide");
        assert_eq!(text_popup(&session).matches().len(), 1);
        find_then(&mut session, "<Esc>0vl sw", "");
        assert_eq!(text_popup(&session).query(), "# ");
        assert_eq!(session.editor().mode(), Mode::Normal);
    }

    #[test]
    fn every_text_search_opens_search_everywhere_and_ctrl_d_keeps_to_the_folder() {
        let (mut session, root) = on_folder("one-search", "<Esc>  guide<CR>");
        std::fs::write(root.join("docs/other.txt"), "note\n").unwrap();
        for keys in [" /", " sg", "w sw", " sb"] {
            session.press(keys);
            let Some(Popup::Everywhere(everywhere)) = session.popup() else {
                panic!("{keys}: Search Everywhere opens");
            };
            assert_eq!(everywhere.tab, crate::popup::EverywhereTab::Text, "{keys}");
            session.press("<Esc>");
        }
        // however it was opened, Ctrl+D searches the file's folder, then the project again
        for keys in [" /note", "  note<Tab>"] {
            find_then(&mut session, keys, "");
            assert_eq!(text_popup(&session).matches().len(), 2, "{keys}");
            find_then(&mut session, "<C-d>", "");
            let find = text_popup(&session);
            assert_eq!(find.directory_scope().as_deref(), Some("docs"), "{keys}");
            assert_eq!(find.matches().len(), 1, "{keys}");
            find_then(&mut session, "<C-d>", "");
            assert_eq!(text_popup(&session).matches().len(), 2, "{keys}");
            // Tab goes on to the files' names with what was typed
            session.press("<Tab>");
            assert_eq!(files_popup(&session).query(), "note", "{keys}");
            session.press("<Esc>");
        }
    }

    #[test]
    fn a_resumed_text_search_reads_the_files_again() {
        let (mut session, root) = on_folder("resume-anew", "<Esc>");
        find_then(&mut session, " /guide<Esc>", "");
        std::fs::write(root.join("docs/more.txt"), "guide\n").unwrap();
        find_then(&mut session, " sR", "");
        assert_eq!(text_popup(&session).matches().len(), 2);
    }

    #[test]
    fn leader_sb_finds_lines_in_this_file_only() {
        let (mut session, root) = on_folder("search-buffer", "<Esc>  notes<CR>");
        std::fs::write(root.join("docs/other.txt"), "note\n").unwrap();
        find_then(&mut session, " sbnote", "");
        assert_eq!(
            text_popup(&session).directory_scope().as_deref(),
            Some("notes.txt")
        );
        assert!(text_popup(&session).is_file_scope());
        let files: Vec<_> = text_popup(&session)
            .matches()
            .iter()
            .map(|found| found.relative.clone())
            .collect();
        assert_eq!(files, ["notes.txt"]);
        // Ctrl+D: the whole project again
        find_then(&mut session, "<C-d>", "");
        assert_eq!(text_popup(&session).matches().len(), 2);
    }

    #[test]
    fn leader_s_capital_r_brings_back_the_last_search() {
        let (mut session, _root) = on_folder("resume", "<Esc>");
        find_then(&mut session, " sgguide<Esc>", "");
        assert!(session.popup().is_none());
        find_then(&mut session, " sR", "");
        assert_eq!(text_popup(&session).query(), "guide");
        assert_eq!(text_popup(&session).matches().len(), 1);
        session.press("<Esc> ff");
        session.press("not<Esc> sR");
        assert_eq!(files_popup(&session).query(), "not");
        // nothing searched yet
        let (session, _root) = on_folder("resume-none", "<Esc> sR");
        assert!(session.popup().is_none());
        assert_eq!(session.editor().status(), Some("No search to resume"));
    }

    fn palette(session: &Session) -> &Palette {
        let Some(Popup::Palette(palette)) = session.popup() else {
            panic!("the command palette is not open");
        };
        palette
    }

    /// The palette's entry called `name`: its keys and its state.
    fn palette_item(session: &Session, name: &str) -> Option<(String, Option<bool>)> {
        let mut shown = palette(session).shown();
        let (item, _) = shown.find(|(item, _)| item.entry.name == name)?;
        Some((item.keys.clone(), item.is_on))
    }

    #[test]
    fn every_way_into_the_palette_opens_it_and_esc_goes_back() {
        for keys in ["<C-p>", "<C-P>", " sC"] {
            for (before, mode) in [
                ("<Esc>", Mode::Normal),
                ("<Esc>v", Mode::Visual),
                ("", Mode::ProjectTree),
                ("<Esc>  guide<CR><Tab>", Mode::MarkdownPreview),
            ] {
                let (mut session, _root) = on_folder("palette-open", before);
                assert_eq!(session.input_mode(), mode);
                session.press(keys);
                assert!(palette(&session).count() > 20, "{keys} in {mode:?}");
                session.press("<Esc>");
                assert!(session.popup().is_none());
                assert_eq!(session.input_mode(), mode);
            }
        }
    }

    #[test]
    fn a_palette_toggle_flips_shows_its_state_and_leaves_the_list_open() {
        let (mut session, _root) = on_folder("palette-toggle", "<Esc><C-p>relative line");
        let name = "Relative line numbers";
        let keys = "<Space>uL".to_string();
        assert_eq!(
            palette_item(&session, name),
            Some((keys.clone(), Some(false)))
        );
        session.press("<CR>");
        assert!(session.editor().relative_numbers());
        assert_eq!(palette_item(&session, name), Some((keys, Some(true))));
        session.press("<CR>");
        assert!(!session.editor().relative_numbers());

        // hiding the tree the palette was opened from leaves the keys to the text
        let (mut session, _root) = on_folder("palette-tree", "<C-p>project tree");
        assert_eq!(
            palette_item(&session, "Project tree").unwrap().1,
            Some(true)
        );
        session.press("<CR>");
        assert_eq!(
            palette_item(&session, "Project tree").unwrap().1,
            Some(false)
        );
        session.press("<CR><CR><Esc>");
        assert_eq!(session.input_mode(), Mode::Normal);
        session.press("<C-p>hidden files<CR>");
        let state = palette_item(&session, "Show hidden files").unwrap().1;
        assert_eq!(state, Some(true));
        assert!(session.file_filter().shows_hidden);
    }

    #[test]
    fn a_palette_command_runs_as_its_keys_do() {
        let (mut session, _root) = on_folder("palette-run", "<Esc>  notes<CR>");
        session.press("<C-p>split right<CR>");
        assert!(session.popup().is_none());
        assert_eq!(session.editor().layout().windows().len(), 2);
        session.press("<C-p>all keys<CR>");
        assert!(matches!(session.popup(), Some(Popup::Help(_))));
        session.press("<Esc><Esc>");
        // the selection is what is searched for
        session.press("0vl<C-p>word under<CR>");
        assert_eq!(text_popup(&session).query(), "no");
        // run last, listed first
        session.press("<Esc><C-p>");
        let chosen = palette(&session).chosen().unwrap();
        assert_eq!(chosen.name, "Find the word under the cursor");
        // the picker goes back to the text, not to the settings panel
        session.press("theme<CR>");
        assert!(matches!(session.popup(), Some(Popup::Theme(_))));
        session.press("<Esc>");
        assert!(session.popup().is_none());
        // from the tree, the text takes the keys
        session.press(" e<C-p>split below<CR>");
        assert_eq!(session.input_mode(), Mode::Normal);
        // nothing found: nothing runs
        session.press("<C-p>zzzz<CR>");
        assert_eq!(palette(&session).chosen().map(|entry| entry.name), None);
    }

    #[test]
    fn the_palette_leaves_out_what_cannot_run() {
        let (mut session, _root) = on_folder("palette-needs", "<Esc><C-p>");
        for name in ["Push", "Preview", "Reload from disk", "Resume search"] {
            assert_eq!(palette_item(&session, name), None, "{name}");
        }
        session.press("<Esc>  guide<CR><C-p>");
        for name in ["Preview", "Reload from disk", "Resume search"] {
            assert!(palette_item(&session, name).is_some(), "{name}");
        }
        session.press("preview<CR>");
        assert!(session.editor().is_previewing());
        assert_eq!(palette_item(&session, "Preview").unwrap().1, Some(true));
    }

    #[test]
    fn the_palette_asks_before_it_drops_changes_and_dot_does_not_repeat_it() {
        let dir = crate::testing::git_repository("palette-git", &[("a.txt", "one\n")]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        let text = |session: &Session| session.editor().buffer().line(0).to_string();
        session.press("<Esc>x<C-p>roll back<CR>");
        assert!(palette(&session).is_asking);
        session.press("<Esc>");
        assert!(!palette(&session).is_asking);
        assert_eq!(text(&session), "ne");
        session.press("<CR><CR>");
        assert!(session.popup().is_none());
        assert_eq!(text(&session), "one");
        // still the x
        session.press("0.");
        assert_eq!(text(&session), "ne");
    }

    #[test]
    fn the_palette_makes_merges_and_undoes() {
        let dir = crate::testing::git_repository("palette-merge", &[("a.txt", "one\n")]);
        let run = |args: &[&str]| {
            let output = git::run(&dir, args).unwrap();
            String::from_utf8(output).unwrap().trim().to_string()
        };
        let main = run(&["branch", "--show-current"]);
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
        session.press("<C-p>new branch<CR>topic<CR>");
        assert_eq!(run(&["branch", "--show-current"]), "topic");
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        run(&["add", "b.txt"]);
        run(&["commit", "-qm", "b"]);
        run(&["checkout", "-q", &main]);
        // only another branch can be picked, and a new name makes none
        session.press("<C-p>merge a<CR>");
        let Some(Popup::Branches(branches)) = session.popup() else {
            panic!("no branch to pick");
        };
        assert!(matches!(branches.selected_row(), Some(Row::Branch(_))));
        session.press("nothere<CR>");
        assert_eq!(run(&["branch", "--list", "nothere"]), "");
        session.press("<C-u>topic<CR>");
        assert!(session.popup().is_none());
        assert_eq!(run(&["branch", "--show-current"]), main);
        assert!(dir.join("b.txt").exists());
        let merged = run(&["rev-parse", "HEAD"]);
        session.press("<C-p>undo last<CR>");
        assert_eq!(run(&["rev-parse", "HEAD"]), merged, "asked first");
        session.press("<CR>");
        assert_ne!(run(&["rev-parse", "HEAD"]), merged);
        assert!(dir.join("b.txt").exists());
    }

    #[test]
    fn leader_sc_runs_an_earlier_command_again() {
        let (mut session, _root) = on_folder("command-history", "<Esc>  notes<CR>");
        session.press(":s/note/a/<CR>u:noh<CR>");
        session.press(" sc");
        let Some(Popup::Commands(picker)) = session.popup() else {
            panic!("the command history is not open");
        };
        let shown: Vec<_> = picker.shown().map(|(command, _)| command).collect();
        assert_eq!(shown, ["noh", "s/note/a/"]);
        session.press("s/<CR>");
        assert!(session.popup().is_none());
        assert_eq!(session.editor().buffer().line(0).to_string(), "a");
        assert_eq!(session.editor().mode(), Mode::Normal);
        // the session's own commands are kept and work too
        session.press(":help<CR><Esc> sc");
        let Some(Popup::Commands(picker)) = session.popup() else {
            panic!("the command history is not open");
        };
        assert_eq!(picker.chosen(), Some("help"));
        session.press("<CR>");
        assert!(matches!(session.popup(), Some(Popup::Help(_))));
    }

    #[test]
    fn tab_in_the_command_history_puts_the_command_on_the_line_to_change_it() {
        let (mut session, _root) = on_folder("command-edit", "<Esc>  notes<CR>");
        session.press(":s/note/a/<CR>u:noh<CR> scnotea<Tab>");
        assert!(session.popup().is_none());
        assert_eq!(session.editor().mode(), Mode::Command);
        assert_eq!(session.editor().command_line(), "s/note/a/");
        assert_eq!(session.editor().buffer().line(0).to_string(), "note");
        session.press("<BS>b/<CR>");
        assert_eq!(session.editor().buffer().line(0).to_string(), "ab");
        // with nothing found, neither key does anything
        session.press(" sczzz<Tab><CR>");
        assert!(matches!(session.popup(), Some(Popup::Commands(_))));
    }

    #[test]
    fn leader_fb_lists_the_open_files() {
        let (mut session, _root) = on_folder("buffers", "<Esc>  guide<CR>  notes<CR>");
        session.press(" fb");
        assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
    }

    #[test]
    fn find_in_files_options_and_closing() {
        let (mut session, _root) = on_folder("find-options", "<Esc>");
        find_then(&mut session, " sgGUIDE", "");
        assert_eq!(text_popup(&session).matches().len(), 0);
        find_then(&mut session, "<C-u>guide<M-c>", "");
        assert!(
            !text_popup(&session).options().match_case,
            "Alt is not a key"
        );
        find_then(&mut session, "<C-t>", "");
        assert!(text_popup(&session).options().match_case);
        assert_eq!(text_popup(&session).matches().len(), 0);
        find_then(&mut session, "<C-t>", "");
        assert_eq!(text_popup(&session).matches().len(), 1);
        find_then(&mut session, "<C-e>", "");
        assert!(text_popup(&session).options().whole_words);
        find_then(&mut session, "<C-g>", "");
        assert!(text_popup(&session).options().regex);

        find_then(&mut session, "", "<Esc>");
        assert!(session.popup().is_none());
        assert_eq!(session.focus(), Focus::Editor);
    }

    #[test]
    fn find_in_files_typing_goes_to_the_query_not_the_text() {
        let (mut session, _root) = on_folder("find-typing", "jl");
        find_then(&mut session, " /xyz<BS>", "");
        assert_eq!(text_popup(&session).query(), "xy");
        assert_eq!(session.editor().buffer().line(0).to_string(), "note");
    }

    #[test]
    fn replace_all_changes_open_tabs_and_files_on_disk() {
        let (mut session, root) = on_folder("replace-all", "jl");
        // notes.txt is open in a tab; docs/guide.md is only on disk
        std::fs::write(root.join("docs/guide.md"), "note one\nnote two\n").unwrap();
        find_then(&mut session, " srnote<Tab>memo", "<C-a>");
        // it asks first; another key takes the question back
        let is_asking = |session: &Session| text_popup(session).is_confirming;
        assert!(is_asking(&session));
        session.press("n");
        assert!(!is_asking(&session));
        assert_eq!(text_popup(&session).replacement(), Some("memo"));
        assert_eq!(text_popup(&session).matches().len(), 3);
        session.press("<C-a><CR>");
        session.wait_for_background();
        assert_eq!(
            std::fs::read_to_string(root.join("docs/guide.md")).unwrap(),
            "memo one\nmemo two\n"
        );
        let editor = session.editor();
        assert_eq!(editor.buffer().line(0).to_string(), "memo");
        assert!(editor.buffer().is_dirty());
        assert_eq!(editor.status(), Some("Replaced 3 occurrences in 2 files"));
        assert!(text_popup(&session).matches().is_empty());

        // the open tab's change is one undo step
        find_then(&mut session, "<Esc>u", "");
        assert_eq!(session.editor().buffer().line(0).to_string(), "note");
    }

    #[test]
    fn replace_all_reaches_every_line_of_an_unsaved_tab() {
        let (mut session, root) = on_folder("replace-unsaved", "");
        std::fs::write(root.join("notes.txt"), "one\nnote\nx\na note\n").unwrap();
        session.press("Gl");
        // unsaved edits, one of them a line the disk does not have
        find_then(&mut session, "ggOnote<Esc> srnote<Tab>memo", "");
        let lines: Vec<_> = text_popup(&session)
            .matches()
            .iter()
            .map(|found| (found.line, found.start))
            .collect();
        assert_eq!(lines, [(0, 0), (2, 0), (4, 2)]);
        assert_eq!(
            text_popup(&session).preview().unwrap().buffer.line_count(),
            5,
            "the preview shows the unsaved text"
        );
        session.press("<C-a><CR>");
        let editor = session.editor();
        assert_eq!(editor.buffer().text(), "memo\none\nmemo\nx\na memo");
        assert_eq!(editor.status(), Some("Replaced 3 occurrences in 1 file"));
    }

    #[test]
    fn replace_reaches_lines_added_to_an_open_file_outside() {
        let (mut session, root) = on_folder("replace-stale", "Gl");
        let text = format!("{}note\n", "x\n".repeat(50));
        std::fs::write(root.join("notes.txt"), text).unwrap();
        find_then(&mut session, " srnote<Tab>memo", "<C-r>");
        let editor = session.editor();
        assert_eq!(editor.buffer().line(50).to_string(), "memo");
        assert_eq!(editor.status(), Some("Replaced 1 occurrence in 1 file"));
    }

    #[test]
    fn a_match_that_went_since_the_search_is_not_counted_as_replaced() {
        let (mut session, root) = on_folder("replace-gone", "");
        std::fs::write(root.join("notes.txt"), "x\nx\nnote\n").unwrap();
        session.press("Gl");
        find_then(&mut session, " srnote<Tab>memo", "");
        std::fs::write(root.join("notes.txt"), "x\n").unwrap();
        session.press("<C-r>");
        assert_eq!(session.editor().buffer().text(), "x");
        assert_eq!(
            session.editor().status(),
            Some("Replaced 0 occurrences in 0 files")
        );
    }

    #[test]
    fn replace_changes_only_the_selected_match() {
        let (mut session, root) = on_folder("replace-one", "<Esc>");
        std::fs::write(root.join("notes.txt"), "a a a\n").unwrap();
        find_then(&mut session, " sra<Tab>b", "<C-n><C-r>");
        session.wait_for_background();
        assert_eq!(
            std::fs::read_to_string(root.join("notes.txt")).unwrap(),
            "a b a\n"
        );
        assert_eq!(text_popup(&session).matches().len(), 2);
    }

    #[test]
    fn search_everywheres_text_tab_finds_and_opens_lines() {
        let (mut session, _root) = on_folder("everywhere-text", "<Esc>");
        find_then(&mut session, "  guide<Tab>", "");
        let Some(Popup::Everywhere(everywhere)) = session.popup() else {
            panic!("Search Everywhere is not open");
        };
        assert_eq!(everywhere.tab, crate::popup::EverywhereTab::Text);
        assert_eq!(everywhere.text.query(), "guide");
        assert_eq!(everywhere.text.matches().len(), 1);

        find_then(&mut session, "", "<CR>");
        assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
        assert_eq!(session.editor().cursor().pos, Position::new(0, 2));

        // and back to Files with the query kept
        find_then(&mut session, "  guide<Tab><Tab>", "");
        assert_eq!(files_popup(&session).query(), "guide");
    }

    fn help_popup(session: &Session) -> &Help {
        match session.popup() {
            Some(Popup::Help(help)) => help,
            _ => panic!("the help is not open"),
        }
    }

    #[test]
    fn help_opens_from_the_command_line_and_keys() {
        for keys in [":help<CR>", ":h<CR>", "<F1>", " sk"] {
            let mut session = Session::new(Editor::for_test(Buffer::from_text("text")));
            for key in crate::testing::keys(keys) {
                session.handle_key(key);
            }
            assert_eq!(session.focus(), Focus::Popup, "{keys}");
            assert_eq!(session.editor().mode(), Mode::Normal, "{keys}");
            assert!(help_popup(&session).rows().len() > 100, "{keys}");
        }
        let (session, _root) = on_folder("help", "<F1>");
        assert!(matches!(session.popup(), Some(Popup::Help(_))));
    }

    #[test]
    fn help_opens_at_the_section_about_where_it_was_asked_from() {
        let section = |session: &Session| {
            let help = help_popup(session);
            help.sections()[help.current_section()].title
        };
        let (session, _root) = on_folder("help-tree", "<F1>");
        assert_eq!(section(&session), "Project tool window");
        let (session, _root) = on_folder("help-editor", "<Esc><F1>");
        assert_eq!(section(&session), "Start here");
        let (mut session, _root) = on_folder("help-tab", "<Esc><F1>");
        session.press("<Tab>");
        assert_eq!(section(&session), "How vim commands work");
    }

    #[test]
    fn typing_in_the_help_filters_it_and_esc_goes_back() {
        let (mut session, _root) = on_folder("help-filter", "<F1>undo");
        assert_eq!(help_popup(&session).typed(), "undo");
        assert!(help_popup(&session).rows().len() < 20);
        session.press("<Esc>");
        assert!(session.popup().is_none());
        assert_eq!(session.focus(), Focus::Project);
    }

    #[test]
    fn quitting_works_from_the_tree() {
        let (session, _root) = on_folder("quit", ":q<CR>");
        assert!(session.editor().should_quit());
    }

    #[test]
    fn dot_repeats_the_last_change() {
        assert_normal(&[
            ("|a b c d", "dw.", "|c d"),
            ("|abcd", "x..", "|d"),
            ("|a\nb\nc", "dd.", "|c"),
            ("|foo bar", "ciwX<Esc>w.", "X |X"),
            ("|a\nb", "Ax<Esc>j.", "ax\nb|x"),
            ("|a\nb", ">>j.", "  a\n|  b"),
            ("|a\nb", "ox<Esc>.", "a\nx\n|x\nb"),
            ("|a b c d e f", "d2w.", "|e f"),
            ("|a b c d e f g h", "d2w3.", "|f g h"),
            ("|a b c d e f g h", "2d2w.", "|"),
            ("|a b c", "dwu.", "|b c"),
            ("|abc", ".", "|abc"),
            ("|abcdef", "xl.", "b|def"),
            ("|a\nb\nc\nd", "dd2.", "|d"),
            ("|a b c", "xwyw.", " | c"),
            ("|ab\ncd", "vldj.", "\n|"),
            ("|a1b1c", "df1.", "|c"),
        ]);
    }

    #[test]
    fn counts_are_separated_from_the_keys() {
        let record = |notation: &str, counts: &[bool]| -> Vec<(Key, bool)> {
            keys(notation)
                .into_iter()
                .zip(counts.iter().copied())
                .collect()
        };
        assert_eq!(
            split_counts(&record("2d3w", &[true, false, true, false])),
            Change {
                keys: keys("dw"),
                count: Some(6),
                ..Change::default()
            }
        );
        assert_eq!(
            split_counts(&record("\"a12x", &[false, false, true, true, false])),
            Change {
                keys: keys("\"ax"),
                count: Some(12),
                ..Change::default()
            }
        );
        assert_eq!(
            split_counts(&record("x", &[false])),
            Change {
                keys: keys("x"),
                count: None,
                ..Change::default()
            }
        );
    }
}
