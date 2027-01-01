//! Keys in, edits out: the dispatcher, the editor and the Project tool window together, plus
//! `.` (repeat last change), which needs the keys of the last change and so can't live in
//! either alone. Keys go to whichever side has focus.

mod blame;
mod branches;
mod command_palette;
mod commit_dialog;
mod conflicts;
mod diff;
mod files;
mod git_panel;
mod git_tasks;
mod links;
mod macros;
mod mouse;
mod popups;
mod search;
mod settings;
mod tree;

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::KeyCode;

use crate::action::{Action, CommitAction};
use crate::blame_card;
use crate::command_picker::CommandPicker;
use crate::commit::{self, CommitPanel, Pane as CommitPane};
use crate::diff_view::DiffView;
use crate::editor::{Direction, Editor};
use crate::git::remote::{Outcome, Task};
use crate::git::{GitWatch, LineChanges, Status as GitStatus};
use crate::git_panel::GitPanel;
use crate::input::{Dispatcher, Key};
use crate::merge_view::MergeView;
use crate::popup::{Popup, QueryInput};
use crate::project::{FileFilter, ProjectTree, Watch};
use crate::prompt_history::PromptHistory;
use crate::recent::RecentFiles;
use crate::settings::{Setting, Settings};
use crate::vim::ex::{self, ExCommand};
use crate::vim::{Mode, TextObject, default_keymap};
use crate::which_key::{self, Guide};
use blame::Annotations;
use links::open_in_browser;
use macros::{Macros, Repeat};
use mouse::Mouse;
pub use mouse::{MouseKind, MouseTarget};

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
    /// The same for the Commit dialog, which popups open over.
    focus_before_commit: Focus,
    focus: Focus,
    dispatcher: Dispatcher,
    /// The command palette's entries run before, by name.
    palette_history: PromptHistory,
    mouse: Mouse,
    macros: Macros,
    repeat: Repeat,
    annotations: Annotations,
    /// Opens a web link in the browser; tests put in one that only records it.
    open_url: fn(&str) -> std::io::Result<()>,
    /// A web link waiting for the answer to "open it?": the next key `y` opens it, any other
    /// declines.
    pending_url: Option<String>,
    /// The file the Project tool window last showed as current, while it is shown.
    followed: Option<PathBuf>,
    /// The files shown lately, for `<leader>fr` and `<leader>,`.
    recent: RecentFiles,
    /// The file last noted in `recent`, as the buffer names it.
    noted: Option<PathBuf>,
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
    /// When the first key of the sequence being typed was pressed, for the leader's guide.
    sequence_started: Instant,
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
            focus_before_commit: Focus::Editor,
            focus: Focus::Editor,
            dispatcher: Dispatcher::new(default_keymap()),
            palette_history: PromptHistory::default(),
            sequence_started: Instant::now(),
            mouse: Mouse::default(),
            macros: Macros::default(),
            repeat: Repeat::default(),
            annotations: Annotations::default(),
            open_url: open_in_browser,
            pending_url: None,
            followed: None,
            recent: RecentFiles::default(),
            noted: None,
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
        }
    }

    /// Keeps the `:` commands, the searched patterns and the palette's last entries in
    /// `folder` between runs.
    pub fn with_prompt_history(mut self, folder: PathBuf) -> Self {
        let history = |name| PromptHistory::load(folder.join(name));
        self.editor.set_command_history(history("commands"));
        self.dispatcher.set_search_history(history("searches"));
        self.palette_history = history("palette");
        self
    }

    /// The same session keeping its recent files in `store` between runs.
    pub fn with_recent_files(mut self, store: PathBuf) -> Self {
        self.recent = RecentFiles::load(store);
        self.note_recent_file();
        self
    }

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

    /// The same session with the Project tool window shown and focused, as `yked dir` starts.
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

    /// The project's top folder, if one is open, whether or not its tree is shown.
    pub fn project_folder(&self) -> Option<&Path> {
        self.project.as_ref().map(ProjectTree::root)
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

    /// Takes in what background work has produced since the last call.
    /// Takes in what background work has found; true when there is something new to draw.
    pub fn tick(&mut self) -> bool {
        self.editor.note_recovery();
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
        if let Some(Popup::Everywhere(everywhere)) = &mut self.popup
            && everywhere.files.poll()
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

    /// Whether background work may bring news without a key being pressed.
    pub fn is_watching(&self) -> bool {
        self.git.is_some() || self.project.is_some() || !self.editor.open_files().is_empty()
    }

    /// The keymap layer keys go to: the editor's mode, or the tree's while it has focus.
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
                let keys: String = std::mem::take(&mut self.macros.keys)
                    .into_iter()
                    .filter_map(Key::vim_notation)
                    .collect();
                self.editor.set_recording_macro(None, &keys);
                return;
            }
            self.macros.keys.push(key);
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
        // nor does it answer a question, or go into the text under one
        let is_asking = self.editor.jump_labels().is_some()
            || self.editor.is_confirming_substitute()
            || self.editor.is_offering_recovery();
        if !self.dispatcher.pending().is_empty() || (is_asking && self.focus == Focus::Editor) {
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
                    let revision = self.editor.buffer().revision();
                    self.repeat.set_pasted(text.to_string(), revision);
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
            self.repeat.restart(self.editor.buffer().revision());
        }
        let mode = self.input_mode();
        let is_count = self.dispatcher.is_count_key(mode, key);
        self.repeat.note_key(key, is_count);
        for action in self.dispatcher.feed(mode, key) {
            self.perform(action);
        }
        self.drop_git_panel_behind_editor();
        if self.is_idle() {
            self.repeat.finish(self.editor.buffer().revision());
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
                self.repeat.is_allowed = false;
                self.repeat_change(count);
            }
            Action::Undo | Action::Redo => {
                self.repeat.is_allowed = false;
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

    fn is_idle(&self) -> bool {
        self.editor.mode() == Mode::Normal && self.dispatcher.pending().is_empty()
    }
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

#[cfg(test)]
mod tests;
