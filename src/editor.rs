mod command;
mod document;
mod edit;
mod jumps;
mod layout;
mod operate;
mod preview;
mod viewport;
mod windows;

pub use document::{Document, View};
pub use layout::{Area, Direction, Layout, WindowId};
pub use preview::{PageLink, Preview};
pub use viewport::Viewport;
pub use windows::WindowContent;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::{Duration, Instant};

use windows::{DocumentId, Tab, Window};

use crate::action::{Action, PreviewAction};
use crate::syntax::Syntax;
use crate::text::{Buffer, Cursor, Position};
use crate::vim::ex::{self, ExCommand};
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
    /// Whether the last search's matches are highlighted (until Esc or `:noh`).
    is_search_highlighted: bool,
    /// What is typed after `:` in Command mode.
    command_line: String,
    status: Option<String>,
    should_quit: bool,
    /// Ctrl+Z or `:suspend` asked to hand the terminal back to the shell.
    should_suspend: bool,
    /// What the last yank copied and when, lit up for a moment.
    flash: Option<(Flash, Instant)>,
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
            is_search_highlighted: false,
            command_line: String::new(),
            status,
            should_quit: false,
            should_suspend: false,
            flash: None,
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

    /// The Visual selection, while there is one.
    pub fn selection(&self) -> Option<Range> {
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

    /// The message from the last command, if any.
    pub fn status(&self) -> Option<&str> {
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
        let search = match Search::new(pattern, forward) {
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
        let line = pos.line.min(self.doc.buffer.line_count() - 1);
        self.place_cursor(Position::new(line, pos.col));
        self.view.center_cursor.set(true);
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
        let last = self.doc.buffer.line_count() - 1;
        let mut viewport = self.view.viewport.get();
        viewport.top = viewport.top.saturating_add_signed(lines).min(last);
        self.view.viewport.set(viewport);
        let bottom = (viewport.top + height.saturating_sub(1)).min(last);
        let line = self.view.cursor.pos.line.clamp(viewport.top, bottom);
        if line != self.view.cursor.pos.line {
            self.keep_column_on(line);
        }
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

    /// Carries out `action`. Edits made outside Insert mode close into one undo step at once;
    /// an Insert session becomes one step when it ends, as in vim, or sooner at a break point.
    pub fn apply(&mut self, action: &Action) {
        if !self.doc.buffer.has_uncommitted_edits() {
            self.view.change_start = self.view.cursor.pos;
        }
        self.carry_out(action);
        if self.mode != Mode::Insert || breaks_undo_in_insert(action) {
            self.doc.buffer.commit_change(self.view.change_start);
        }
        self.doc.sync_syntax();
    }

    fn carry_out(&mut self, action: &Action) {
        match action {
            // the page's own cursor moves while a Markdown tab shows its preview
            Action::Move { motion, count } if self.is_previewing() => {
                self.preview_motion(*motion, *count)
            }
            Action::Move { motion, count } => self.move_cursor(*motion, *count),
            Action::SetMode(mode) => self.set_mode(*mode),
            Action::InsertChar(c) if self.mode == Mode::Command => self.command_line.push(*c),
            Action::InsertChar(c) => self.insert(c.encode_utf8(&mut [0; 4])),
            Action::InsertNewline => self.insert_newline(),
            Action::InsertTab => self.insert(&indent::tab_spaces(self.view.cursor.pos.col)),
            Action::Paste(text) => self.paste(text),
            Action::DeleteBackward if self.mode == Mode::Command => self.command_line_backspace(),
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
            Action::JoinLines { count } => self.join_lines(*count),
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
            } => self.put(*before, *count, *register),
            Action::SwapSelectionEnds => self.swap_selection_ends(),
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
            Action::SetSearch { pattern, forward } => self.set_search(pattern, *forward),
            Action::SearchWordUnderCursor { forward } => self.search_word_under_cursor(*forward),
            Action::ClearSearchHighlight => self.is_search_highlighted = false,
            // the session owns the Project tool window and which side has focus
            Action::Project(_)
            | Action::ToggleProject
            | Action::FocusEditor
            | Action::NextHunk { .. }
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
            | Action::OpenSearch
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
                self.save();
            }
            Action::ExecuteCommandLine => self.execute_command_line(),
            Action::Notify(message) => self.status = Some(message.to_string()),
            Action::Scroll { scroll, count } => self.scroll(*scroll, *count),
            Action::JumpBack => self.jump_back(),
            Action::JumpForward => self.jump_forward(),
            Action::Suspend => self.should_suspend = true,
        }
    }

    /// Backspace on an empty command line leaves it, as in vim.
    fn command_line_backspace(&mut self) {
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
        match ex::parse(&input) {
            Ok(command) => self.run(command),
            Err(message) => self.status = Some(message),
        }
    }

    fn run(&mut self, command: ExCommand) {
        match command {
            ExCommand::Write => {
                self.save();
            }
            ExCommand::WriteAll => self.save_all(),
            ExCommand::Quit { force } => self.quit(force),
            ExCommand::QuitAll { force } => self.quit_all(force),
            ExCommand::WriteQuit => {
                if self.save() {
                    self.quit(false);
                }
            }
            ExCommand::Exit => {
                if !self.doc.buffer.is_dirty() || self.save() {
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
            ExCommand::Edit {
                path: Some(path), ..
            } => self.open_file(&path),
            ExCommand::Edit { path: None, force } => self.reload(force),
            ExCommand::CloseTab { force } => self.close_tab(force),
            ExCommand::NoHighlight => self.is_search_highlighted = false,
            // the session catches `:help` before it gets here, as it owns the popups
            ExCommand::Help => {}
            ExCommand::Suspend => self.should_suspend = true,
            ExCommand::NextTab => self.cycle_tab(true),
            ExCommand::PreviousTab => self.cycle_tab(false),
            ExCommand::GoToLine(address) => self.go_to_line(address),
            ExCommand::Substitute(substitute) => self.substitute(&substitute),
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
            Ok(buffer) => {
                let lines = lines_label(buffer.line_count());
                let (doc, error) = Document::new(buffer);
                self.doc = doc;
                self.mode = Mode::Normal;
                self.status = error.or(Some(format!("\"{}\" {lines}", path.display())));
            }
            Err(error) => self.status = Some(format!("\"{}\": {error}", path.display())),
        }
    }

    fn set_search(&mut self, pattern: &str, forward: bool) {
        let pattern = match (&self.search, pattern) {
            (Some(last), "") => last.pattern.clone(),
            _ => pattern.to_string(),
        };
        match Search::new(&pattern, forward) {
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

    fn search_word_under_cursor(&mut self, forward: bool) {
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
        self.search = Some(Search::for_word(&word, forward));
        self.is_search_highlighted = true;
        self.view.cursor = Cursor::at(Position::new(line, start));
        self.move_cursor(Motion::SearchNext { reversed: false }, None);
    }

    fn report_search_failure(&mut self) {
        self.status = Some(match &self.search {
            Some(search) => format!("E486: Pattern not found: {}", search.pattern),
            None => "E35: No previous regular expression".to_string(),
        });
    }

    /// "search hit BOTTOM, continuing at TOP" when `n` went around the end, as vim says.
    fn report_search_wrap(&mut self, before: Position, after: Position, reversed: bool) {
        let Some(search) = &self.search else {
            return;
        };
        let forward = search.forward != reversed;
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
        let context = MotionContext {
            buffer: &self.doc.buffer,
            mode: self.mode,
            operator_pending: false,
            count,
            last_find: self.last_find,
            search: self.search.as_ref(),
        };
        let before = self.view.cursor.pos;
        match motion.apply(self.view.cursor, &context) {
            Some(cursor) => {
                if motion.is_jump() && cursor.pos != before {
                    self.record_jump();
                }
                self.view.cursor = cursor;
            }
            None if matches!(motion, Motion::SearchNext { .. }) => self.report_search_failure(),
            None => {}
        }
        if let Motion::SearchNext { reversed } = motion {
            self.report_search_wrap(before, self.view.cursor.pos, reversed);
        }
        if let Motion::Find(find) = motion {
            self.last_find = Some(find);
        }
    }

    fn set_mode(&mut self, mode: Mode) {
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
        if self.mode == Mode::Insert && mode != Mode::Insert {
            self.drop_unused_auto_indent();
        }
        // leaving Insert steps back onto the last typed char, as vim does
        let col = if self.mode == Mode::Insert && mode == Mode::Normal {
            self.view.cursor.pos.col.saturating_sub(1)
        } else {
            self.view.cursor.pos.col
        };
        self.mode = mode;
        self.place_cursor(Position::new(self.view.cursor.pos.line, col));
    }

    fn insert(&mut self, text: &str) {
        let Position { line, col } = self.view.cursor.pos;
        self.doc.buffer.insert(self.view.cursor.pos, text);
        let end = match text.rsplit_once('\n') {
            Some((before, after)) => Position::new(
                line + before.matches('\n').count() + 1,
                after.chars().count(),
            ),
            None => Position::new(line, col + text.chars().count()),
        };
        self.place_cursor(end);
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
        } else if self.mode == Mode::Insert && !is_last_line {
            Position::new(line + 1, 0)
        } else {
            return;
        };
        self.doc.buffer.remove(self.view.cursor.pos, end);
        self.place_cursor(self.view.cursor.pos);
    }

    /// Reports the outcome in the status bar; returns whether the file was written.
    fn save(&mut self) -> bool {
        // text typed so far becomes its own undo step, so "modified" is right after the save
        self.doc.buffer.commit_change(self.view.change_start);
        let name = self
            .doc
            .buffer
            .path()
            .map_or_else(String::new, |path| path.display().to_string());
        let result = self.doc.buffer.save();
        self.status = Some(match &result {
            Ok(()) => format!(
                "\"{name}\" written, {}",
                lines_label(self.doc.buffer.line_count())
            ),
            Err(error) => format!("save failed: {error}"),
        });
        result.is_ok()
    }

    /// Moves the cursor to `pos`, kept within what the mode allows, and remembers its column.
    fn place_cursor(&mut self, pos: Position) {
        let col = pos.col.min(last_col(&self.doc.buffer, pos.line, self.mode));
        self.view.cursor = Cursor::at(Position::new(pos.line, col));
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

fn lines_label(count: usize) -> String {
    if count == 1 {
        "1 line".to_string()
    } else {
        format!("{count} lines")
    }
}

/// Where an Insert session's undo step ends early: after LazyVim's `,` `.` `;` break points,
/// and at an arrow key, which in vim starts a new insert.
fn breaks_undo_in_insert(action: &Action) -> bool {
    matches!(
        action,
        Action::InsertChar(',' | '.' | ';') | Action::Move { .. }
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
    use crate::testing::{assert_normal, editor_after, keys, marked, type_keys};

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
        let dir = std::env::temp_dir().join(format!("yked-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for command in ["wq", "x"] {
            let path = dir.join(command);
            std::fs::write(&path, "ab\n").unwrap();
            let editor = editor_after(Buffer::open(&path).unwrap(), &format!("x:{command}<CR>"));
            assert!(!editor.should_quit(), "{command}");
            assert_eq!(active_name(&editor), "[No Name]", "{command}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n", "{command}");
        }
        std::fs::remove_dir_all(dir).unwrap();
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
        let dir = std::env::temp_dir().join(format!("yked-undo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file");
        std::fs::write(&path, "ab\n").unwrap();

        let editor = editor_after(Buffer::open(&path).unwrap(), "x:w<CR>u");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n");
        assert!(editor.buffer().is_dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_mid_insert_keeps_modified_accurate() {
        let dir = std::env::temp_dir().join(format!("yked-insert-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file");
        std::fs::write(&path, "a\n").unwrap();

        let editor = editor_after(Buffer::open(&path).unwrap(), "ix<C-s>");
        assert!(!editor.buffer().is_dirty());
        let editor = editor_after(Buffer::open(&path).unwrap(), "ix<C-s>y<Esc>");
        assert!(editor.buffer().is_dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn edit_opens_files_in_tabs() {
        let dir = std::env::temp_dir().join(format!("yked-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An editor with files `a`, `b`, `c` open in tabs (each holding its own name), `a` active.
    fn three_tabs(dir_name: &str, keys: &str) -> (Editor, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("yked-{dir_name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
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
            let (editor, dir) = three_tabs("cycle", keys);
            assert_eq!(active_name(&editor), expected, "{keys:?}");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn each_tab_keeps_its_cursor_and_text() {
        let (editor, dir) = three_tabs("keep", "jxLLxH");
        assert_eq!(active_name(&editor), "b");
        let (tabs, _) = editor.tabs();
        let lines: Vec<String> = tabs
            .iter()
            .map(|doc| doc.buffer().line(0).to_string())
            .collect();
        assert_eq!(lines, ["", "b", ""]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn closing_a_tab_activates_its_neighbour() {
        let (editor, dir) = three_tabs("close", "L:bd<CR>");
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
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quitting_checks_every_tab() {
        let (editor, dir) = three_tabs("quit", "LxH:qa<CR>");
        assert!(!editor.should_quit());
        assert_eq!(
            editor.status(),
            Some("E162: No write since last change for buffer \"b\"")
        );

        let (editor, _) = three_tabs("quit", "xLx:wqa<CR>");
        assert!(editor.should_quit());
        assert_eq!(std::fs::read_to_string(dir.join("a")).unwrap(), "\n");
        assert_eq!(std::fs::read_to_string(dir.join("b")).unwrap(), "\n");
        assert_eq!(std::fs::read_to_string(dir.join("c")).unwrap(), "c\n");
        std::fs::remove_dir_all(dir).unwrap();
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
}
