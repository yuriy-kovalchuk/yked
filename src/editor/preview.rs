//! The Markdown preview a tab switches to with `<Tab>`: the rendered page, read-only, with a
//! cursor that `hjkl` and the mouse move and a selection that `y` copies.

use std::cell::{Cell, RefCell};

use super::{Editor, Flash};
use crate::editor::Direction;
use crate::text::Position;
use crate::vim::register::Register;

/// The extensions that have a preview.
const MARKDOWN_EXTENSIONS: [&str; 2] = ["md", "markdown"];

#[derive(Debug, Clone, Default)]
pub struct Preview {
    /// The page's lines as last drawn: drawing renders them to the window's width.
    pub lines: RefCell<Vec<String>>,
    /// Line and char in `lines`.
    pub cursor: Position,
    /// Where a selection began, and whether it takes whole lines (`V`), while there is one.
    pub selection: Option<(Position, bool)>,
    /// The first line shown; drawing keeps the cursor in view.
    pub top: Cell<usize>,
    /// The buffer revision and width `lines` were drawn for.
    pub drawn: Cell<Option<(usize, usize)>>,
}

impl Preview {
    /// The selection's first and last positions (both included), and whether it is linewise.
    pub fn selected(&self) -> Option<(Position, Position, bool)> {
        let (anchor, linewise) = self.selection?;
        let (start, end) = if anchor <= self.cursor {
            (anchor, self.cursor)
        } else {
            (self.cursor, anchor)
        };
        Some((start, end, linewise))
    }

    /// `pos` moved onto the page: onto a line that exists, and onto a char of it.
    fn clamped(&self, pos: Position) -> Position {
        let lines = self.lines.borrow();
        let line = pos.line.min(lines.len().saturating_sub(1));
        let length = lines.get(line).map_or(0, |text| text.chars().count());
        Position::new(line, pos.col.min(length.saturating_sub(1)))
    }

    /// The selected text, as shown.
    fn selected_text(&self) -> Option<Register> {
        let (start, end, linewise) = self.selected()?;
        let lines = self.lines.borrow();
        let mut text = String::new();
        for line in start.line..=end.line.min(lines.len().saturating_sub(1)) {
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
        Some(Register { text, linewise })
    }
}

impl Editor {
    /// Whether the tab shows its Markdown preview.
    pub fn is_previewing(&self) -> bool {
        self.view.preview.is_some()
    }

    /// `<Tab>`: a Markdown file's tab shows its rendered page, or its text again.
    pub(super) fn toggle_preview(&mut self) {
        if self.view.preview.take().is_some() {
            return;
        }
        let is_markdown = self
            .doc
            .buffer
            .path()
            .and_then(|path| path.extension()?.to_str())
            .is_some_and(|extension| MARKDOWN_EXTENSIONS.contains(&extension));
        if is_markdown {
            self.view.preview = Some(Preview::default());
        } else {
            self.show_message("<Tab> previews Markdown files only".to_string());
        }
    }

    /// `hjkl` in the preview; a count repeats it.
    pub(super) fn preview_move(&mut self, direction: Direction) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        let Position { line, col } = preview.cursor;
        let moved = match direction {
            Direction::Left => Position::new(line, col.saturating_sub(1)),
            Direction::Right => Position::new(line, col + 1),
            Direction::Up => Position::new(line.saturating_sub(1), col),
            Direction::Down => Position::new(line + 1, col),
        };
        preview.cursor = preview.clamped(moved);
    }

    /// `v` / `V` in the preview: start selecting, switch kind, or stop.
    pub(super) fn preview_select(&mut self, linewise: bool) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        preview.selection = match preview.selection {
            Some((_, was_linewise)) if was_linewise == linewise => None,
            Some((anchor, _)) => Some((anchor, linewise)),
            None => Some((preview.cursor, linewise)),
        };
    }

    /// `y` in the preview: the selected text, as shown, to the clipboard; as in vim, the
    /// cursor goes to the selection's start.
    pub(super) fn preview_yank(&mut self) {
        let Some(preview) = &mut self.view.preview else {
            return;
        };
        let (Some(content), Some((start, end, linewise))) =
            (preview.selected_text(), preview.selected())
        else {
            return;
        };
        preview.selection = None;
        preview.cursor = start;
        self.start_flash(Flash::Page(start, end, linewise));
        if let Err(message) = self.registers.store(None, content, true) {
            self.status = Some(message);
            return;
        }
        self.status = self.registers.take_warning();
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
        preview.cursor = preview.clamped(pos);
        preview.selection = anchor.map(|anchor| (preview.clamped(anchor), false));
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
        let line = preview.cursor.line.clamp(top, bottom.max(top));
        preview.cursor = preview.clamped(Position::new(line, preview.cursor.col));
    }
}

#[cfg(test)]
mod tests {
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
        editor.view.preview.as_ref().unwrap().cursor
    }

    #[test]
    fn tab_switches_a_markdown_file_to_its_preview_and_back() {
        let mut editor = previewing(&["Title"]);
        type_keys(&mut editor, "<Tab>");
        assert!(!editor.is_previewing());
        let mut text = Editor::for_test(Buffer::from_text("a"));
        type_keys(&mut text, "<Tab>");
        assert!(!text.is_previewing());
        assert_eq!(text.status(), Some("<Tab> previews Markdown files only"));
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
        assert_eq!(preview.cursor.line, 10, "pulled onto the screen");
    }
}
