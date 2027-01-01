//! `Editor`: the mode, the registers, the search and the `:` commands (`run`), and `apply`, the
//! one place a key changes it. Split by topic into the files below.

mod block;
mod command;
mod confirm;
mod document;
mod edit;
mod folds;
mod jump_labels;
mod jumps;
mod layout;
mod marks;
mod operate;
mod pairs;
mod preview;
mod recovery;
mod viewport;
mod windows;

pub use document::{Document, View};
pub use folds::Folds;
pub use jump_labels::JumpLabels;
pub use layout::{Area, Direction, Layout, WindowId};
pub use preview::{CodeBlock, PageImage, PageLink, Preview};
pub use viewport::Viewport;
pub use windows::WindowContent;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::{DocumentId, Tab, Window};

use crate::action::{Action, PreviewAction};
use crate::prompt_history::PromptHistory;
use crate::recovery::Recovery;
use crate::settings::{Setting, Settings};
use crate::syntax::{LanguageChoice, Syntax};
use crate::text::counted;
use crate::text::{Buffer, Cursor, Position};
use crate::vim::ex::{self, ExCommand, Substitute};
use crate::vim::register::{Clipboard, Registers};
use crate::vim::search::Search;
use crate::vim::{
    Find, Mode, Motion, MotionContext, Range, TextObject, WordKind, indent, last_col,
};

/// The open documents, the windows (splits) showing them, each with its own tabs, and what all
/// of them share: mode, registers, search, command line.
///
/// The active window's active tab has its document and view checked out into `doc` and `view`,
/// so editing works on plain fields; switching tabs or windows checks them back in.
pub struct Editor {
    doc: Document,
    view: View,
    /// Which document `doc` is.
    doc_id: DocumentId,
    /// Every other open document.
    docs: HashMap<DocumentId, Document>,
    windows: BTreeMap<WindowId, Window>,
    layout: Layout,
    /// Where the windows were last drawn, so `Ctrl+W +` resizes by screen cells; drawing
    /// sets it.
    pub windows_area: Cell<Area>,
    active_window: WindowId,
    /// Ids for new documents and windows.
    next_id: usize,
    mode: Mode,
    registers: Registers,
    last_find: Option<Find>,
    /// The last `/`, `?`, `*` or `#`, for `n` and `N`.
    search: Option<Search>,
    /// The last `:s` as it was carried out, for `&`, `:&`, `:&&` and `~`.
    last_substitute: Option<Substitute>,
    /// Whether the last search's matches are highlighted (until Esc or `:noh`).
    is_search_highlighted: bool,
    /// What is typed after `:` in Command mode.
    command_line: String,
    /// The `:` commands run before, for `<Up>` / `<Down>`.
    command_history: PromptHistory,
    /// While `<Tab>` goes through what the command line can be completed to.
    completion: Option<Completion>,
    /// The file's lines changed since the last commit, for `ih`; the session hands them over.
    changed_lines: Vec<std::ops::Range<usize>>,
    status: Option<String>,
    should_quit: bool,
    /// Ctrl+Z or `:suspend` asked to hand the terminal back to the shell.
    should_suspend: bool,
    /// The last tab of the last window was closed, leaving an empty buffer.
    closed_last_tab: bool,
    /// What the last yank copied and when, lit up for a moment.
    flash: Option<(Flash, Instant)>,
    /// Marks `A` to `Z`, which name a file too.
    global_marks: HashMap<char, marks::GlobalMark>,
    /// `<Space>uW`: spaces and tabs drawn as faint `·` and `→` in every window.
    show_whitespace: bool,
    /// `<Space>uL`: line numbers count from the cursor's line (on at start, as in LazyVim).
    relative_numbers: bool,
    /// `<Space>up`: brackets and quotes typed in pairs (on at start, as in LazyVim).
    auto_pairs: bool,
    /// Set when a motion or search fails; a macro being played stops there.
    failed: bool,
    /// Where each file's undo history is kept between runs; `None` keeps it in memory.
    undo_folder: Option<PathBuf>,
    /// The register `q` records into, while it records.
    recording_macro: Option<char>,
    /// `s` / `S`: the labels shown while the editor waits for one.
    jump_labels: Option<jump_labels::JumpLabels>,
    /// `:s/…/…/c`: a match the editor waits for `y` / `n` / `a` / `q` / `l` on.
    confirm_substitute: Option<confirm::ConfirmSubstitute>,
    /// Keeps the text of changed buffers between runs (crash recovery); None keeps none.
    recovery: Option<Recovery>,
    /// The open files whose kept unsaved text waits for the answer to loading it, asked for
    /// while the file is the active one.
    recovery_offers: Vec<PathBuf>,
    /// The files whose text this editor kept, so their kept text is dropped once they have no
    /// unsaved changes (saved, undone back or closed); a file kept by an earlier session is
    /// left alone until this one changes it.
    kept: Vec<recovery::Kept>,
}

/// How long copied text stays lit up, as LazyVim's yank highlight.
const FLASH_TIME: Duration = Duration::from_millis(150);

/// What a yank copied, lit up for a moment so you see it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flash {
    /// Text in the active tab.
    Text(Range),
    /// Text on the active tab's Markdown preview: first and last positions, linewise or not.
    Page(Position, Position, bool),
}

/// The command line's `<Tab>` completion.
#[derive(Debug)]
struct Completion {
    /// The command line before the first `<Tab>`.
    typed: String,
    /// Where in `typed` the completed word starts.
    start: usize,
    words: Vec<String>,
    /// The word on the command line; `None`: what was typed.
    shown: Option<usize>,
}

impl Editor {
    pub fn new(buffer: Buffer, clipboard: Box<dyn Clipboard>) -> Self {
        let (doc, status) = Document::new(buffer);
        let window = Window {
            tabs: vec![Tab {
                doc: 0,
                view: View::default(),
            }],
            active: 0,
            jumps: Default::default(),
            alternate: None,
            left: None,
        };
        Self {
            doc,
            view: View::default(),
            doc_id: 0,
            docs: HashMap::new(),
            windows: BTreeMap::from([(1, window)]),
            layout: Layout::Window(1),
            windows_area: Cell::new(windows::FIRST_AREA),
            active_window: 1,
            next_id: 2,
            mode: Mode::Normal,
            registers: Registers::new(clipboard),
            last_find: None,
            search: None,
            last_substitute: None,
            is_search_highlighted: false,
            command_line: String::new(),
            command_history: PromptHistory::default(),
            completion: None,
            changed_lines: Vec::new(),
            status,
            should_quit: false,
            should_suspend: false,
            closed_last_tab: false,
            flash: None,
            global_marks: HashMap::new(),
            show_whitespace: false,
            relative_numbers: false,
            auto_pairs: true,
            failed: false,
            undo_folder: None,
            recording_macro: None,
            jump_labels: None,
            confirm_substitute: None,
            recovery: None,
            recovery_offers: Vec::new(),
            kept: Vec::new(),
        }
    }

    pub fn buffer(&self) -> &Buffer {
        &self.doc.buffer
    }

    #[cfg(test)]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    #[cfg(test)]
    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn cursor(&self) -> Cursor {
        self.view.cursor
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn language_name(&self) -> Option<&'static str> {
        self.doc.syntax.as_ref().map(Syntax::language_name)
    }

    /// Which language the file was taken for.
    pub fn language_choice(&self) -> LanguageChoice {
        self.doc.language_choice()
    }

    /// Takes the file for `choice`: its colours, comments and folds.
    pub fn set_language(&mut self, choice: LanguageChoice) {
        let error = self.doc.set_language(choice);
        self.view.folds = Folds::default();
        let name = self.language_name().unwrap_or("Plain text");
        self.status = error.or_else(|| Some(format!("Language: {name}")));
    }

    /// The Visual selection, while there is one.
    pub fn selection(&self) -> Option<Range> {
        if self.mode == Mode::VisualBlock {
            return Some(self.block_selection());
        }
        let linewise = self.mode == Mode::VisualLine;
        self.mode.is_visual().then(|| {
            Range::selection(
                &self.doc.buffer,
                self.view.anchor,
                self.view.cursor.pos,
                linewise,
            )
        })
    }

    pub fn command_line(&self) -> &str {
        &self.command_line
    }

    /// What `<Tab>` goes through on the command line, and which one is shown (`None`: what
    /// was typed).
    pub fn command_completions(&self) -> Option<(&[String], Option<usize>)> {
        let completion = self.completion.as_ref()?;
        Some((&completion.words, completion.shown))
    }

    /// The current file's lines changed since the last commit, for `ih`.
    pub fn set_changed_lines(&mut self, changed: Vec<std::ops::Range<usize>>) {
        self.changed_lines = changed;
    }

    /// The command typed is kept in the history, for one the session runs (`:help`).
    pub fn remember_command_line(&mut self) {
        self.command_history.add(&self.command_line);
    }

    /// The `:` commands run before, oldest first.
    pub fn command_history(&self) -> &[String] {
        self.command_history.entries()
    }

    /// The `:` commands run before, kept where `history` keeps them.
    pub fn set_command_history(&mut self, history: PromptHistory) {
        self.command_history = history;
    }

    /// The message from the last command, if any.
    pub fn status(&self) -> Option<&str> {
        if self.is_offering_recovery() {
            return Some(recovery::OFFER);
        }
        self.status.as_deref()
    }

    /// The highlighted matches of the last search in `document` on `lines`, while highlighting
    /// is on (every window shows them).
    pub fn search_matches(
        &self,
        document: &Document,
        lines: std::ops::Range<usize>,
    ) -> Vec<(Position, Position)> {
        match &self.search {
            Some(search) if self.is_search_highlighted => {
                matches_on(search, &document.buffer, lines)
            }
            _ => Vec::new(),
        }
    }

    /// While `/pattern` is typed: its matches on `lines`, and the one `<CR>` would go to.
    pub fn preview_matches(
        &self,
        pattern: &str,
        forward: bool,
        lines: std::ops::Range<usize>,
    ) -> (Vec<(Position, Position)>, Option<Position>) {
        let search = match Search::new(pattern) {
            Ok(search) if !pattern.is_empty() => search,
            _ => return (Vec::new(), None),
        };
        let next = search.find(&self.doc.buffer, self.view.cursor.pos, forward, 1);
        (
            matches_on(&search, &self.doc.buffer, lines),
            next.map(|found| found.start),
        )
    }

    /// A jump to `pos` (from a search result): the cursor goes there, centred on screen.
    pub fn go_to(&mut self, pos: Position) {
        self.set_mode(Mode::Normal);
        self.record_jump();
        self.place_cursor(pos);
        self.view.center_cursor.set(true);
        if let Some(preview) = &self.view.preview {
            preview.opening_at.set(Some(pos.line));
        }
    }

    /// A click in the text: the cursor goes there, and a selection ends. In Insert mode it
    /// ends the undo step, as an arrow key does.
    pub fn click(&mut self, pos: Position) {
        if self.is_previewing() {
            self.preview_point(None, pos);
            return;
        }
        self.doc.buffer.commit_change(self.view.change_start);
        if self.mode.is_visual() {
            self.set_mode(Mode::Normal);
        }
        self.place_cursor(pos);
        self.restart_typing();
    }

    /// After the cursor went elsewhere while typing: what is typed starts anew there.
    fn restart_typing(&mut self) {
        if self.mode.is_typing() {
            self.view.insert_start = Some(self.view.cursor.pos);
            self.view.replaced.clear();
        }
    }

    /// A drag from `anchor` to `pos`: the text between is selected, as in Visual mode.
    pub fn select_to(&mut self, anchor: Position, pos: Position) {
        if self.is_previewing() {
            self.preview_point(Some(anchor), pos);
            return;
        }
        if !self.mode.is_visual() {
            self.set_mode(Mode::Visual);
            self.view.anchor = anchor;
        }
        self.place_cursor(pos);
    }

    /// A double click: the word at `pos` is selected.
    pub fn select_word_at(&mut self, pos: Position) {
        self.click(pos);
        if self.is_previewing() {
            self.preview_select_word();
            return;
        }
        self.set_mode(Mode::Visual);
        self.select_text_object(TextObject::Word(WordKind::Word), false, None);
    }

    /// The mouse wheel: the view moves `lines` (up when negative) and the cursor stays in a
    /// window `height` lines tall, keeping its column where it can.
    pub fn scroll_by(&mut self, lines: isize, height: usize) {
        if self.is_previewing() {
            self.preview_scroll(lines, height);
            return;
        }
        let folds = &self.view.folds;
        let last = folds.row_of(self.doc.buffer.last_line());
        let mut viewport = self.view.viewport.get();
        let top = folds.row_of(viewport.top).saturating_add_signed(lines);
        viewport.top = folds.line_at_row(top.min(last));
        self.view.viewport.set(viewport);
        self.keep_cursor_in_view(height);
    }

    pub fn show_message(&mut self, message: String) {
        self.status = Some(message);
    }

    /// Trades registers (and so the clipboard) with `other`: the Commit dialog's message box
    /// borrows the editor's for each key, so yanks and pastes are shared.
    pub fn swap_registers(&mut self, other: &mut Editor) {
        std::mem::swap(&mut self.registers, &mut other.registers);
    }

    pub fn clear_status(&mut self) {
        self.status = None;
    }

    /// Whether line numbers count from the cursor's line (its own line keeps its number).
    pub fn relative_numbers(&self) -> bool {
        self.relative_numbers
    }

    /// Whether spaces and tabs are drawn as `·` and `→`.
    pub fn shows_whitespace(&self) -> bool {
        self.show_whitespace
    }

    /// Whether typing a quote or a bracket inserts its pair (`<Space>up` flips it).
    pub fn auto_pairs(&self) -> bool {
        self.auto_pairs
    }

    /// The view toggles a project's settings set, applied when the project opens.
    pub fn apply_settings(&mut self, settings: &Settings) {
        self.relative_numbers = settings.get(Setting::RelativeNumbers);
        self.show_whitespace = settings.get(Setting::Whitespace);
        self.auto_pairs = settings.get(Setting::AutoPairs);
    }

    /// What the last yank copied, while it is still lit up.
    pub fn flash(&self) -> Option<Flash> {
        self.flash.map(|(flash, _)| flash)
    }

    /// Ends the yank's light once its time is up; true when it did, so the screen is drawn.
    pub fn expire_flash(&mut self, now: Instant) -> bool {
        let is_over = self
            .flash
            .is_some_and(|(_, since)| now.duration_since(since) >= FLASH_TIME);
        if is_over {
            self.flash = None;
        }
        is_over
    }

    fn start_flash(&mut self, flash: Flash) {
        self.flash = Some((flash, Instant::now()));
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    /// Whether Ctrl+Z or `:suspend` asked to suspend since the last call.
    pub fn take_suspend(&mut self) -> bool {
        std::mem::take(&mut self.should_suspend)
    }

    /// Whether the last tab was closed since the last call, and nothing opened or typed since.
    pub fn take_closed_last_tab(&mut self) -> bool {
        std::mem::take(&mut self.closed_last_tab)
            && self.mode == Mode::Normal
            && self.doc.is_blank()
    }

    /// Carries out `action`. Edits made outside Insert mode close into one undo step at once;
    /// an Insert session becomes one step when it ends, as in vim, or sooner at a break point.
    pub fn apply(&mut self, action: &Action) {
        if !self.doc.buffer.has_uncommitted_edits() {
            self.view.change_start = self.view.cursor.pos;
        }
        if self.mode.is_visual() {
            let (anchor, cursor) = (self.view.anchor, self.view.cursor.pos);
            self.view.last_visual = Some((anchor, cursor, self.mode));
        }
        let (doc_id, revision) = (self.doc_id, self.doc.buffer.revision());
        let before = self.view.cursor.pos;
        self.carry_out(action);
        let moved = self.view.cursor.pos != before || self.doc.buffer.revision() != revision;
        if moved && self.doc_id == doc_id && !keeps_folds_closed(action) {
            self.open_folds_at_cursor();
        }
        // an Insert session and a `:s` asked about match by match each close as one change
        let one_change = self.mode.is_typing() || self.is_confirming_substitute();
        if !one_change || breaks_undo_in_insert(action) {
            self.doc.buffer.commit_change(self.view.change_start);
        }
        let edits = self.doc.sync_syntax();
        if self.doc_id == doc_id && self.doc.buffer.revision() != revision {
            self.follow_edits(&edits);
            self.doc.record_change(self.view.cursor.pos);
        }
    }

    fn carry_out(&mut self, action: &Action) {
        match action {
            // the page's own cursor moves while a Markdown tab shows its preview
            Action::Move { motion, count } if self.is_previewing() => {
                self.preview_motion(*motion, *count)
            }
            Action::Move { motion, count } => {
                self.move_cursor(*motion, *count);
                // an arrow key while typing starts a new insert where it lands, as in vim
                self.restart_typing();
            }
            Action::SetMode(mode) => self.set_mode(*mode),
            Action::InsertChar(c) if self.mode == Mode::Command => {
                self.command_line_edited();
                self.command_line.push(*c);
            }
            Action::CommandLineHistory { back, prefix } => self.recall_command(*back, *prefix),
            Action::CompleteCommandLine => self.complete_command_line(),
            Action::InsertChar(c) if self.mode == Mode::Replace => self.type_over(*c),
            Action::InsertChar(c) if self.mode == Mode::Insert && self.type_paired(*c) => {}
            Action::InsertChar(c) => self.insert(c.encode_utf8(&mut [0; 4])),
            Action::InsertNewline if self.mode == Mode::Insert && self.open_pair() => {}
            Action::InsertNewline => self.insert_newline(),
            Action::DeleteWordBefore => self.delete_word_before(),
            Action::DeleteLineBefore => self.delete_line_before(),
            Action::InsertRegister(name) => self.insert_register(*name),
            Action::InsertModeCommand => self.start_insert_command(),
            Action::InsertTab if self.mode == Mode::Replace => {
                indent::tab_spaces(self.view.cursor.pos.col)
                    .chars()
                    .for_each(|c| self.type_over(c));
            }
            Action::InsertTab => self.insert(&indent::tab_spaces(self.view.cursor.pos.col)),
            Action::Paste(text) => self.paste(text),
            Action::DeleteBackward if self.mode == Mode::Command => self.command_line_backspace(),
            Action::DeleteBackward if self.mode == Mode::Replace => self.untype_over(),
            Action::DeleteBackward if self.mode == Mode::Insert && self.delete_pair() => {}
            Action::DeleteBackward => self.delete_backward(),
            Action::DeleteForward => self.delete_forward(),
            Action::Operate {
                operator,
                motion,
                count,
                register,
            } => self.operate_motion(*operator, *motion, *count, *register),
            Action::OperateLines {
                operator,
                count,
                register,
            } => self.operate_lines(*operator, *count, *register),
            Action::OpenLine { above } => self.open_line(*above),
            Action::JoinLines { count, spaces } => self.join_lines(*count, *spaces),
            Action::AddToNumber { delta, progressive } => self.add_to_number(*delta, *progressive),
            Action::SelectLastSelection => self.select_last_selection(),
            Action::InsertWhereLeft => self.insert_where_left(),
            Action::ChangeListJump { older } => self.change_list_jump(*older),
            Action::AlternateFile => self.alternate_file(),
            Action::SetMark(mark) => self.set_mark(*mark),
            Action::Command(command) => self.run(command.clone()),
            Action::ToggleCase { count } => self.toggle_case(*count),
            Action::ReplaceChar { ch, count } => self.replace_char(*ch, *count),
            Action::OperateTextObject {
                operator,
                object,
                around,
                count,
                register,
            } => self.operate_text_object(*operator, *object, *around, *count, *register),
            Action::SelectTextObject {
                object,
                around,
                count,
            } => self.select_text_object(*object, *around, *count),
            Action::OperateSelection {
                operator,
                register,
                linewise,
            } => self.operate_selection(*operator, *register, *linewise),
            Action::Put {
                before,
                count,
                register,
                style,
            } => self.put(*before, *count, *register, *style),
            Action::SwapSelectionEnds => self.swap_selection_ends(),
            Action::SwapBlockCorner => self.swap_block_corner(),
            Action::BlockInsert { append } => self.block_insert(*append),
            Action::NextTab => self.cycle_tab(true),
            Action::PreviousTab => self.cycle_tab(false),
            Action::TogglePreview => self.toggle_preview(),
            Action::Preview(action) => match *action {
                PreviewAction::Move(direction) => self.preview_move(direction),
                PreviewAction::Select { linewise } => self.preview_select(linewise),
                PreviewAction::Yank => self.preview_yank(),
                PreviewAction::Cancel => self.preview_cancel(),
            },
            Action::SplitWindow { vertical } => self.split(*vertical),
            Action::CloseWindow => self.close_window(),
            Action::OnlyWindow => self.only(),
            Action::FocusWindow(direction) => {
                self.focus_window(*direction);
            }
            Action::NextWindow => self.next_window(),
            Action::ResizeWindow { vertical, cells } => {
                let (window, area) = (self.active_window, self.windows_area.get());
                self.layout
                    .resize(window, *vertical, i32::from(*cells), area);
            }
            Action::EqualizeWindows => self.layout.equalize(),
            Action::ToggleAutoPairs => self.toggle_auto_pairs(),
            Action::TrimTrailingSpaces => self.trim_trailing_spaces(),
            Action::MoveLines { down } => self.move_lines(*down),
            Action::JumpLabelKey(key) => self.jump_label_key(*key),
            Action::SubstituteAnswer(key) => self.answer_substitute(*key),
            Action::RecoveryAnswer(answer) => self.answer_recovery(*answer),
            Action::AddCommentLine { above } => self.add_comment_line(*above),
            Action::CloseOtherTabs => self.close_other_tabs(),
            Action::ToggleRelativeNumbers => {
                self.relative_numbers = !self.relative_numbers;
                self.status = Some(
                    if self.relative_numbers {
                        "Relative line numbers"
                    } else {
                        "Line numbers"
                    }
                    .to_string(),
                );
            }
            Action::ToggleWhitespace => {
                self.show_whitespace = !self.show_whitespace;
                self.status = Some(
                    if self.show_whitespace {
                        "Whitespace shown"
                    } else {
                        "Whitespace hidden"
                    }
                    .to_string(),
                );
            }
            Action::MaximizeWindow { vertical } => {
                let (window, area) = (self.active_window, self.windows_area.get());
                self.layout
                    .resize(window, *vertical, i32::from(u16::MAX), area);
            }
            Action::ExchangeWindow => self.exchange_window(),
            Action::RotateWindows { forward } => {
                if !self.layout.rotate(self.active_window, *forward) {
                    self.status =
                        Some("E443: Cannot rotate when another window is split".to_string());
                }
            }
            Action::MoveWindowToEdge(direction) => {
                self.layout.move_to_edge(self.active_window, *direction)
            }
            Action::SetSearch { pattern } => self.set_search(pattern),
            Action::SearchWordUnderCursor {
                forward,
                whole_word,
            } => self.search_word_under_cursor(*forward, *whole_word),
            Action::ClearSearchHighlight => self.is_search_highlighted = false,
            // the session owns the Project tool window and which side has focus
            Action::Project(_)
            | Action::ToggleProject
            | Action::FocusEditor
            | Action::NextHunk { .. }
            | Action::EdgeHunk { .. }
            | Action::PreviewHunk
            | Action::Commit(_)
            | Action::ToggleCommit
            | Action::OpenDiff
            | Action::OpenBranches
            | Action::Remote(_)
            | Action::OpenConflicts
            | Action::OpenGit { .. }
            | Action::Git(_)
            | Action::Blame { .. }
            | Action::Merge(_)
            | Action::Diff(_)
            | Action::RollBack { .. }
            | Action::FollowLink
            | Action::OpenUrlUnderCursor
            | Action::OpenFileUnderCursor
            | Action::OpenSearch
            | Action::OpenRecentFiles
            | Action::OpenSettings
            | Action::OpenTabSwitcher
            | Action::SearchWordInFiles
            | Action::SearchFileLines
            | Action::ResumeSearch
            | Action::OpenCommandHistory
            | Action::OpenPalette
            | Action::RecordMacro(_)
            | Action::PlayMacro { .. }
            | Action::OpenHelp
            | Action::OpenFindInFiles
            | Action::OpenReplaceInFiles
            | Action::Popup(_) => {}
            // the session replays the keys of the last change; the editor never sees this
            Action::RepeatChange { .. } => {}
            Action::Undo => match self.doc.buffer.undo() {
                Some(cursor) => self.place_cursor(cursor),
                None => self.status = Some("Already at oldest change".to_string()),
            },
            Action::Redo => match self.doc.buffer.redo() {
                Some(cursor) => self.place_cursor(cursor),
                None => self.status = Some("Already at newest change".to_string()),
            },
            Action::Save => {
                self.save(false);
            }
            Action::ExecuteCommandLine => self.execute_command_line(),
            Action::Notify(message) => self.status = Some(message.to_string()),
            Action::Scroll { scroll, count } => self.scroll(*scroll, *count),
            Action::Fold(command) => self.fold(*command),
            Action::JumpBack => self.jump_back(),
            Action::JumpForward => self.jump_forward(),
            Action::Suspend => self.should_suspend = true,
        }
        self.note_recovery();
    }

    /// Typing on the command line: `<Up>` and `<Tab>` start again from what is there.
    pub(super) fn command_line_edited(&mut self) {
        self.command_history.stop_browsing();
        self.completion = None;
    }

    /// `<Up>` / `<Down>` (`prefix`: only commands starting with what was typed) and
    /// `Ctrl+P` / `Ctrl+N` (all of them).
    fn recall_command(&mut self, back: bool, prefix: bool) {
        self.completion = None;
        if let Some(line) = self.command_history.step(&self.command_line, back, prefix) {
            self.command_line = line;
        }
    }

    /// `<Tab>`: the next command name or file the command line can end in; after the last,
    /// what was typed.
    fn complete_command_line(&mut self) {
        let completion = match self.completion.take() {
            Some(completion) => completion,
            None => {
                let folder = std::env::current_dir().unwrap_or_default();
                let (start, words) = ex::completions(&self.command_line, &folder);
                if words.is_empty() {
                    return;
                }
                Completion {
                    typed: self.command_line.clone(),
                    start,
                    words,
                    shown: None,
                }
            }
        };
        let shown = match completion.shown {
            None => Some(0),
            Some(index) if index + 1 < completion.words.len() => Some(index + 1),
            Some(_) => None,
        };
        self.command_line = match shown {
            Some(index) => {
                format!(
                    "{}{}",
                    &completion.typed[..completion.start],
                    completion.words[index]
                )
            }
            None => completion.typed.clone(),
        };
        self.completion = Some(Completion {
            shown,
            ..completion
        });
    }

    /// Backspace on an empty command line leaves it, as in vim.
    fn command_line_backspace(&mut self) {
        self.command_line_edited();
        if self.command_line.pop().is_none() {
            self.set_mode(Mode::Normal);
        }
    }

    fn execute_command_line(&mut self) {
        let input = std::mem::take(&mut self.command_line);
        self.set_mode(Mode::Normal);
        if input.trim().is_empty() {
            return;
        }
        self.command_history.add(&input);
        match ex::parse(&input) {
            Ok(command) => self.run(command),
            Err(message) => self.status = Some(message),
        }
    }

    fn run(&mut self, command: ExCommand) {
        match command {
            ExCommand::Write { force } => {
                self.save(force);
            }
            ExCommand::WriteAll => self.save_all(),
            ExCommand::Quit { force } => self.quit(force),
            ExCommand::QuitAll { force } => self.quit_all(force),
            ExCommand::WriteQuit => {
                if self.save(false) {
                    self.quit(false);
                }
            }
            ExCommand::Exit => {
                if !self.doc.buffer.is_dirty() || self.save(false) {
                    self.quit(false);
                }
            }
            ExCommand::WriteAllQuit => {
                self.save_all();
                self.quit_all(false);
            }
            ExCommand::Split {
                path: Some(path),
                vertical,
            } => self.split_open(vertical, &path),
            ExCommand::Split {
                path: None,
                vertical,
            } => self.split(vertical),
            ExCommand::Close => self.close_window(),
            ExCommand::Only => self.only(),
            ExCommand::NewFile => self.open(Buffer::default()),
            ExCommand::WriteTo { path, force } => self.write_to(&path, force),
            ExCommand::SaveAs { path, force } => self.save_as(&path, force),
            ExCommand::Edit {
                path: Some(path), ..
            } => self.open_file(&path),
            ExCommand::Edit { path: None, force } => self.reload(force),
            ExCommand::CloseTab { force } => self.close_tab(force),
            ExCommand::NoHighlight => self.is_search_highlighted = false,
            // the session catches `:help` and `:settings` before it gets here, as it owns the popups
            ExCommand::Help => {}
            ExCommand::Settings => {}
            ExCommand::Suspend => self.should_suspend = true,
            ExCommand::NextTab => self.cycle_tab(true),
            ExCommand::PreviousTab => self.cycle_tab(false),
            ExCommand::GoToLine(address) => self.go_to_line(address),
            ExCommand::Substitute(substitute) => self.substitute(&substitute),
            ExCommand::RepeatSubstitute { range, keep_flags } => {
                self.repeat_substitute(range, keep_flags);
            }
            ExCommand::Lines { range, command } => self.run_lines(range, command),
            ExCommand::Global {
                range,
                pattern,
                inverted,
                command,
            } => self.global(range, &pattern, inverted, &command),
        }
    }

    /// Keeps every file's undo history in `folder` between runs, for the files open now and
    /// those opened later.
    pub fn with_undo_folder(mut self, folder: PathBuf) -> Self {
        let documents = std::iter::once(&mut self.doc).chain(self.docs.values_mut());
        for doc in documents {
            doc.buffer.keep_undo_in(&folder);
        }
        self.undo_folder = Some(folder);
        self
    }

    /// A buffer just read from disk keeps its undo history where the others do.
    fn keep_undo(&self, buffer: &mut Buffer) {
        if let Some(folder) = &self.undo_folder {
            buffer.keep_undo_in(folder);
        }
    }

    /// `:e` / `:e!`: the current file again, as it is on disk.
    fn reload(&mut self, force: bool) {
        if self.doc.buffer.is_dirty() && !force {
            self.status = Some("E37: No write since last change (add ! to override)".to_string());
            return;
        }
        let Some(path) = self.doc.buffer.path().map(Path::to_path_buf) else {
            self.status = Some("E32: No file name".to_string());
            return;
        };
        match Buffer::open(&path) {
            Ok(mut buffer) => {
                self.keep_undo(&mut buffer);
                let lines = counted(buffer.line_count(), "line");
                let error = self.doc.replace_buffer(buffer);
                self.mode = Mode::Normal;
                self.keep_view_on_text();
                self.status = error.or(Some(format!("\"{}\" {lines}", path.display())));
            }
            Err(error) => self.status = Some(format!("\"{}\": {error}", path.display())),
        }
    }

    fn set_search(&mut self, pattern: &str) {
        let pattern = match (&self.search, pattern) {
            (Some(last), "") => last.pattern.clone(),
            _ => pattern.to_string(),
        };
        match Search::new(&pattern) {
            Ok(search) => {
                self.search = Some(search);
                self.is_search_highlighted = true;
            }
            Err(message) => {
                // the motion after this finds no search and so doesn't move
                self.search = None;
                self.status = Some(message);
            }
        }
    }

    fn search_word_under_cursor(&mut self, forward: bool, whole_word: bool) {
        let Position { line, col } = self.view.cursor.pos;
        let text: Vec<char> = self.doc.buffer.line(line).chars().collect();
        let is_word = |c: &char| c.is_alphanumeric() || *c == '_';
        // the word under the cursor, or the first one after it on the line, as vim's `*`
        let Some(found) = (col..text.len()).find(|&i| is_word(&text[i])) else {
            self.status = Some("E348: No string under cursor".to_string());
            return;
        };
        let start = (0..=found)
            .rev()
            .take_while(|&i| is_word(&text[i]))
            .last()
            .unwrap_or(found);
        let word: String = text[start..].iter().take_while(|c| is_word(c)).collect();
        self.search = Some(if whole_word {
            Search::for_word(&word)
        } else {
            Search::for_text(&word)
        });
        self.is_search_highlighted = true;
        self.view.cursor = Cursor::at(Position::new(line, start));
        self.move_cursor(Motion::SearchNext { reversed: !forward }, None);
    }

    /// Whether a motion or search failed since the last call (vim beeps); a macro being
    /// played stops there.
    pub fn take_failure(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    /// The register `q` records into, while it records; the status bar shows it.
    pub fn recording_macro(&self) -> Option<char> {
        self.recording_macro
    }

    /// Recording into `register` begins (Some) or ends (None, keeping `keys`, in vim
    /// notation, in the register; `q{A-Z}` adds them to what it holds).
    pub fn set_recording_macro(&mut self, register: Option<char>, keys: &str) {
        if register.is_none()
            && let Some(name) = self.recording_macro
        {
            self.registers.record(name, keys);
        }
        self.recording_macro = register;
    }

    /// The keys `@{reg}` plays: the register's text, in vim notation.
    pub fn macro_keys(&mut self, register: char) -> Result<String, String> {
        Ok(self.registers.get(Some(register))?.text)
    }

    fn report_search_failure(&mut self) {
        self.failed = true;
        self.status = Some(match &self.search {
            Some(search) => format!("E486: Pattern not found: {}", search.pattern),
            None => "E35: No previous regular expression".to_string(),
        });
    }

    /// "search hit BOTTOM, continuing at TOP" when `n` went around the end, as vim says.
    fn report_search_wrap(&mut self, before: Position, after: Position, reversed: bool) {
        if self.search.is_none() {
            return;
        }
        let forward = !reversed;
        if after != before && (after < before) == forward {
            self.status = Some(if forward {
                "search hit BOTTOM, continuing at TOP".to_string()
            } else {
                "search hit TOP, continuing at BOTTOM".to_string()
            });
        }
    }

    /// A failed motion (`fx` with no `x` on the line) leaves the cursor where it is.
    fn move_cursor(&mut self, motion: Motion, count: Option<usize>) {
        if let Motion::JumpLabels { nodes } = motion {
            self.start_jump_labels(nodes, None);
            return;
        }
        if let Motion::ToMark { mark, .. } = motion
            && self.go_to_mark_file(mark)
        {
            return;
        }
        let context = MotionContext {
            buffer: &self.doc.buffer,
            mode: self.mode,
            operator_pending: false,
            count,
            last_find: self.last_find,
            search: self.search.as_ref(),
            window: Some(self.window_lines()),
            mark: self.mark_for(motion),
        };
        let before = self.view.cursor.pos;
        let Some(count) = self.rows_as_lines(motion, count) else {
            self.failed = true;
            return;
        };
        let context = MotionContext { count, ..context };
        match motion.apply(self.view.cursor, &context) {
            Some(cursor) => {
                if motion.is_jump() && cursor.pos != before {
                    self.record_jump();
                }
                self.view.cursor = cursor;
            }
            None if matches!(motion, Motion::SearchNext { .. }) => self.report_search_failure(),
            None if matches!(motion, Motion::ToMark { .. }) => self.report_mark_not_set(),
            None => self.failed = true,
        }
        if let Motion::SearchNext { reversed } = motion {
            self.report_search_wrap(before, self.view.cursor.pos, reversed);
        }
        if let Motion::Find(find) = motion {
            self.last_find = Some(find);
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.command_line_edited();
        if mode == Mode::Command {
            self.command_line.clear();
        }
        // `:` in Visual mode acts on the selected lines, as vim fills in `'<,'>`
        if mode == Mode::Command && self.mode.is_visual() {
            let (anchor, cursor) = (self.view.anchor.line, self.view.cursor.pos.line);
            self.view.last_selection = Some((anchor.min(cursor), anchor.max(cursor)));
            self.command_line.push_str("'<,'>");
        }
        if mode.is_visual() && !self.mode.is_visual() {
            self.view.anchor = self.view.cursor.pos;
        }
        let mut block_start = None;
        if self.mode.is_typing() && !mode.is_typing() {
            block_start = self.finish_block_insert();
            self.drop_unused_auto_indent();
            self.view.last_insert = Some(self.view.cursor.pos);
        }
        if mode == Mode::Replace {
            self.view.replaced.clear();
        }
        if mode.is_typing() && !self.mode.is_typing() {
            self.view.insert_start = Some(self.view.cursor.pos);
        }
        // leaving Insert steps back onto the last typed char, as vim does
        let col = if self.mode.is_typing() && mode == Mode::Normal {
            self.view.cursor.pos.col.saturating_sub(1)
        } else {
            self.view.cursor.pos.col
        };
        self.mode = mode;
        // after a block's `I`, `A` or `c`, on its top left, as vim
        let pos = block_start.unwrap_or(Position::new(self.view.cursor.pos.line, col));
        self.place_cursor(pos);
    }

    /// The run of chars around the cursor that `is_part` accepts (none when the cursor isn't
    /// on one), for `gx`, `gf` and `<Space>sw`; on a Markdown preview, of the page.
    pub fn text_under_cursor(&self, is_part: impl Fn(char) -> bool) -> Option<String> {
        let (text, col): (Vec<char>, usize) = match &self.view.preview {
            Some(preview) => {
                let Position { line, col } = preview.cursor.get();
                let lines = preview.lines.borrow();
                let text = lines.get(line).map(|text| text.chars().collect());
                (text.unwrap_or_default(), col)
            }
            None => {
                let Position { line, col } = self.view.cursor.pos;
                (self.doc.buffer.line(line).chars().collect(), col)
            }
        };
        if !text.get(col).is_some_and(|&c| is_part(c)) {
            return None;
        }
        let start = (0..col)
            .rev()
            .take_while(|&i| is_part(text[i]))
            .last()
            .unwrap_or(col);
        Some(text[start..].iter().take_while(|&&c| is_part(c)).collect())
    }

    /// `gi`: INSERT mode where it was last left (at the cursor when it never was).
    fn insert_where_left(&mut self) {
        let at = self.view.last_insert.unwrap_or(self.view.cursor.pos);
        self.set_mode(Mode::Insert);
        self.place_cursor(at);
    }

    fn insert(&mut self, text: &str) {
        let at = self.view.cursor.pos;
        self.doc.buffer.insert(at, text);
        self.place_cursor(position_after(at, text));
    }

    fn delete_backward(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        let start = if col > 0 {
            Position::new(line, col - 1)
        } else if line > 0 {
            Position::new(line - 1, self.doc.buffer.line_len(line - 1))
        } else {
            return;
        };
        self.doc.buffer.remove(start, self.view.cursor.pos);
        self.place_cursor(start);
    }

    fn delete_forward(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        let is_last_line = line + 1 == self.doc.buffer.line_count();
        let end = if col < self.doc.buffer.line_len(line) {
            Position::new(line, col + 1)
        } else if self.mode.is_typing() && !is_last_line {
            Position::new(line + 1, 0)
        } else {
            return;
        };
        self.doc.buffer.remove(self.view.cursor.pos, end);
        self.place_cursor(self.view.cursor.pos);
    }

    /// `:w {path}`: a copy of the text goes to `path`; a file with no name takes it instead.
    fn write_to(&mut self, path: &Path, force: bool) {
        if self.doc.buffer.path().is_none() {
            self.save_as(path, force);
            return;
        }
        if self.doc.is_file(path) {
            self.save(force);
            return;
        }
        if path.exists() && !force {
            self.status = Some("E13: File exists (add ! to override)".to_string());
            return;
        }
        self.doc.buffer.commit_change(self.view.change_start);
        self.status = Some(match self.doc.buffer.write_copy(path) {
            Ok(()) => format!(
                "\"{}\" written, {}",
                path.display(),
                counted(self.doc.buffer.line_count(), "line")
            ),
            Err(error) => format!("save failed: {error}"),
        });
    }

    /// `:sav {path}`: the file is saved under `path`, which is its name from now on.
    fn save_as(&mut self, path: &Path, force: bool) {
        if self.doc.is_file(path) {
            self.save(force);
            return;
        }
        if path.exists() && !force {
            self.status = Some("E13: File exists (add ! to override)".to_string());
            return;
        }
        // one that can't be written is no name for the file
        if let Err(error) = self.doc.buffer.write_copy(path) {
            self.status = Some(format!("save failed: {error}"));
            return;
        }
        self.doc.rename(path.to_path_buf());
        // whether to write over a file at `path` is settled above
        self.save(true);
    }

    /// Reports the outcome in the status bar; returns whether the file was written. One that
    /// another program changed is only written with `force`.
    fn save(&mut self, force: bool) -> bool {
        // text typed so far becomes its own undo step, so "modified" is right after the save
        self.doc.buffer.commit_change(self.view.change_start);
        let name = self
            .doc
            .buffer
            .path()
            .map_or_else(String::new, |path| path.display().to_string());
        let result = self.doc.save(force);
        self.status = Some(match &result {
            Ok(()) => format!(
                "\"{name}\" written, {}",
                counted(self.doc.buffer.line_count(), "line")
            ),
            Err(error) => format!("save failed: {error}"),
        });
        result.is_ok()
    }

    /// After the active file's text was read again: the cursor and the selection's other end
    /// stay on it, and folds, whose lines may be others now, open.
    fn keep_view_on_text(&mut self) {
        self.view.folds = Folds::default();
        self.place_cursor(self.view.cursor.pos);
        let line = self.view.anchor.line.min(self.doc.buffer.last_line());
        let col = self.view.anchor.col;
        let col = col.min(last_col(&self.doc.buffer, line, self.mode));
        self.view.anchor = Position::new(line, col);
    }

    /// Moves the cursor to `pos`, kept within what the mode allows, and remembers its column.
    /// The cursor to `pos`, kept on the text: on the last line when `pos` is below it, and on
    /// the line's last char when past its end.
    fn place_cursor(&mut self, pos: Position) {
        let line = pos.line.min(self.doc.buffer.last_line());
        let col = pos.col.min(last_col(&self.doc.buffer, line, self.mode));
        self.view.cursor = Cursor::at(Position::new(line, col));
    }
}

/// Where `text` ends once it is put in at `at`.
fn position_after(at: Position, text: &str) -> Position {
    match text.rsplit_once('\n') {
        Some((before, after)) => Position::new(
            at.line + before.matches('\n').count() + 1,
            after.chars().count(),
        ),
        None => Position::new(at.line, at.col + text.chars().count()),
    }
}

fn matches_on(
    search: &Search,
    buffer: &Buffer,
    lines: std::ops::Range<usize>,
) -> Vec<(Position, Position)> {
    lines
        .filter(|&line| line < buffer.line_count())
        .flat_map(|line| {
            search
                .matches_on(buffer, line)
                .into_iter()
                .map(move |(start, end)| (Position::new(line, start), Position::new(line, end)))
        })
        .collect()
}

/// Whether `action` may leave the cursor in a closed fold: moving up or down a line, to a
/// line (`G`, `gg`) or scrolling. Anything else that moves it or changes the text opens the
/// folds it is in.
fn keeps_folds_closed(action: &Action) -> bool {
    match action {
        Action::Move { motion, .. } => matches!(
            motion,
            Motion::Up | Motion::Down | Motion::FirstLine | Motion::LastLine | Motion::WindowMiddle
        ),
        Action::Scroll { .. } | Action::Fold(_) => true,
        _ => false,
    }
}

/// Where an Insert session's undo step ends early: after LazyVim's `,` `.` `;` break points,
/// and at an arrow key, which in vim starts a new insert.
fn breaks_undo_in_insert(action: &Action) -> bool {
    matches!(
        action,
        Action::InsertChar(',' | '.' | ';') | Action::Move { .. } | Action::MoveLines { .. }
    )
}

#[cfg(test)]
impl Editor {
    /// An editor whose clipboard lives in memory.
    pub fn for_test(buffer: Buffer) -> Self {
        let clipboard = crate::vim::register::fake::FakeClipboard::default();
        Self::new(buffer, Box::new(clipboard))
    }

    pub fn with_cursor(buffer: Buffer, pos: Position) -> Self {
        let mut editor = Self::for_test(buffer);
        editor.place_cursor(pos);
        editor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use crate::testing::{assert_normal, editor_after, keys, marked, type_keys, typed_into};

    #[test]
    fn n_always_searches_down_and_capital_n_up_as_lazyvim() {
        assert_normal(&[
            ("x1\nx2\n|x3\nx4", "?x<CR>", "x1\n|x2\nx3\nx4"),
            ("x1\nx2\n|x3\nx4", "?x<CR>n", "x1\nx2\n|x3\nx4"),
            ("x1\nx2\n|x3\nx4", "?x<CR>N", "|x1\nx2\nx3\nx4"),
            ("a\n|a\na", "#", "|a\na\na"),
            ("a\n|a\na", "#n", "a\n|a\na"),
            ("a\n|a\na", "/a<CR>N", "a\n|a\na"),
        ]);
        let editor = editor_after(Buffer::from_text("x\nx"), "j?x<CR>nn");
        assert_eq!(
            editor.status(),
            Some("search hit BOTTOM, continuing at TOP")
        );
    }

    #[test]
    fn undo_puts_the_cursor_back_where_neovim_does() {
        // where the cursor was before the change, as Neovim
        assert_normal(&[
            ("abc |def ghi", "dwu", "abc |def ghi"),
            ("abcd|ef", "xu", "abcd|ef"),
            ("abc |def", ">>u", "abc |def"),
            ("one\n  tw|o\nthree", "ddu", "one\n  tw|o\nthree"),
            ("one\n|two", "ddu", "one\n|two"),
            ("o|ne\ntwo", "yyjpu", "one\nt|wo"),
            ("|abcdef\nxyz", "xjlu", "|abcdef\nxyz"),
            ("|abc", "Axyz<Esc>u", "ab|c"),
            ("a|bc\ndef", "onew<Esc>u", "a|bc\ndef"),
            ("abc |def ghi", "cwX<Esc>u", "abc |def ghi"),
            ("abc|def", "iXY<Esc>u", "abc|def"),
            ("abc\nd|ef", "Onew<Esc>u", "abc\nd|ef"),
            ("a|bc\ndef", "Ju", "a|bc\ndef"),
        ]);
    }

    #[test]
    fn normal_mode_keys() {
        assert_normal(&[
            ("a|bc", "x", "a|c"),
            ("ab|c", "x", "a|b"),
            ("|\nabc", "x", "|\nabc"),
            ("a|bc\ndef", "jl", "abc\nde|f"),
            ("a|bc", "$0", "|abc"),
        ]);
    }

    #[test]
    fn insert_mode_keys() {
        let cases = [
            ("a|c", "ib", "ab|c"),
            ("ab|", "ac", "abc|"),
            ("a|b", "a<CR>", "ab\n|"),
            ("ab|c", "i<CR>", "ab\n|c"),
            ("ab\n|c", "i<BS>", "ab|c"),
            ("|ab", "i<BS>", "|ab"),
            ("a|b\nc", "a<Del>", "ab|c"),
            ("a|b", "a<Del>", "ab|"),
            ("|a", "i<Tab>", "  |a"),
            ("|a", "a<Tab>", "a |"),
            ("|a", "i12", "12|a"),
        ];
        for (start, keys, expected) in cases {
            assert_eq!(
                type_keys(start, keys),
                (expected.to_string(), Mode::Insert),
                "{keys:?} on {start:?}"
            );
        }
    }

    #[test]
    fn gi_inserts_where_insert_mode_was_left() {
        assert_normal(&[
            ("|ab\ncd", "Ax<Esc>jgiy<Esc>", "abx|y\ncd"),
            ("a|b", "giy<Esc>", "a|yb"),
        ]);
    }

    #[test]
    fn g_semicolon_and_comma_go_through_the_changes() {
        assert_normal(&[
            ("|a\nb\nc\nd", "xjjxggg;", "\nb\n|\nd"),
            ("|a\nb\nc\nd", "xjjxggg;g;", "|\nb\n\nd"),
            ("|a\nb\nc\nd", "xjjxgg2g;g,", "\nb\n|\nd"),
            ("|ab\nc", "xxjg;", "|\nc"),
        ]);
        let editor = editor_after(Buffer::from_text("a"), "g;");
        assert_eq!(editor.status(), Some("E664: changelist is empty"));
        let editor = editor_after(Buffer::from_text("a\nb"), "xjg;g;");
        assert_eq!(editor.status(), Some("E662: At start of changelist"));
        let editor = editor_after(Buffer::from_text("a\nb"), "xjg;g,");
        assert_eq!(editor.status(), Some("E663: At end of changelist"));
    }

    #[test]
    fn g_star_finds_the_word_inside_longer_words() {
        assert_normal(&[
            ("|ab abc ab", "*", "ab abc |ab"),
            ("|ab abc ab", "g*", "ab |abc ab"),
            ("ab abc |ab", "g#", "ab |abc ab"),
        ]);
    }

    #[test]
    fn undo_goes_on_after_the_file_is_opened_again() {
        let dir = crate::testing::TempDir::new("undo-again");
        let (path, undo) = (dir.join("f.txt"), dir.join("undo"));
        std::fs::write(&path, "ab\n").unwrap();
        let session = |buffer: Buffer, keys: &str| {
            let editor =
                Editor::with_cursor(buffer, Position::default()).with_undo_folder(undo.clone());
            let mut session = crate::session::Session::new(editor);
            session.press(keys);
            session.into_editor()
        };
        session(Buffer::open(&path).unwrap(), "x:w<CR>");
        // opened at start, with `:e` and reloaded with `:e!`
        let editor = session(Buffer::open(&path).unwrap(), "u");
        assert_eq!(editor.buffer().text(), "ab");
        let keys = format!(":e {}<CR>u", path.display());
        let editor = session(Buffer::from_text(""), &keys);
        assert_eq!(editor.buffer().text(), "ab");
        let editor = session(Buffer::open(&path).unwrap(), "ix<Esc>:e!<CR>u");
        assert_eq!(editor.buffer().text(), "ab");
    }

    #[test]
    fn write_with_a_path_writes_a_copy_or_names_a_new_file() {
        let dir = crate::testing::TempDir::new("write-to");
        let path = |name: &str| dir.join(name);
        let read = |name: &str| std::fs::read_to_string(path(name)).ok();
        // a file with no name takes the path
        let keys = format!("iab<Esc>:w {}<CR>", path("new.txt").display());
        let editor = editor_after(Buffer::from_text(""), &keys);
        assert_eq!(read("new.txt").as_deref(), Some("ab\n"));
        assert_eq!(editor.buffer().path(), Some(path("new.txt").as_path()));
        assert!(!editor.buffer().is_dirty());
        // a named file writes a copy and keeps its name and its unsaved state
        std::fs::write(path("a.txt"), "a\n").unwrap();
        let keys = format!("x:w {}<CR>", path("copy.txt").display());
        let editor = editor_after(Buffer::open(&path("a.txt")).unwrap(), &keys);
        assert_eq!(read("copy.txt").as_deref(), Some("\n"));
        assert_eq!(read("a.txt").as_deref(), Some("a\n"));
        assert_eq!(editor.buffer().path(), Some(path("a.txt").as_path()));
        assert!(editor.buffer().is_dirty());
        // an existing file needs !
        let keys = format!(":w {}<CR>", path("copy.txt").display());
        let editor = editor_after(Buffer::open(&path("a.txt")).unwrap(), &keys);
        assert_eq!(
            editor.status(),
            Some("E13: File exists (add ! to override)")
        );
        let keys = format!(":w! {}<CR>", path("copy.txt").display());
        editor_after(Buffer::open(&path("a.txt")).unwrap(), &keys);
        assert_eq!(read("copy.txt").as_deref(), Some("a\n"));
    }

    #[test]
    fn saveas_saves_under_a_new_name_from_now_on() {
        let dir = crate::testing::TempDir::new("saveas");
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        let keys = format!("x:sav {}<CR>", dir.join("b.rs").display());
        let editor = editor_after(Buffer::open(&dir.join("a.txt")).unwrap(), &keys);
        assert_eq!(std::fs::read_to_string(dir.join("b.rs")).unwrap(), "\n");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
        assert_eq!(editor.buffer().path(), Some(dir.join("b.rs").as_path()));
        assert!(!editor.buffer().is_dirty());
        // highlighting follows the new name
        assert_eq!(editor.language_name(), Some("Rust"));
        let keys = format!(":sav {}<CR>", dir.join("b.rs").display());
        let editor = editor_after(Buffer::open(&dir.join("a.txt")).unwrap(), &keys);
        assert_eq!(
            editor.status(),
            Some("E13: File exists (add ! to override)")
        );
    }

    #[test]
    fn zz_saves_and_closes_zq_closes_without_saving() {
        let dir = crate::testing::TempDir::new("zz");
        let path = dir.join("f");
        std::fs::write(&path, "ab\n").unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "xZZ");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n");
        assert_eq!(active_name(&editor), "[No Name]");
        let editor = editor_after(Buffer::open(&path).unwrap(), "xZQ");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n");
        assert_eq!(active_name(&editor), "[No Name]");
        assert!(editor_after(Buffer::default(), "ZQ").should_quit());
    }

    #[test]
    fn escape_and_ctrl_c_step_back_onto_the_last_typed_char() {
        assert_normal(&[
            ("|", "iab<Esc>", "a|b"),
            ("|x", "i<Esc>", "|x"),
            ("|", "iab<C-c>", "a|b"),
        ]);
    }

    #[test]
    fn ctrl_c_in_normal_mode_explains_how_to_exit() {
        let editor = editor_after(Buffer::from_text("a"), "<C-c>");
        assert!(!editor.should_quit());
        assert!(editor.status().unwrap().contains(":qa"));
    }

    #[test]
    fn ctrl_z_and_suspend_ask_once_to_suspend_keeping_the_mode() {
        for (keys, mode) in [
            ("<C-z>", Mode::Normal),
            ("v<C-z>", Mode::Visual),
            ("V<C-z>", Mode::VisualLine),
            (":suspend<CR>", Mode::Normal),
            (":st<CR>", Mode::Normal),
        ] {
            let mut editor = editor_after(Buffer::from_text("a"), keys);
            assert_eq!(editor.mode(), mode, "{keys}");
            assert!(editor.take_suspend(), "{keys}");
            assert!(!editor.take_suspend(), "{keys}");
            assert!(!editor.should_quit(), "{keys}");
        }
        assert!(!editor_after(Buffer::from_text("a"), "i<C-z>").take_suspend());
    }

    #[test]
    fn the_command_line_collects_typed_text() {
        let editor = editor_after(Buffer::from_text("a"), ":wq<BS>1");
        assert_eq!(editor.mode(), Mode::Command);
        assert_eq!(editor.command_line(), "w1");
    }

    #[test]
    fn up_and_down_bring_back_earlier_commands() {
        let line = |keys: &str| {
            let keys = format!(":noh<CR>:s/a/b/<CR>:{keys}");
            editor_after(Buffer::from_text("a"), &keys)
                .command_line()
                .to_string()
        };
        assert_eq!(line("<Up>"), "s/a/b/");
        assert_eq!(line("<Up><Up>"), "noh");
        assert_eq!(line("<Up><Up><Up>"), "noh");
        // only those starting with what was typed; past the newest, what was typed
        assert_eq!(line("n<Up>"), "noh");
        assert_eq!(line("n<Up><Down>"), "n");
        // Ctrl+P / Ctrl+N: every one
        assert_eq!(line("n<C-p>"), "s/a/b/");
        assert_eq!(line("n<C-p><C-p><C-n>"), "s/a/b/");
        // typing starts again from what is on the line
        assert_eq!(line("<Up><BS><BS><BS><Up>"), "s/a/b/");
        // a command run again is the newest once
        let keys = ":noh<CR>:s/a/b/<CR>:noh<CR>:<Up><Up><Up>";
        let editor = editor_after(Buffer::from_text("a"), keys);
        assert_eq!(editor.command_line(), "s/a/b/");
    }

    #[test]
    fn tab_completes_the_command_line_and_cycles_through_the_matches() {
        let editor = editor_after(Buffer::from_text("a"), ":sp<Tab>");
        assert_eq!(editor.command_line(), "split");
        let editor = editor_after(Buffer::from_text("a"), ":'<lt>,'>su<Tab>");
        assert_eq!(editor.command_line(), "'<,'>substitute");
        let editor = editor_after(Buffer::from_text("a"), ":q<Tab><Tab>");
        assert_eq!(editor.command_line(), "quit");
        let matches = editor
            .command_completions()
            .map(|(words, at)| (words.to_vec(), at));
        let words = vec!["qall".to_string(), "quit".to_string()];
        assert_eq!(matches, Some((words, Some(1))));
        // past the last one, what was typed; typing ends the list
        let editor = editor_after(Buffer::from_text("a"), ":q<Tab><Tab><Tab>");
        assert_eq!(editor.command_line(), "q");
        let editor = editor_after(Buffer::from_text("a"), ":q<Tab>!");
        assert_eq!(editor.command_line(), "qall!");
        assert!(editor.command_completions().is_none());
        let editor = editor_after(Buffer::from_text("a"), ":zzz<Tab>");
        assert_eq!(editor.command_line(), "zzz");
    }

    #[test]
    fn leaving_the_command_line_runs_nothing() {
        for keys in [":q<Esc>", ":q<C-c>", ":<BS>", ":<CR>"] {
            let editor = editor_after(Buffer::from_text("a"), keys);
            assert_eq!(editor.mode(), Mode::Normal, "{keys}");
            assert!(!editor.should_quit(), "{keys}");
            assert_eq!(editor.status(), None, "{keys}");
        }
    }

    #[test]
    fn quit_closes_the_file_and_quits_only_an_empty_editor() {
        let editor = editor_after(Buffer::from_text("a"), ":q<CR>");
        assert!(!editor.should_quit());
        assert_eq!(active_name(&editor), "[No Name]");
        assert!(editor_after(Buffer::from_text("a"), ":q<CR>:q<CR>").should_quit());
        assert!(editor_after(Buffer::from_text("a"), ":qa<CR>").should_quit());
    }

    #[test]
    fn quit_refuses_to_drop_unsaved_changes() {
        let editor = editor_after(Buffer::from_text("a"), "x:q<CR>");
        assert!(!editor.should_quit());
        assert_eq!(
            editor.status(),
            Some("E37: No write since last change (add ! to override)")
        );
        assert_eq!(editor.buffer().line(0).to_string(), "");
        assert!(editor.buffer().is_dirty());

        let editor = editor_after(Buffer::from_text("a"), "x:q!<CR>");
        assert!(!editor.should_quit());
        assert!(!editor.buffer().is_dirty());
        assert!(editor_after(Buffer::from_text("a"), "x:qa!<CR>").should_quit());
    }

    #[test]
    fn write_quit_saves_then_closes_the_file() {
        let dir = crate::testing::TempDir::new("editor");
        for command in ["wq", "x"] {
            let path = dir.join(command);
            std::fs::write(&path, "ab\n").unwrap();
            let editor = editor_after(Buffer::open(&path).unwrap(), &format!("x:{command}<CR>"));
            assert!(!editor.should_quit(), "{command}");
            assert_eq!(active_name(&editor), "[No Name]", "{command}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n", "{command}");
        }
    }

    #[test]
    fn write_quit_stays_open_when_the_write_fails() {
        let editor = editor_after(Buffer::from_text("a"), "x:wq<CR>");
        assert!(!editor.should_quit());
        assert_eq!(editor.status(), Some("save failed: no file name"));
    }

    #[test]
    fn undo_and_redo() {
        assert_normal(&[
            ("a|bc", "xu", "a|bc"),
            ("a|bc", "xxu", "a|c"),
            ("a|bc", "xxuu", "a|bc"),
            ("a|bc", "xxuu<C-r>", "a|c"),
            ("|abc", "ifoo<Esc>u", "|abc"),
            ("|abc", "ifoo<Esc>u<C-r>", "|fooabc"),
            ("a\n|b\nc", "ddu", "a\n|b\nc"),
            ("a\n|b\nc", "ddu<C-r>", "a\n|c"),
            ("|a b c", "dwdw2u", "|a b c"),
            ("|a b c", "dwdw2u2<C-r>", "|c"),
            ("|abc", "u", "|abc"),
            ("|ab", "yypu", "|ab"),
            ("|abc", "cwX<Esc>u", "|abc"),
            ("|abc", "vldu", "|abc"),
            ("|", "ia<Esc>ab<Esc>u", "|a"),
            ("|ab\ncd", "ddpu", "|cd"),
            ("a\nb|cd\ne", "ddu", "a\nb|cd\ne"),
            ("ab\nb|cd\ne", "dku", "a|b\nbcd\ne"),
            ("ab|cd", "d0u", "|abcd"),
        ]);
    }

    #[test]
    fn typing_a_comma_period_or_semicolon_ends_an_undo_step_as_in_lazyvim() {
        assert_normal(&[
            ("|", "ia;b<Esc>u", "a|;"),
            ("|", "ia;b<Esc>uu", "|"),
            ("|", "ix, y. z<Esc>u", "x, y|."),
            ("|", "ix, y. z<Esc>uu", "x|,"),
            ("|", "ia;<CR>b;<CR>c<Esc>u", "a;\nb|;"),
            ("|", "ia;<CR>b;<CR>c<Esc>uu", "a|;"),
            ("|", "ia;b<Esc>uu<C-r><C-r>", "a;|b"),
            ("|", "iab<Esc>u", "|"),
        ]);
    }

    #[test]
    fn an_arrow_key_in_insert_mode_starts_a_new_undo_step() {
        assert_normal(&[
            ("|", "iab<Left>c<Esc>u", "a|b"),
            ("|", "iab<Left>c<Esc>uu", "|"),
        ]);
    }

    #[test]
    fn a_click_in_insert_mode_starts_a_new_undo_step() {
        let mut session = Session::new(Editor::for_test(Buffer::default()));
        let type_keys = |session: &mut Session, notation| {
            keys(notation)
                .into_iter()
                .for_each(|key| session.handle_key(key))
        };
        type_keys(&mut session, "iab");
        session.editor_mut().click(Position::new(0, 0));
        type_keys(&mut session, "c<Esc>u");
        let editor = session.editor();
        assert_eq!(marked(editor.buffer(), editor.cursor().pos), "|ab");
    }

    #[test]
    fn dot_repeats_a_whole_insert_across_its_undo_steps() {
        assert_normal(&[("|x", "ia;b<Esc>.", "a;a;|bbx")]);
    }

    #[test]
    fn undo_reports_when_there_is_nothing_left() {
        let editor = editor_after(Buffer::from_text("a"), "u");
        assert_eq!(editor.status(), Some("Already at oldest change"));
        let editor = editor_after(Buffer::from_text("a"), "<C-r>");
        assert_eq!(editor.status(), Some("Already at newest change"));
    }

    #[test]
    fn undoing_every_change_makes_the_buffer_unmodified() {
        assert!(editor_after(Buffer::from_text("a"), "xu:qa<CR>").should_quit());
        assert!(!editor_after(Buffer::from_text("a"), "xu<C-r>:qa<CR>").should_quit());
    }

    #[test]
    fn undo_after_saving_counts_as_modified() {
        let dir = crate::testing::TempDir::new("undo");
        let path = dir.join("file");
        std::fs::write(&path, "ab\n").unwrap();

        let editor = editor_after(Buffer::open(&path).unwrap(), "x:w<CR>u");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n");
        assert!(editor.buffer().is_dirty());
    }

    #[test]
    fn saving_mid_insert_keeps_modified_accurate() {
        let dir = crate::testing::TempDir::new("insert-save");
        let path = dir.join("file");
        std::fs::write(&path, "a\n").unwrap();

        let editor = editor_after(Buffer::open(&path).unwrap(), "ix<C-s>");
        assert!(!editor.buffer().is_dirty());
        let editor = editor_after(Buffer::open(&path).unwrap(), "ix<C-s>y<Esc>");
        assert!(editor.buffer().is_dirty());
    }

    #[test]
    fn edit_opens_files_in_tabs() {
        let dir = crate::testing::TempDir::new("edit");
        let (first, second) = (dir.join("first"), dir.join("second"));
        std::fs::write(&first, "one\n").unwrap();
        std::fs::write(&second, "two\nlines\n").unwrap();
        let open = |keys: &str| {
            let keys = keys
                .replace("FIRST", &first.display().to_string())
                .replace("SECOND", &second.display().to_string());
            editor_after(Buffer::open(&first).unwrap(), &keys)
        };
        let tab_names = |editor: &Editor| {
            let (tabs, active) = editor.tabs();
            (
                tabs.iter().map(|doc| doc.name()).collect::<Vec<_>>(),
                active,
            )
        };

        let editor = open("j:e SECOND<CR>");
        assert_eq!(editor.buffer().path(), Some(second.as_path()));
        assert_eq!(editor.cursor().pos, Position::default());
        assert_eq!(
            editor.status(),
            Some(format!("\"{}\" 2 lines", second.display()).as_str())
        );
        assert_eq!(
            tab_names(&editor),
            (vec!["first".into(), "second".into()], 1)
        );

        // unsaved changes stay in their tab
        let editor = open("x:e SECOND<CR>");
        assert_eq!(editor.buffer().path(), Some(second.as_path()));
        assert!(editor.tabs().0[0].buffer().is_dirty());

        // a file that is already open is switched to, not opened twice
        let editor = open("j:e SECOND<CR>:e FIRST<CR>");
        assert_eq!(
            tab_names(&editor),
            (vec!["first".into(), "second".into()], 0)
        );
        assert_eq!(editor.cursor().pos.line, 0);

        let editor = open("x:e!<CR>");
        assert_eq!(editor.buffer().line(0).to_string(), "one");
        assert!(!editor.buffer().is_dirty());
        assert_eq!(
            editor.status(),
            Some(format!("\"{}\" 1 line", first.display()).as_str())
        );
        let editor = open("x:e<CR>");
        assert!(editor.status().unwrap().starts_with("E37"));
    }

    /// An editor with files `a`, `b`, `c` open in tabs (each holding its own name), `a` active.
    fn three_tabs(dir_name: &str, keys: &str) -> (Editor, crate::testing::TempDir) {
        let dir = crate::testing::TempDir::new(dir_name);
        for name in ["a", "b", "c"] {
            std::fs::write(dir.join(name), format!("{name}\n")).unwrap();
        }
        // open b and c, then go back two tabs to a
        let open = format!(
            ":e {}<CR>:e {}<CR>HH",
            dir.join("b").display(),
            dir.join("c").display()
        );
        let editor = editor_after(
            Buffer::open(&dir.join("a")).unwrap(),
            &format!("{open}{keys}"),
        );
        (editor, dir)
    }

    fn active_name(editor: &Editor) -> String {
        editor.document().name()
    }

    #[test]
    fn tabs_cycle_with_h_l_and_brackets() {
        for (keys, expected) in [
            ("", "a"),
            ("L", "b"),
            ("2L", "c"),
            ("3L", "a"),
            ("H", "c"),
            ("]b]b[b", "b"),
        ] {
            let (editor, _dir) = three_tabs("cycle", keys);
            assert_eq!(active_name(&editor), expected, "{keys:?}");
        }
    }

    #[test]
    fn each_tab_keeps_its_cursor_and_text() {
        let (editor, _dir) = three_tabs("keep", "jxLLxH");
        assert_eq!(active_name(&editor), "b");
        let (tabs, _) = editor.tabs();
        let lines: Vec<String> = tabs
            .iter()
            .map(|doc| doc.buffer().line(0).to_string())
            .collect();
        assert_eq!(lines, ["", "b", ""]);
    }

    #[test]
    fn closing_a_tab_activates_its_neighbour() {
        let (editor, _dir) = three_tabs("close", "L:bd<CR>");
        let (tabs, active) = editor.tabs();
        assert_eq!(
            tabs.iter().map(|doc| doc.name()).collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(active, 1);

        let (editor, _) = three_tabs("close", "x:bd<CR>");
        assert!(editor.status().unwrap().starts_with("E89"));
        assert_eq!(editor.tabs().0.len(), 3);
        let (editor, _) = three_tabs("close", "x:bd!<CR>:bd<CR>:bd<CR>");
        assert_eq!(editor.tabs().0.len(), 1);
        assert_eq!(active_name(&editor), "[No Name]");
    }

    #[test]
    fn quitting_checks_every_tab() {
        let (editor, _dir) = three_tabs("quit", "LxH:qa<CR>");
        assert!(!editor.should_quit());
        assert_eq!(
            editor.status(),
            Some("E162: No write since last change for buffer \"b\"")
        );

        let (editor, dir) = three_tabs("quit", "xLx:wqa<CR>");
        assert!(editor.should_quit());
        assert_eq!(std::fs::read_to_string(dir.join("a")).unwrap(), "\n");
        assert_eq!(std::fs::read_to_string(dir.join("b")).unwrap(), "\n");
        assert_eq!(std::fs::read_to_string(dir.join("c")).unwrap(), "c\n");
    }

    #[test]
    fn edit_without_any_file_name_is_reported() {
        let editor = editor_after(Buffer::from_text("a"), ":e<CR>");
        assert_eq!(editor.status(), Some("E32: No file name"));
    }

    #[test]
    fn unknown_commands_are_reported() {
        let editor = editor_after(Buffer::from_text("a"), ":nope<CR>");
        assert_eq!(editor.status(), Some("E492: Not an editor command: nope"));
    }

    #[test]
    fn reading_a_shorter_file_again_keeps_the_cursor_on_the_text() {
        let dir = crate::testing::TempDir::new("reload-shorter");
        let path = dir.join("a.txt");
        std::fs::write(&path, "a\nb\n").unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "Gonew<Esc>:e!<CR>l");
        assert_eq!(editor.buffer().text(), "a\nb");
        assert_eq!(editor.cursor().pos.line, 1);
    }

    #[test]
    fn a_file_changed_by_another_program_is_only_overwritten_when_forced() {
        let dir = crate::testing::TempDir::new("changed-outside");
        let path = dir.join("a.txt");
        let on_disk = || std::fs::read_to_string(&path).unwrap();
        for save in [":w<CR>", ":wa<CR>", ":wq<CR>"] {
            std::fs::write(&path, "a\n").unwrap();
            let mut editor = editor_after(Buffer::open(&path).unwrap(), "x");
            std::fs::write(&path, "theirs\n").unwrap();
            editor = typed_into(editor, save);
            assert_eq!(on_disk(), "theirs\n", "{save}");
            assert!(editor.buffer().is_dirty(), "{save}");
            let status = editor.status().unwrap_or_default();
            assert!(status.contains("changed on disk"), "{save}: {status}");

            editor = typed_into(editor, ":w!<CR>");
            assert_eq!(on_disk(), "\n", "{save}");
            // what yked wrote itself is no change by another program
            editor = typed_into(editor, "ib<Esc>:w<CR>");
            assert_eq!(on_disk(), "b\n", "{save}");
        }
        // written again with the same text, or deleted: nothing is lost by saving
        let mut editor = editor_after(Buffer::open(&path).unwrap(), "ix<Esc>");
        std::fs::write(&path, "b\n").unwrap();
        editor = typed_into(editor, ":w<CR>");
        assert_eq!(on_disk(), "xb\n");
        std::fs::remove_file(&path).unwrap();
        typed_into(editor, ":w<CR>");
        assert_eq!(on_disk(), "xb\n");
    }

    #[test]
    fn a_file_with_no_bytes_gets_a_final_newline_once_it_is_changed() {
        let dir = crate::testing::TempDir::new("no-bytes");
        let path = dir.join("a.txt");
        // as Neovim writes them
        for (keys, expected) in [
            ("ia<Esc>", "a\n"),
            ("ia<Esc>x", "\n"),
            ("", ""),
            ("ia<Esc>u", ""),
        ] {
            std::fs::write(&path, "").unwrap();
            let editor = editor_after(Buffer::open(&path).unwrap(), &format!("{keys}:w<CR>"));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), expected, "{keys}");
            // and what it wrote is no change by another program
            typed_into(editor, "ib<Esc>:w<CR>");
            assert!(std::fs::read_to_string(&path).unwrap().contains('b'));
        }
    }

    #[test]
    fn a_final_newline_added_by_another_program_is_taken_in() {
        let dir = crate::testing::TempDir::new("newline-outside");
        let path = dir.join("a.txt");
        std::fs::write(&path, "a").unwrap();
        let mut editor = editor_after(Buffer::open(&path).unwrap(), "");
        std::fs::write(&path, "a\n").unwrap();
        editor.reload_changed_files();
        typed_into(editor, "ib<Esc>:w<CR>");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ba\n");
    }

    #[test]
    fn lines_added_to_a_crlf_file_end_as_its_others() {
        let dir = crate::testing::TempDir::new("crlf-edits");
        let path = dir.join("a.txt");
        let cases = [
            ("ox<Esc>", "a\r\nx\r\nb\r\n"),
            ("Ox<Esc>", "x\r\na\r\nb\r\n"),
            ("Ax<CR>y<Esc>", "ax\r\ny\r\nb\r\n"),
            ("yyp", "a\r\na\r\nb\r\n"),
            ("yyGp", "a\r\nb\r\na\r\n"),
            ("Vjrx", "x\r\nx\r\n"),
            ("ox<Esc>u", "a\r\nb\r\n"),
            (":s/a/1\\r2/<CR>", "1\r\n2\r\nb\r\n"),
        ];
        for (keys, expected) in cases {
            std::fs::write(&path, "a\r\nb\r\n").unwrap();
            editor_after(Buffer::open(&path).unwrap(), &format!("{keys}:w<CR>"));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), expected, "{keys}");
        }
    }

    #[test]
    fn writing_to_the_files_own_name_is_saving_it() {
        for (command, name) in [("w", "a.txt"), ("sav", "a.txt"), ("w", "./a.txt")] {
            let dir = crate::testing::TempDir::new("write-own-name");
            let file = dir.join("a.txt");
            std::fs::write(&file, "one\n").unwrap();
            let editor = editor_after(Buffer::open(&file).unwrap(), "x");
            std::fs::write(&file, "theirs\n").unwrap();
            let path = dir.join(name);
            let editor = typed_into(editor, &format!(":{command} {}<CR>", path.display()));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs\n");
            assert!(editor.status().unwrap().contains("changed on disk"));
            let editor = typed_into(editor, &format!(":{command}! {}<CR>", path.display()));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "ne\n");
            assert!(!editor.buffer().is_dirty(), "{command} {name}");
        }
    }

    #[test]
    fn saving_under_a_name_that_fails_keeps_the_old_name() {
        let dir = crate::testing::TempDir::new("sav-fails");
        let file = dir.join("a.txt");
        std::fs::write(&file, "one\n").unwrap();
        let keys = format!(":sav {}<CR>", dir.join("missing").join("b.txt").display());
        let editor = editor_after(Buffer::open(&file).unwrap(), &keys);
        assert_eq!(editor.buffer().path(), Some(file.as_path()));
        assert!(editor.status().unwrap().starts_with("save failed"));
    }

    #[test]
    fn backspace_in_replace_mode_only_moves_after_the_cursor_moved() {
        assert_eq!(
            type_keys("|abcdef", "Rxy<Right><Right><BS>"),
            ("xyc|def".to_string(), Mode::Replace)
        );
    }

    #[test]
    fn huge_counts_come_to_an_end() {
        for keys in [
            "u", "<C-r>", "L", "H", "g;", "n", "N", "*", "j", "w", "b", "e", "x", "~", "J", "gJ",
            "]h", "dd", "yy", ">>", "fa", "}", "%", "<C-d>", "<C-e>", "ix<Esc>", "ob<Esc>", "rx",
            "dw", "<C-a>", ".", "da(", "dia", "<C-w>+", "vj",
        ] {
            let started = std::time::Instant::now();
            editor_after(
                Buffer::from_text("a (a) 1\na b\nc"),
                &format!("/a<CR>x999999999999{keys}"),
            );
            assert!(started.elapsed().as_secs() < 5, "{keys}");
        }
    }

    #[test]
    fn marks_follow_edits_by_chars() {
        assert_normal(&[
            ("éé |x", "mxIé<Esc>`x", "ééé |x"),
            ("|é x", "fxmx0x`x", " |x"),
        ]);
    }
}
