//! The Commit dialog's message box: a small vim editor of its own. Typing goes in as usual;
//! `<Esc>` gives Normal mode with the editor's motions, `v` / `V` selections, `y` / `d` / `p`
//! through the clipboard, `u` undo; `<Esc>` again leaves the box.

use std::fmt;
use std::io;

use ratatui::crossterm::event::KeyCode;

use crate::action::Action;
use crate::editor::Editor;
use crate::input::{Dispatcher, Key};
use crate::text::Buffer;
use crate::vim::register::Clipboard;
use crate::vim::{Mode, default_keymap};

const ESC: Key = Key::plain(KeyCode::Esc);
const COLON: Key = Key::char(':');
const SLASH: Key = Key::char('/');
const QUESTION: Key = Key::char('?');

pub struct MessageBox {
    editor: Editor,
    /// Its own, so a half-typed command here never mixes with the editor's.
    keys: Dispatcher,
}

/// The box borrows the main editor's registers for every key (`MessageBox::key`), so it
/// never reaches this one.
struct Borrowed;

impl Clipboard for Borrowed {
    fn get(&self) -> io::Result<String> {
        Err(io::Error::other(
            "the message box uses the editor's clipboard",
        ))
    }

    fn set(&mut self, _: &str) -> io::Result<()> {
        Err(io::Error::other(
            "the message box uses the editor's clipboard",
        ))
    }
}

impl Default for MessageBox {
    fn default() -> Self {
        Self {
            editor: Editor::new(Buffer::default(), Box::new(Borrowed)),
            keys: Dispatcher::new(default_keymap()),
        }
    }
}

impl fmt::Debug for MessageBox {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter
            .debug_struct("MessageBox")
            .field("text", &self.text())
            .field("mode", &self.editor.mode())
            .finish()
    }
}

impl MessageBox {
    pub fn text(&self) -> String {
        self.editor.buffer().text()
    }

    /// Its text, cursor, mode and selection, for drawing.
    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// Replaces the text (a suggested or amended message, or none after a commit).
    pub fn set_text(&mut self, text: &str) {
        self.editor = Editor::new(Buffer::from_text(text), Box::new(Borrowed));
        self.keys.cancel();
    }

    /// Typing again, after the last char, as the box always starts.
    pub fn start_typing(&mut self) {
        self.keys.cancel();
        self.editor.apply(&Action::SetMode(Mode::Normal));
        for key in [Key::char('G'), Key::char('A')] {
            for action in self.keys.feed(Mode::Normal, key) {
                self.editor.apply(&action);
            }
        }
    }

    /// Whether keys typed so far wait for more (`d` waiting for its motion).
    pub fn is_waiting(&self) -> bool {
        !self.keys.pending().is_empty()
    }

    /// Text pasted into the box, as the editor takes it; dropped while a command waits.
    pub fn paste(&mut self, text: &str) {
        if !self.is_waiting() {
            self.editor.apply(&Action::Paste(text.to_string()));
        }
    }

    /// A key typed into the box, with `main`'s registers, so the clipboard and yanks are
    /// shared with the editor; its messages (`3 lines yanked`, a clipboard problem) show in
    /// `main`'s status. False for `<Esc>` in Normal mode: the box is left.
    pub fn key(&mut self, key: Key, main: &mut Editor) -> bool {
        let mode = self.editor.mode();
        if !self.is_waiting() && mode == Mode::Normal && key == ESC {
            return false;
        }
        // `:`, `/` and `?` open a prompt the box has no room for
        if !self.is_waiting() && !mode.types_text() && matches!(key, COLON | SLASH | QUESTION) {
            return true;
        }
        main.swap_registers(&mut self.editor);
        for action in self.keys.feed(mode, key) {
            self.editor.apply(&action);
        }
        main.swap_registers(&mut self.editor);
        if let Some(status) = self.editor.status() {
            main.show_message(status.to_string());
            self.editor.clear_status();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::keys;
    use crate::text::Position;

    fn typed(message: &mut MessageBox, main: &mut Editor, notation: &str) -> bool {
        keys(notation).into_iter().all(|key| message.key(key, main))
    }

    #[test]
    fn it_types_then_edits_like_vim() {
        let mut main = Editor::for_test(Buffer::from_text("code"));
        let mut message = MessageBox::default();
        message.set_text("Fix it");
        message.start_typing();
        assert_eq!(message.editor().mode(), Mode::Insert);
        assert!(typed(&mut message, &mut main, " now<CR>body"));
        assert_eq!(message.text(), "Fix it now\nbody");

        // Normal mode: motions and operators; u undoes
        assert!(typed(&mut message, &mut main, "<Esc>k0dw"));
        assert_eq!(message.text(), "it now\nbody");
        assert!(typed(&mut message, &mut main, "u"));
        assert_eq!(message.text(), "Fix it now\nbody");
        assert_eq!(main.buffer().text(), "code", "the editor is untouched");
    }

    #[test]
    fn a_paste_goes_in_as_text_without_autoindent() {
        let mut main = Editor::for_test(Buffer::default());
        let mut message = MessageBox::default();
        message.set_text("  Fix");
        message.start_typing();
        message.paste("\nbody");
        assert_eq!(message.text(), "  Fix\nbody");
        assert_eq!(main.buffer().text(), "", "the editor is untouched");
        assert!(typed(&mut message, &mut main, "<Esc>u"));
        assert_eq!(message.text(), "  Fix");
    }

    #[test]
    fn copy_and_paste_go_through_the_editors_clipboard() {
        let mut main = Editor::for_test(Buffer::from_text("code"));
        let mut message = MessageBox::default();
        message.set_text("Fix the parser");
        message.start_typing();
        // select "parser", copy it, paste it at the start
        assert!(typed(&mut message, &mut main, "<Esc>bvey0P"));
        assert_eq!(message.text(), "parserFix the parser");
        // what the box copied, the editor pastes
        let main_after = {
            let mut actions = Dispatcher::new(default_keymap());
            for key in keys("P") {
                for action in actions.feed(Mode::Normal, key) {
                    main.apply(&action);
                }
            }
            main.buffer().text()
        };
        assert_eq!(main_after, "parsercode");
        // and the other way: V selects the line, d cuts it, p puts it back below
        assert!(typed(&mut message, &mut main, "Vd"));
        assert_eq!(message.text(), "");
        assert!(typed(&mut message, &mut main, "p"));
        assert_eq!(message.text(), "\nparserFix the parser");
        assert_eq!(message.editor().cursor().pos, Position::new(1, 0));
    }

    #[test]
    fn esc_in_normal_mode_leaves_and_prompts_are_ignored() {
        let mut main = Editor::for_test(Buffer::from_text("code"));
        let mut message = MessageBox::default();
        message.start_typing();
        assert!(typed(&mut message, &mut main, "x<Esc>"));
        assert!(typed(&mut message, &mut main, ":/?"), "no prompt");
        assert_eq!(message.editor().mode(), Mode::Normal);
        assert!(typed(&mut message, &mut main, "d"));
        assert!(message.is_waiting());
        assert!(
            typed(&mut message, &mut main, "<Esc>"),
            "cancels the d first"
        );
        assert!(!message.key(ESC, &mut main), "then leaves");
        assert_eq!(message.text(), "x");
    }
}
