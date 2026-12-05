//! Marks: `m{a-z}` in a file, `m{A-Z}` naming the file too, and the marks vim keeps itself:
//! `'` (before the last jump), `.` (the last change), `^` (where INSERT was left), `<` / `>`
//! (the last selection). `'{mark}` goes to the mark's line, `` `{mark} `` to the mark itself;
//! marks and jumps move with the edits made above them.

use std::path::PathBuf;

use super::Editor;
use super::windows::DocumentId;
use crate::text::{Position, TextChange};
use crate::vim::Motion;

/// A mark `A` to `Z`: a place in a file, found again by path once the file is closed.
#[derive(Debug, Clone)]
pub(super) struct GlobalMark {
    doc: DocumentId,
    path: Option<PathBuf>,
    pos: Position,
}

impl Editor {
    /// `m{mark}`.
    pub(super) fn set_mark(&mut self, mark: char) {
        let pos = self.view.cursor.pos;
        match mark {
            'a'..='z' => {
                self.doc.marks.insert(mark, pos);
            }
            'A'..='Z' => {
                let path = self.doc.buffer.path().map(PathBuf::from);
                let doc = self.doc_id;
                self.global_marks
                    .insert(mark, GlobalMark { doc, path, pos });
            }
            '\'' | '`' => self.doc.context = Some(pos),
            _ => {
                self.status =
                    Some("E191: Argument must be a letter or forward/backward quote".to_string())
            }
        }
    }

    /// Where `mark` is in this file, if it is set here.
    pub(super) fn mark_position(&self, mark: char) -> Option<Position> {
        let selection = self.view.last_visual.map(|(anchor, cursor, _)| {
            if anchor <= cursor {
                (anchor, cursor)
            } else {
                (cursor, anchor)
            }
        });
        match mark {
            'a'..='z' => self.doc.marks.get(&mark).copied(),
            'A'..='Z' => self
                .global_marks
                .get(&mark)
                .filter(|global| global.doc == self.doc_id)
                .map(|global| global.pos),
            '\'' | '`' => self.doc.context,
            '.' => self.doc.changes.last().copied(),
            '^' => self.view.last_insert,
            '<' => selection.map(|(start, _)| start),
            '>' => selection.map(|(_, end)| end),
            _ => None,
        }
    }

    /// The mark a motion goes to, for its context.
    pub(super) fn mark_for(&self, motion: Motion) -> Option<Position> {
        match motion {
            Motion::ToMark { mark, .. } => {
                self.mark_position(mark).map(|pos| self.kept_on_text(pos))
            }
            _ => None,
        }
    }

    /// `'A` / `` `A `` for a mark in another file: that file's tab (opening the file if it
    /// was closed), the cursor on the mark; true when it was there.
    pub(super) fn go_to_mark_file(&mut self, mark: char) -> bool {
        let Some(global) = self.global_marks.get(&mark).cloned() else {
            return false;
        };
        if global.doc == self.doc_id {
            return false;
        }
        self.record_jump();
        if self.docs.contains_key(&global.doc) {
            self.show_document(global.doc);
        } else if let Some(path) = &global.path {
            self.open_file(path);
            let opened = self.doc_id;
            if let Some(global) = self.global_marks.get_mut(&mark) {
                global.doc = opened;
            }
        } else {
            self.report_mark_not_set();
            return true;
        }
        self.place_cursor(global.pos);
        true
    }

    pub(super) fn report_mark_not_set(&mut self) {
        self.failed = true;
        self.status = Some("E20: Mark not set".to_string());
    }

    /// Moves the jumps and file marks on this document with `edits` made to it.
    pub(super) fn follow_edits(&mut self, edits: &[TextChange]) {
        let doc = self.doc_id;
        self.view.folds.follow(edits);
        for window in self.windows.values_mut() {
            window.jumps.follow(doc, edits);
            for tab in window.tabs.iter_mut().filter(|tab| tab.doc == doc) {
                tab.view.folds.follow(edits);
            }
        }
        for global in self
            .global_marks
            .values_mut()
            .filter(|global| global.doc == doc)
        {
            global.pos = edits.iter().fold(global.pos, |pos, edit| edit.follow(pos));
        }
    }

    /// `pos` on the text: the last line at most, and a char on its line.
    fn kept_on_text(&self, pos: Position) -> Position {
        let line = pos.line.min(self.doc.buffer.last_line());
        let len = self.doc.buffer.line_len(line);
        Position::new(line, pos.col.min(len))
    }
}

#[cfg(test)]
mod tests {
    use crate::editor::Editor;
    use crate::testing::{assert_normal, editor_after, type_keys};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn marks_are_set_and_gone_to() {
        assert_normal(&[
            ("a\nb|c\nd", "majj'a", "a\n|bc\nd"),
            ("a\nb|c\nd", "majj`a", "a\nb|c\nd"),
            ("a\n|b\nc", "majd'a", "|a"),
            ("a\n|b\nc\nd", "mbGd`b", "a\n|d"),
            ("a\nb|c\nd", "ma0jy`ap", "a\nbc|c\nd"),
            ("|a\nb\nc", "majjv'ad", "|"),
        ]);
    }

    #[test]
    fn quote_quote_goes_back_and_forth_between_jumps() {
        assert_normal(&[
            ("|a\nb\nc", "G''", "|a\nb\nc"),
            ("|a\nb\nc", "G''''", "a\nb\n|c"),
            ("a|b\nc", "jgg``", "ab\n|c"),
            ("a\n|b\nc", "m'gg''", "a\n|b\nc"),
        ]);
    }

    #[test]
    fn vims_own_marks() {
        assert_normal(&[
            ("|ab\ncd\nef", "jlxgg'.", "ab\n|c\nef"),
            ("|ab\ncd", "jAx<Esc>gg`^", "ab\ncd|x"),
            ("|ab\ncd\nef", "jvl<Esc>gg`>", "ab\nc|d\nef"),
            ("|ab\ncd\nef", "jlvh<Esc>G`<lt>", "ab\n|cd\nef"),
        ]);
    }

    #[test]
    fn marks_follow_lines_added_or_removed_above_them() {
        assert_normal(&[
            ("a\nb\n|c", "maggOx<Esc>'a", "x\na\nb\n|c"),
            ("a\nb\n|c", "maggdd'a", "b\n|c"),
            ("a\n|b\nc", "majggOx<Esc><C-o>", "x\na\nb\n|c"),
            ("a\nb\n|c", "maggOx<Esc>uu'a", "a\nb\n|c"),
        ]);
    }

    #[test]
    fn marks_name_lines_in_a_command_range() {
        assert_normal(&[
            ("|x\nx\nx\nx", "jmajmbgg:'a,'bs/x/y/<CR>", "x\ny\n|y\nx"),
            ("|x\nx", "jma:'a<CR>", "x\n|x"),
        ]);
        let editor = editor_after(Buffer::from_text("a"), ":'a,'bs/a/b/<CR>");
        assert_eq!(editor.status(), Some("E20: Mark not set"));
    }

    #[test]
    fn a_mark_not_set_says_so() {
        let editor = editor_after(Buffer::from_text("a\nb"), "j'a");
        assert_eq!(editor.status(), Some("E20: Mark not set"));
        assert_eq!(editor.cursor().pos.line, 1);
        let editor = editor_after(Buffer::from_text("a"), "d'a");
        assert_eq!(editor.status(), Some("E20: Mark not set"));
        assert_eq!(editor.buffer().text(), "a");
        let editor = editor_after(Buffer::from_text("a"), "m1");
        assert!(editor.status().unwrap().starts_with("E191"));
        assert_eq!(type_keys("|ab", "v'a"), ("|ab".to_string(), Mode::Visual));
    }

    #[test]
    fn capital_marks_open_their_file() {
        let dir = crate::testing::TempDir::new("marks");
        for name in ["a", "b"] {
            std::fs::write(dir.join(name), "1\n2\n3\n").unwrap();
        }
        let keys = format!("jmA:e {}<CR>G'A", dir.join("b").display());
        let editor = editor_after(Buffer::open(&dir.join("a")).unwrap(), &keys);
        assert_eq!(editor.document().name(), "a");
        assert_eq!(editor.cursor().pos.line, 1);
        // the file closed meanwhile opens again
        let keys = format!("jmA:e {}<CR>H:bd<CR>'A", dir.join("b").display());
        let editor: Editor = editor_after(Buffer::open(&dir.join("a")).unwrap(), &keys);
        assert_eq!(editor.document().name(), "a");
        assert_eq!(editor.cursor().pos.line, 1);
    }
}
