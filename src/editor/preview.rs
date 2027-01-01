//! The Markdown preview a tab switches to with `<Tab>`: the rendered page, read-only, with a
//! cursor that `hjkl` and the mouse move and a selection that `y` copies.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use super::viewport::{SCROLL_OFF, margin};
use super::{Editor, Flash};
use crate::action::Scroll;
use crate::editor::Direction;
use crate::graphics::{Picture, Placement};
use crate::text::counted;
use crate::text::{Buffer, Cursor, Position};
use crate::vim::register::Register;
use crate::vim::{self, Mode, Motion, MotionContext, TextObject, WordKind};

/// The extensions that have a preview.
const MARKDOWN_EXTENSIONS: [&str; 2] = ["md", "markdown"];

/// Whether `<Tab>` can show this file as a picture: an SVG whose markup the terminal can
/// draw. Its text stays editable either way.
fn shows_a_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "svg")
        && crate::graphics::payload::info(path).is_some()
}

/// A link on the page: where it was drawn (line, and chars of it) and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLink {
    pub line: usize,
    pub cols: Range<usize>,
    pub target: Rc<str>,
}

/// An image the terminal shows: its file, the page line and column it starts on, and its
/// cells.
#[derive(Clone, Debug)]
pub struct PageImage {
    pub picture: Picture,
    pub line: usize,
    pub col: usize,
    pub width: usize,
    pub height: usize,
    /// The page lines a cursor move passes over: the rows of its line with no text.
    pub skip: Range<usize>,
    /// Shown at its own size in pixels rather than stretched over its cells.
    pub natural: bool,
}

/// A code block on the page: its code as the file has it, and where each part was drawn.
#[derive(Debug, Clone)]
pub struct CodeBlock {
    /// The page line it starts on.
    pub first: usize,
    /// For each of its page lines, the line of `code` it shows (a long one takes several) and
    /// the chars of the page line that are code, not margin, padding or the language's name.
    pub rows: Vec<(usize, Range<usize>)>,
    pub code: String,
}

impl CodeBlock {
    /// The row of the block that page line `line` is.
    fn row(&self, line: usize) -> Option<&(usize, Range<usize>)> {
        self.rows.get(line.checked_sub(self.first)?)
    }

    /// The code between two page positions (both included), if both are in the block.
    /// `page` is the page's lines.
    fn selected(
        &self,
        page: &[String],
        (start, end): (Position, Position),
        linewise: bool,
    ) -> Option<String> {
        let ((first, _), (last, _)) = (self.row(start.line)?, self.row(end.line)?);
        if linewise {
            let lines = self.code.lines().skip(*first).take(last - first + 1);
            return Some(lines.map(|line| format!("{line}\n")).collect());
        }
        let mut text = String::new();
        let mut shown = *first;
        for line in start.line..=end.line {
            let (index, code) = self.row(line)?;
            // the parts of a wrapped line join up again
            if *index != shown {
                text.push('\n');
                shown = *index;
            }
            let from = if line == start.line { start.col } else { 0 };
            let to = if line == end.line {
                end.col + 1
            } else {
                code.end
            };
            let (from, to) = (from.max(code.start), to.min(code.end));
            text.extend(page.get(line)?.chars().take(to).skip(from));
        }
        Some(text)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Preview {
    /// The page's lines as last drawn: drawing renders them to the window's width.
    pub lines: RefCell<Vec<String>>,
    /// For each line of the page, the line of the text it comes from, as last drawn.
    pub sources: RefCell<Vec<usize>>,
    /// The page's links, as last drawn.
    pub links: RefCell<Vec<PageLink>>,
    /// The page's code blocks, as last drawn.
    pub code_blocks: RefCell<Vec<CodeBlock>>,
    /// The page's headings as links name them (`getting-started`), with their lines.
    pub anchors: RefCell<Vec<(String, usize)>>,
    /// The line of the text the page opens at: drawing puts the cursor on the page's line
    /// for it, once it knows where each came from.
    pub opening_at: Cell<Option<usize>>,
    /// A heading the page opens at instead (`other.md#usage`), once drawn.
    pub going_to: RefCell<Option<String>>,
    /// Where drawing first put the cursor: if it moved from there, going back to the text
    /// takes the text's cursor along.
    pub opened: Cell<Option<Position>>,
    /// Line and char in `lines`; drawing moves it to where the text was, when the page opens.
    pub cursor: Cell<Position>,
    /// Where a selection began, and whether it takes whole lines (`V`), while there is one.
    pub selection: Option<(Position, bool)>,
    /// The images drawing last put on screen, in cells, for the terminal to show.
    pub images: RefCell<Vec<Placement>>,
    /// The page's images as last drawn: their lines and heights, for moving over them.
    pub page_images: RefCell<Vec<PageImage>>,
    /// The first line shown; drawing keeps the cursor in view.
    pub top: Cell<usize>,
    /// Which page `lines` are of.
    pub drawn: Cell<Option<u64>>,
}

impl Preview {
    /// The selection's first and last positions (both included), and whether it is linewise.
    pub fn selected(&self) -> Option<(Position, Position, bool)> {
        let (anchor, linewise) = self.selection?;
        let anchor = self.clamped(anchor);
        let cursor = self.cursor.get();
        let (start, end) = if anchor <= cursor {
            (anchor, cursor)
        } else {
            (cursor, anchor)
        };
        Some((start, end, linewise))
    }

    /// The line of the text the cursor's line comes from, once it moved from where it opened.
    fn moved_to(&self) -> Option<usize> {
        let cursor = self.cursor.get();
        let source = self.sources.borrow().get(cursor.line).copied();
        source.filter(|_| self.opened.get() != Some(cursor))
    }

    /// `pos` moved onto the page: onto a line that exists, and onto a char of it.
    pub fn clamped(&self, pos: Position) -> Position {
        let lines = self.lines.borrow();
        let line = pos.line.min(lines.len().saturating_sub(1));
        let length = lines.get(line).map_or(0, |text| text.chars().count());
        Position::new(line, pos.col.min(length.saturating_sub(1)))
    }

    /// The selected text, as shown; inside a code block, only its code.
    fn selected_text(&self) -> Option<Register> {
        let (start, end, linewise) = self.selected()?;
        let lines = self.lines.borrow();
        let blocks = self.code_blocks.borrow();
        let code = blocks
            .iter()
            .find_map(|block| block.selected(&lines, (start, end), linewise));
        if let Some(text) = code {
            return (!text.is_empty()).then_some(Register {
                text,
                linewise,
                block: false,
            });
        }
        if lines.is_empty() {
            return None;
        }
        let mut text = String::new();
        for line in start.line..=end.line.min(lines.len() - 1) {
            let chars: Vec<char> = lines[line].chars().collect();
            let from = if linewise || line > start.line {
                0
            } else {
                start.col
            };
            let to = if linewise || line < end.line {
                chars.len()
            } else {
                (end.col + 1).min(chars.len())
            };
            text.extend(&chars[from.min(to)..to]);
            if linewise || line < end.line {
                text.push('\n');
            }
        }
        Some(Register {
            text,
            linewise,
            block: false,
        })
    }
}

fn is_markdown(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| MARKDOWN_EXTENSIONS.contains(&extension))
}

impl Editor {
    /// Whether the tab shows its Markdown preview.
    pub fn is_previewing(&self) -> bool {
        self.view.preview.is_some()
    }

    /// Whether the tab shows its page or picture; none when its file has neither.
    pub fn preview_state(&self) -> Option<bool> {
        let path = self.doc.buffer.path()?;
        (is_markdown(path) || shows_a_picture(path))
            .then(|| self.is_previewing() || self.view.picture.get())
    }

    /// The images the terminal should show: every window's preview images, or an image
    /// file tab's own.
    pub fn image_placements(&self) -> Vec<Placement> {
        let mut placements = Vec::new();
        for id in self.layout().windows() {
            let content = self.window(id);
            if let Some(preview) = &content.view.preview {
                placements.extend(preview.images.borrow().clone());
            } else if let Some(placement) = content.view.image.borrow().as_ref() {
                placements.push(placement.clone());
            }
        }
        placements
    }

    /// `<Tab>`: a Markdown file's tab shows its rendered page, an SVG's its picture, and
    /// either shows its text again.
    pub(super) fn toggle_preview(&mut self) {
        if let Some(preview) = self.view.preview.take() {
            // moved on the page: the text opens at the line that part of the page came from
            if let Some(line) = preview.moved_to() {
                self.place_cursor(Position::new(line, 0));
                self.view.center_cursor.set(true);
            }
            return;
        }
        if self.view.picture.get() {
            self.view.picture.set(false);
            return;
        }
        let Some(path) = self.doc.buffer.path() else {
            self.jump_forward();
            return;
        };
        if is_markdown(path) {
            let preview = Preview::default();
            preview.opening_at.set(Some(self.view.cursor.pos.line));
            self.view.preview = Some(preview);
            self.show_message(
                "Page: / search   gx follow a link   v y copy   y copy a code block   <Tab> back"
                    .to_string(),
            );
        } else if shows_a_picture(path) {
            self.view.picture.set(true);
        } else {
            self.jump_forward();
        }
    }

    /// Puts the text's cursor on the line the page's cursor shows, for the commands that act
    /// on a line of the file.
    pub fn follow_page(&mut self) {
        let line = self.view.preview.as_ref().and_then(Preview::moved_to);
        if let Some(line) = line {
            self.place_cursor(Position::new(line, 0));
        }
    }

    /// The first line of what is selected on the page.
    pub fn page_selection(&self) -> Option<String> {
        let selected = self.view.preview.as_ref()?.selected_text()?;
        selected.text.lines().next().map(str::to_string)
    }

    /// `hjkl` in the preview; a count repeats it.
    pub(super) fn preview_move(&mut self, direction: Direction) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        let Position { line, col } = preview.cursor.get();
        let moved = match direction {
            Direction::Left => Position::new(line, col.saturating_sub(1)),
            Direction::Right => Position::new(line, col + 1),
            Direction::Up => Position::new(line.saturating_sub(1), col),
            Direction::Down => Position::new(line + 1, col),
        };
        let line = match direction {
            Direction::Up => skip_over_images(&preview.page_images.borrow(), moved.line, -1),
            Direction::Down => skip_over_images(&preview.page_images.borrow(), moved.line, 1),
            _ => moved.line,
        };
        preview
            .cursor
            .set(preview.clamped(Position::new(line, moved.col)));
    }

    /// The target of the link at the page's cursor (`gx`, or a click on it).
    pub fn preview_link(&self) -> Option<String> {
        let preview = self.view.preview.as_ref()?;
        let cursor = preview.cursor.get();
        let links = preview.links.borrow();
        let link = links
            .iter()
            .find(|link| link.line == cursor.line && link.cols.contains(&cursor.col))?;
        Some(link.target.to_string())
    }

    /// A link to `file.md#anchor` just opened the file: its page shows, at that heading once
    /// it is drawn (or at the top, if there is none).
    pub fn preview_at_anchor(&mut self, anchor: &str) {
        if !self.is_previewing() {
            self.toggle_preview();
        }
        if let Some(preview) = &self.view.preview {
            preview.opening_at.set(None);
            *preview.going_to.borrow_mut() = Some(anchor.to_lowercase());
        }
    }

    /// A link to `#anchor`: the cursor goes to that heading; false when the page has none.
    pub fn preview_go_to_anchor(&mut self, anchor: &str) -> bool {
        let Some(preview) = &mut self.view.preview else {
            return false;
        };
        let anchor = anchor.to_lowercase();
        let line = preview
            .anchors
            .borrow()
            .iter()
            .find(|(name, _)| *name == anchor)
            .map(|(_, line)| *line);
        match line {
            Some(line) => {
                preview.cursor.set(Position::new(line, 0));
                preview.top.set(line);
                true
            }
            None => false,
        }
    }

    /// A vim motion on the page (`w b e gg G { } 0 $ f t n N` ...), counts included: it moves
    /// over the page's text as shown, as it would over a file's.
    pub(super) fn preview_motion(&mut self, motion: Motion, count: Option<usize>) {
        let Some(preview) = &self.view.preview else {
            return;
        };
        let page = Buffer::from_text(&preview.lines.borrow().join("\n"));
        let context = MotionContext {
            buffer: &page,
            mode: Mode::Normal,
            operator_pending: false,
            count,
            last_find: self.last_find,
            search: self.search.as_ref(),
            window: None,
            mark: None,
        };
        let before = preview.cursor.get();
        let moved = motion.apply(Cursor::at(before), &context);
        if let Some(preview) = &mut self.view.preview
            && let Some(cursor) = moved
        {
            preview.cursor.set(preview.clamped(cursor.pos));
        }
        match motion {
            Motion::SearchNext { .. } if moved.is_none() => self.report_search_failure(),
            Motion::SearchNext { reversed } => {
                let after = moved.map_or(before, |cursor| cursor.pos);
                self.report_search_wrap(before, after, reversed);
            }
            Motion::Find(find) => self.last_find = Some(find),
            _ => {}
        }
    }

    /// A double click on the page: the word at the cursor is selected, as `viw` would.
    pub(super) fn preview_select_word(&mut self) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        let line = preview.cursor.get().line;
        let text = preview
            .lines
            .borrow()
            .get(line)
            .cloned()
            .unwrap_or_default();
        if text.is_empty() {
            return;
        }
        let page = Buffer::from_text(&text);
        let at = Position::new(0, preview.cursor.get().col);
        let word = TextObject::Word(WordKind::Word).range(&page, at, false, 1);
        if let Some(vim::Range::Chars { start, end }) = word {
            preview.selection = Some((Position::new(line, start.col), false));
            preview.cursor.set(Position::new(
                line,
                end.col.saturating_sub(1).max(start.col),
            ));
        }
    }

    /// `v` / `V` in the preview: start selecting, switch kind, or stop.
    pub(super) fn preview_select(&mut self, linewise: bool) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        preview.selection = match preview.selection {
            Some((_, was_linewise)) if was_linewise == linewise => None,
            Some((anchor, _)) => Some((anchor, linewise)),
            None => Some((preview.cursor.get(), linewise)),
        };
    }

    /// `y` in the preview: the selected text, as shown, to the clipboard; as in vim, the
    /// cursor goes to the selection's start. With nothing selected, the code block's code.
    pub(super) fn preview_yank(&mut self) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        if preview.selection.is_none() {
            self.preview_yank_code();
            return;
        }
        let (Some(content), Some((start, end, linewise))) =
            (preview.selected_text(), preview.selected())
        else {
            return;
        };
        preview.selection = None;
        preview.cursor.set(start);
        self.start_flash(Flash::Page(start, end, linewise));
        if let Err(message) = self.registers.store(None, content, true) {
            self.status = Some(message);
            return;
        }
        self.status = self.registers.take_warning();
    }

    /// The whole code block at the page's cursor to the clipboard, as the file has it.
    fn preview_yank_code(&mut self) {
        let Some(preview) = &self.view.preview else {
            return;
        };
        let line = preview.cursor.get().line;
        let block = {
            let blocks = preview.code_blocks.borrow();
            blocks
                .iter()
                .find(|block| block.row(line).is_some())
                .cloned()
        };
        let Some(block) = block else {
            self.show_message("Nothing to copy: select with v, or go to a code block".to_string());
            return;
        };
        let last = block.first + block.rows.len() - 1;
        let (start, end) = (Position::new(block.first, 0), Position::new(last, 0));
        let copied = counted(block.code.lines().count(), "line");
        let content = Register {
            text: block.code,
            linewise: true,
            block: false,
        };
        self.start_flash(Flash::Page(start, end, true));
        self.status = match self.registers.store(None, content, true) {
            Err(message) => Some(message),
            Ok(()) => self
                .registers
                .take_warning()
                .or(Some(format!("Copied the code block ({copied})"))),
        };
    }

    /// `text`, called `what`, to the clipboard.
    pub fn copy(&mut self, text: String, what: &str) {
        let content = Register {
            text,
            linewise: false,
            block: false,
        };
        self.status = match self.registers.store(None, content, true) {
            Err(message) => Some(message),
            Ok(()) => self
                .registers
                .take_warning()
                .or(Some(format!("Copied {what}"))),
        };
    }

    /// `<Esc>` in the preview: no selection.
    pub(super) fn preview_cancel(&mut self) {
        if let Some(preview) = &mut self.view.preview {
            preview.selection = None;
        }
    }

    /// A click (`anchor` None) or a drag from `anchor` in the preview.
    pub(super) fn preview_point(&mut self, anchor: Option<Position>, pos: Position) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        preview.cursor.set(preview.clamped(pos));
        preview.selection = anchor.map(|anchor| (preview.clamped(anchor), false));
    }

    /// The scroll keys on the page: `Ctrl+D` / `Ctrl+U` move the page and the cursor half a
    /// window, `Ctrl+F` / `Ctrl+B` a window less two lines and `Ctrl+E` / `Ctrl+Y` a line;
    /// `zt` / `zz` / `zb` put the cursor's line at the top, middle or bottom.
    pub(super) fn preview_scroll_by_keys(
        &mut self,
        scroll: Scroll,
        count: Option<usize>,
        height: usize,
    ) {
        let Some(preview) = &self.view.preview else {
            return;
        };
        let signed = |lines: usize, down: bool| {
            let lines = lines as isize;
            if down { lines } else { -lines }
        };
        let cursor = preview.cursor.get();
        match scroll {
            Scroll::HalfPage { down } => {
                let lines = signed(count.unwrap_or(height / 2).max(1), down);
                self.preview_cursor_to(cursor.line, lines, cursor.col);
                self.preview_scroll(lines, height);
            }
            Scroll::Page { down } => {
                let page = height.saturating_sub(2).max(1) * count.unwrap_or(1);
                self.preview_cursor_to(cursor.line, signed(page, down), cursor.col);
                self.preview_scroll(signed(page, down), height);
            }
            Scroll::Line { down } => {
                let lines = signed(count.unwrap_or(1), down);
                self.preview_cursor_to(cursor.line, lines, cursor.col);
                self.preview_scroll(lines, height);
            }
            Scroll::CursorToTop | Scroll::CursorToMiddle | Scroll::CursorToBottom => {
                let above = match scroll {
                    Scroll::CursorToTop => margin(SCROLL_OFF, height),
                    Scroll::CursorToMiddle => height / 2,
                    _ => height.saturating_sub(1 + margin(SCROLL_OFF, height)),
                };
                preview.top.set(cursor.line.saturating_sub(above));
            }
        }
    }

    /// Moves the preview cursor by `lines`, keeping its column; drawing keeps the view on it.
    fn preview_cursor_to(&mut self, line: usize, lines: isize, col: usize) {
        let Some(preview) = &self.view.preview else {
            return;
        };
        let last = preview.lines.borrow().len().saturating_sub(1);
        let line = line.saturating_add_signed(lines).min(last);
        let line = skip_over_images(&preview.page_images.borrow(), line, lines.signum());
        preview
            .cursor
            .set(preview.clamped(Position::new(line, col)));
    }

    /// The mouse wheel in the preview: the page moves and the cursor stays on screen.
    pub(super) fn preview_scroll(&mut self, lines: isize, height: usize) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        let last = preview.lines.borrow().len().saturating_sub(1);
        let top = preview.top.get().saturating_add_signed(lines).min(last);
        preview.top.set(top);
        let bottom = (top + height.saturating_sub(1)).min(last);
        let line = preview.cursor.get().line.clamp(top, bottom.max(top));
        preview
            .cursor
            .set(preview.clamped(Position::new(line, preview.cursor.get().col)));
    }
}

/// The line a move lands on: the rows of an image's line above its text are not text, so a
/// move into them passes over them — to the line after going down, to the line before going
/// up. The text beside an image is a line like any other.
fn skip_over_images(images: &[PageImage], line: usize, direction: isize) -> usize {
    let mut line = line;
    // images of different heights side by side: past all of them
    while let Some(image) = images.iter().find(|image| image.skip.contains(&line)) {
        let next = if direction > 0 {
            image.skip.end
        } else {
            image.skip.start.wrapping_sub(1)
        };
        if next == usize::MAX {
            // nothing above the first image's rows: stay on its line's text
            return image.skip.end;
        }
        line = next;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::PageImage;
    use crate::editor::Editor;
    use crate::testing::keys;
    use crate::text::{Buffer, Position};

    /// A Markdown tab switched to its preview, the page drawn as `lines`.
    fn previewing(lines: &[&str]) -> Editor {
        let buffer = Buffer::open(std::path::Path::new("/nowhere/notes.md")).unwrap();
        let mut editor = Editor::for_test(buffer);
        type_keys(&mut editor, "<Tab>");
        let preview = editor.view.preview.as_ref().expect("previewing");
        *preview.lines.borrow_mut() = lines.iter().map(|line| line.to_string()).collect();
        editor
    }

    fn type_keys(editor: &mut Editor, notation: &str) {
        let mut dispatcher = crate::input::Dispatcher::new(crate::vim::default_keymap());
        for key in keys(notation) {
            let mode = if editor.is_previewing() && editor.mode() == crate::vim::Mode::Normal {
                crate::vim::Mode::MarkdownPreview
            } else {
                editor.mode()
            };
            for action in dispatcher.feed(mode, key) {
                editor.apply(&action);
            }
        }
    }

    fn cursor(editor: &Editor) -> Position {
        editor.view.preview.as_ref().unwrap().cursor.get()
    }

    #[test]
    fn tab_switches_a_markdown_file_to_its_preview_and_back() {
        let mut editor = previewing(&["Title"]);
        type_keys(&mut editor, "<Tab>");
        assert!(!editor.is_previewing());
        // on other files it is Ctrl+I, the key terminals send for it: forward in the jumps
        let mut text = Editor::for_test(Buffer::from_text("a\nb"));
        type_keys(&mut text, "G<C-o><Tab>");
        assert!(!text.is_previewing());
        assert_eq!(text.cursor().pos, Position::new(1, 0));
    }

    #[cfg(feature = "svg")]
    #[test]
    fn tab_switches_an_svg_to_its_picture_and_back() {
        let dir = crate::testing::TempDir::new("svg-picture");
        let path = dir.join("a.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>"##,
        )
        .unwrap();
        let mut editor = Editor::for_test(Buffer::open(&path).unwrap());
        assert!(!editor.view.picture.get(), "the markup is what it shows");
        type_keys(&mut editor, "<Tab>");
        assert!(editor.view.picture.get());
        type_keys(&mut editor, "<Tab>");
        assert!(!editor.view.picture.get());
    }

    /// What `keys` copy from the page of `text`, drawn 30 columns wide; None if nothing.
    fn copied(text: &str, keys: &str) -> Option<String> {
        // tests run side by side: each call has a folder of its own
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = crate::testing::TempDir::new(&format!("copy-code-{call}"));
        let path = dir.join("a.md");
        std::fs::write(&path, text).unwrap();
        let mut editor = Editor::for_test(Buffer::open(&path).unwrap());
        type_keys(&mut editor, "<Tab>");
        let backend = ratatui::backend::TestBackend::new(30, 20);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                crate::ui::render(frame, &crate::ui::Screen::of(&editor));
            })
            .unwrap();
        type_keys(&mut editor, keys);
        let text = editor.registers.get(None).unwrap().text;
        (!text.is_empty()).then_some(text)
    }

    #[test]
    fn y_on_a_code_block_copies_its_code_as_written() {
        let page = "Run:\n\n```sh\nmake build\n\n\tcd bin\n```\n\nthen stop\n";
        let code = Some("make build\n\n\tcd bin\n".to_string());
        // from any of its lines
        for keys in ["/make<CR>y", "/make<CR>jy", "/cd<CR>y"] {
            assert_eq!(copied(page, keys), code, "{keys}");
        }
        assert_eq!(copied(page, "y"), None, "no block at the cursor");
        assert_eq!(copied(page, "/then<CR>y"), None);

        // a line wrapped on the page is one line; a block in a list loses the list's indent
        let long = "echo one two three four five six seven eight";
        let wrapped = format!("```\n{long}\nls\n```\n");
        assert_eq!(
            copied(&wrapped, "/eight<CR>y"),
            Some(format!("{long}\nls\n"))
        );
        let listed = "- first\n\n  ```\n  if x:\n    y\n  ```\n";
        let code = Some("if x:\n  y\n".to_string());
        assert_eq!(copied(listed, "/if<CR>y"), code);
    }

    #[test]
    fn a_selection_in_a_code_block_leaves_out_what_is_drawn_around_the_code() {
        let page = "Run:\n\n```sh\nmake build\n\tcd bin\nls\n```\n";
        // whole lines, without the block's margin, padding and language
        let lines = Some("make build\n\tcd bin\n".to_string());
        assert_eq!(copied(page, "/make<CR>Vjy"), lines);
        assert_eq!(copied(page, "/build<CR>vey"), Some("build".to_string()));
        assert_eq!(copied(page, "/build<CR>v$y"), Some("build".to_string()));
        let over_lines = Some("build\n  cd".to_string());
        assert_eq!(copied(page, "/build<CR>v/cd<CR>ey"), over_lines);
        // spaces the file has at a line's end are code
        let spaced = "```\nls  \npwd\n```\n";
        assert_eq!(copied(spaced, "/ls<CR>v$y"), Some("ls  ".to_string()));
        // a wrapped line's parts are joined
        let long = "echo one two three four five six seven eight";
        let wrapped = format!("```\n{long}\n```\n");
        assert_eq!(
            copied(&wrapped, "/echo<CR>v/eight<CR>ey"),
            Some(long.to_string())
        );
        assert_eq!(copied(&wrapped, "/echo<CR>Vy"), Some(format!("{long}\n")));
        // a selection that leaves the block is copied as it is shown
        let shown = copied(page, "Vjjy").unwrap();
        assert!(shown.starts_with("Run:\n\n make build"), "{shown}");
    }

    #[test]
    fn scroll_keys_move_the_page() {
        let page: Vec<String> = (0..100).map(|n| format!("line {n}")).collect();
        let page: Vec<&str> = page.iter().map(String::as_str).collect();
        let top = |editor: &Editor| editor.view.preview.as_ref().unwrap().top.get();
        let mut editor = previewing(&page);
        type_keys(&mut editor, "<C-d>");
        assert_eq!((cursor(&editor).line, top(&editor)), (10, 10));
        type_keys(&mut editor, "<C-u>");
        assert_eq!((cursor(&editor).line, top(&editor)), (0, 0));
        type_keys(&mut editor, "3<C-d>");
        assert_eq!((cursor(&editor).line, top(&editor)), (3, 3));
        type_keys(&mut editor, "<C-f>");
        // a window less two lines: the test's windows show 21
        assert_eq!((cursor(&editor).line, top(&editor)), (22, 22));
        type_keys(&mut editor, "<C-y>");
        assert_eq!(top(&editor), 21);
        type_keys(&mut editor, "zz");
        assert_eq!(top(&editor), 11);
        // the text's own view stays where it was
        assert_eq!(editor.view().viewport.get().top, 0);
    }

    #[test]
    fn hjkl_move_on_the_page_and_stay_on_it() {
        let mut editor = previewing(&["Title", "", "• a longer item"]);
        type_keys(&mut editor, "jjllll");
        assert_eq!(cursor(&editor), Position::new(2, 4));
        type_keys(&mut editor, "k");
        assert_eq!(cursor(&editor), Position::new(1, 0), "an empty line");
        type_keys(&mut editor, "9j20l9h");
        assert_eq!(
            cursor(&editor),
            Position::new(2, 5),
            "counts, kept on the page"
        );
    }

    #[test]
    fn vim_motions_and_searches_move_over_the_page() {
        let mut editor = previewing(&["Title", "", "• one two-three", "last line"]);
        type_keys(&mut editor, "G");
        assert_eq!(cursor(&editor), Position::new(3, 0));
        type_keys(&mut editor, "gg");
        assert_eq!(cursor(&editor), Position::new(0, 0));
        // w stops at the empty line, as in vim; counts repeat
        type_keys(&mut editor, "w");
        assert_eq!(cursor(&editor), Position::new(1, 0));
        type_keys(&mut editor, "3w");
        assert_eq!(cursor(&editor), Position::new(2, 6), "on 'two'");
        type_keys(&mut editor, "b");
        assert_eq!(cursor(&editor), Position::new(2, 2));
        type_keys(&mut editor, "$");
        assert_eq!(cursor(&editor), Position::new(2, 14));
        // / searches the page as shown; n goes on and wraps around
        type_keys(&mut editor, "/line<CR>");
        assert_eq!(cursor(&editor), Position::new(3, 5));
        type_keys(&mut editor, "/three<CR>");
        assert_eq!(cursor(&editor), Position::new(2, 10));
        type_keys(&mut editor, "/t<CR>");
        assert_eq!(
            cursor(&editor),
            Position::new(3, 3),
            "the next t: in 'last'"
        );
        type_keys(&mut editor, "n");
        assert_eq!(
            cursor(&editor),
            Position::new(0, 0),
            "Title, after wrapping"
        );
        assert_eq!(
            editor.status(),
            Some("search hit BOTTOM, continuing at TOP")
        );
        type_keys(&mut editor, "/nowhere<CR>");
        assert_eq!(editor.status(), Some("E486: Pattern not found: nowhere"));
        assert_eq!(
            editor.view.cursor.pos,
            Position::new(0, 0),
            "the text's cursor stays"
        );
    }

    #[test]
    fn going_back_to_the_text_follows_the_page_when_it_moved() {
        let buffer = Buffer::open(std::path::Path::new("/nowhere/notes.md")).unwrap();
        let mut editor = Editor::for_test(buffer);
        type_keys(&mut editor, "ione<CR><CR>two<CR><CR>three<Esc>gg<Tab>");
        // as drawn: each page line, the text line it came from, opened at the top
        let set_page = |editor: &Editor| {
            let preview = editor.view.preview.as_ref().unwrap();
            *preview.lines.borrow_mut() =
                ["one", "", "two", "", "three"].map(String::from).to_vec();
            *preview.sources.borrow_mut() = vec![0, 0, 2, 2, 4];
            preview.opened.set(Some(Position::new(0, 0)));
        };
        set_page(&editor);
        type_keys(&mut editor, "G<Tab>");
        assert_eq!(editor.view.cursor.pos, Position::new(4, 0), "on 'three'");

        // not moved on the page: the text's cursor stays where it was
        type_keys(&mut editor, "k<Tab>");
        set_page(&editor);
        editor.view.preview.as_ref().unwrap().opened.set(None);
        let preview = editor.view.preview.as_ref().unwrap();
        preview.opened.set(Some(preview.cursor.get()));
        type_keys(&mut editor, "<Tab>");
        assert_eq!(editor.view.cursor.pos.line, 3);
    }

    #[test]
    fn a_double_click_selects_a_word_on_the_page() {
        let mut editor = previewing(&["Title", "• one two-three"]);
        editor.select_word_at(Position::new(1, 7));
        let preview = editor.view.preview.as_ref().unwrap();
        assert_eq!(
            preview.selected(),
            Some((Position::new(1, 6), Position::new(1, 8), false))
        );
        type_keys(&mut editor, "y");
        assert_eq!(editor.registers.get(None).unwrap().text, "two");
    }

    #[test]
    fn a_selection_is_copied_as_shown() {
        let mut editor = previewing(&["Title", "• one", "• two"]);
        type_keys(&mut editor, "jlvjly");
        let register = editor.registers.get(None).unwrap();
        assert_eq!(register.text, " one\n• t");
        assert_eq!(cursor(&editor), Position::new(1, 1), "back to the start");
        assert_eq!(
            editor.flash(),
            Some(crate::editor::Flash::Page(
                Position::new(1, 1),
                Position::new(2, 2),
                false
            )),
            "what was copied lights up"
        );
        type_keys(&mut editor, "Vjy");
        assert_eq!(editor.registers.get(None).unwrap().text, "• one\n• two\n");
        type_keys(&mut editor, "v<Esc>");
        assert!(editor.view.preview.as_ref().unwrap().selection.is_none());
    }

    #[test]
    fn moving_over_an_image_skips_its_rows() {
        let mut editor = previewing(&["Title", "a", "b", "c", "d", "e"]);
        editor
            .view
            .preview
            .as_mut()
            .unwrap()
            .page_images
            .borrow_mut()
            .push(PageImage {
                picture: std::path::PathBuf::from("a.png").into(),
                line: 1,
                col: 0,
                width: 9,
                height: 3,
                skip: 1..4,
                natural: false,
            });
        // down from line 0 lands on the image's first row: the move skips to after it
        type_keys(&mut editor, "j");
        assert_eq!(cursor(&editor).line, 4);
        // up from line 4 lands on the image's last row: the move skips to before it
        type_keys(&mut editor, "k");
        assert_eq!(cursor(&editor).line, 0);
        // a one-line scroll that lands inside one skips the same way
        editor
            .view
            .preview
            .as_ref()
            .unwrap()
            .cursor
            .set(Position::new(0, 0));
        type_keys(&mut editor, "<C-e>");
        assert_eq!(cursor(&editor).line, 4, "scrolled over the image");
    }

    #[test]
    fn the_text_beside_an_image_is_a_line_the_cursor_stops_on() {
        let mut editor = previewing(&["Title", "", "", "beside", "after"]);
        let image = |path: &str, line, height| PageImage {
            picture: std::path::PathBuf::from(path).into(),
            line,
            col: 0,
            width: 9,
            height,
            skip: 1..3,
            natural: false,
        };
        // a tall and a short image side by side, standing on line 3 with text beside them
        let images = &editor.view.preview.as_ref().unwrap().page_images;
        images
            .borrow_mut()
            .extend([image("a.png", 2, 2), image("b.png", 1, 3)]);
        type_keys(&mut editor, "j");
        assert_eq!(
            cursor(&editor).line,
            3,
            "past the rows above the text, onto it"
        );
        type_keys(&mut editor, "j");
        assert_eq!(cursor(&editor).line, 4);
        type_keys(&mut editor, "kk");
        assert_eq!(cursor(&editor).line, 0, "past both images' rows");
    }

    #[test]
    fn j_in_the_preview_moves_the_cursor() {
        let mut editor = previewing(&["Title", "• one", "• two"]);
        type_keys(&mut editor, "j");
        assert_eq!(cursor(&editor), Position::new(1, 0));
        type_keys(&mut editor, "5j");
        assert_eq!(cursor(&editor).line, 2, "kept on the last line");
    }

    #[test]
    fn the_mouse_places_drags_and_scrolls() {
        let lines: Vec<String> = (0..30).map(|n| format!("line {n}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let mut editor = previewing(&lines);
        editor.click(Position::new(3, 2));
        editor.select_to(Position::new(3, 2), Position::new(4, 0));
        let preview = editor.view.preview.as_ref().unwrap();
        assert_eq!(preview.selected().unwrap().1, Position::new(4, 0));
        editor.scroll_by(10, 5);
        let preview = editor.view.preview.as_ref().unwrap();
        assert_eq!(preview.top.get(), 10);
        assert_eq!(preview.cursor.get().line, 10, "pulled onto the screen");
    }
}
