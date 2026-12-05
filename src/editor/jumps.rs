//! The jump list, one per window as in vim: where `Ctrl+O` goes back to and `Ctrl+I`
//! (`<Tab>`) forward again. Jumps are `G`, `gg`, searches, `%`, `{` `}`, `:42`, opening a file
//! or another tab.

use super::Editor;
use super::windows::DocumentId;
use crate::text::Position;

/// How many jumps a window remembers, as vim.
const MAX_JUMPS: usize = 100;

/// A place jumped away from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Jump {
    doc: DocumentId,
    pos: Position,
}

#[derive(Debug, Clone, Default)]
pub(super) struct JumpList {
    jumps: Vec<Jump>,
    /// The jump `Ctrl+O` / `Ctrl+I` last went to; `jumps.len()` when none.
    index: usize,
}

impl JumpList {
    /// Moves the jumps in document `doc` with `edits` made to it.
    pub(super) fn follow(&mut self, doc: DocumentId, edits: &[crate::text::TextChange]) {
        for jump in self.jumps.iter_mut().filter(|jump| jump.doc == doc) {
            jump.pos = edits.iter().fold(jump.pos, |pos, edit| edit.follow(pos));
        }
    }

    /// Remembers `jump` as the newest; an older one on the same line goes, as in vim.
    fn push(&mut self, jump: Jump) {
        self.jumps
            .retain(|old| old.doc != jump.doc || old.pos.line != jump.pos.line);
        self.jumps.push(jump);
        if self.jumps.len() > MAX_JUMPS {
            self.jumps.remove(0);
        }
        self.index = self.jumps.len();
    }

    /// `Ctrl+O` from `here`: the jump before. Going back from the newest remembers `here`
    /// first, so `Ctrl+I` comes back to it.
    fn back(&mut self, here: Jump) -> Option<Jump> {
        if self.index == self.jumps.len() {
            self.push(here);
            self.index -= 1;
        }
        self.index = self.index.checked_sub(1)?;
        Some(self.jumps[self.index])
    }

    /// `Ctrl+I`: the jump after the one last gone back to.
    fn forward(&mut self) -> Option<Jump> {
        let next = self.index + 1;
        let jump = *self.jumps.get(next)?;
        self.index = next;
        Some(jump)
    }
}

impl Editor {
    /// Remembers the cursor's place before a jump moves it; a blank, unnamed buffer is no
    /// place to come back to (opening a file replaces it).
    pub(super) fn record_jump(&mut self) {
        if self.doc.is_blank() {
            return;
        }
        let here = self.here();
        self.jumps_mut().push(here);
        self.doc.context = Some(here.pos);
    }

    /// `Ctrl+O`: back to where the last jump came from, skipping files closed since.
    pub(super) fn jump_back(&mut self) {
        let here = self.here();
        while let Some(jump) = self.jumps_mut().back(here) {
            if self.go_to_jump(jump) {
                return;
            }
        }
    }

    /// `Ctrl+I` / `<Tab>`: forward again, after `Ctrl+O`.
    pub(super) fn jump_forward(&mut self) {
        while let Some(jump) = self.jumps_mut().forward() {
            if self.go_to_jump(jump) {
                return;
            }
        }
    }

    /// `g;` (`older`) / `g,`: to the change before / after the one last gone to.
    pub(super) fn change_list_jump(&mut self, older: bool) {
        let doc = &mut self.doc;
        if doc.changes.is_empty() {
            self.status = Some("E664: changelist is empty".to_string());
            return;
        }
        let index = if older {
            doc.change_index.checked_sub(1)
        } else {
            Some(doc.change_index + 1).filter(|&next| next < doc.changes.len())
        };
        let Some(index) = index else {
            self.status = Some(if older {
                "E662: At start of changelist".to_string()
            } else {
                "E663: At end of changelist".to_string()
            });
            return;
        };
        doc.change_index = index;
        let pos = doc.changes[index];
        self.place_cursor(pos);
    }

    fn here(&self) -> Jump {
        Jump {
            doc: self.doc_id,
            pos: self.view.cursor.pos,
        }
    }

    fn jumps_mut(&mut self) -> &mut JumpList {
        &mut self
            .windows
            .get_mut(&self.active_window)
            .expect("the active window is open")
            .jumps
    }

    /// False when the jump's file is no longer open.
    fn go_to_jump(&mut self, jump: Jump) -> bool {
        if jump.doc != self.doc_id {
            if !self.docs.contains_key(&jump.doc) {
                return false;
            }
            self.show_document(jump.doc);
        }
        self.place_cursor(jump.pos);
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after};
    use crate::text::{Buffer, Position};

    #[test]
    fn ctrl_o_goes_back_from_a_jump_and_ctrl_i_forward_again() {
        assert_normal(&[
            ("ab|c\nx\ny", "G<C-o>", "ab|c\nx\ny"),
            ("|a\nb\nc", "G<C-o><C-i>", "a\nb\n|c"),
            ("|a\nb\nc", "G<C-o><Tab>", "a\nb\n|c"),
            ("|a\nb\nc\nd", "Ggg<C-o>", "a\nb\nc\n|d"),
            ("|a\nb\nc\nd", "Ggg<C-o><C-o>", "a\nb\nc\n|d"),
            ("|a\nb\nc\nd", ":3<CR>G2<C-o>", "|a\nb\nc\nd"),
            ("|a\nb\nc\nd", ":3<CR>G2<C-o>2<C-i>", "a\nb\nc\n|d"),
        ]);
    }

    #[test]
    fn searches_pairs_and_paragraphs_are_jumps_and_plain_moves_are_not() {
        assert_normal(&[
            ("|a b\nc", "/c<CR><C-o>", "|a b\nc"),
            ("|a b\nb", "*<C-o>", "|a b\nb"),
            ("|(a\nb)", "%<C-o>", "|(a\nb)"),
            ("|a\n\nb", "}<C-o>", "|a\n\nb"),
            ("|a\nb\nc", "jj<C-o>", "a\nb\n|c"),
            ("|a\nb\nc", "<C-o>", "|a\nb\nc"),
        ]);
    }

    #[test]
    fn a_new_window_starts_with_its_windows_jumps() {
        let editor = editor_after(Buffer::from_text("a\nb\nc"), "G<C-w>v<C-o>");
        assert_eq!(editor.layout().windows().len(), 2);
        assert_eq!(editor.cursor().pos, Position::new(0, 0));
    }

    #[test]
    fn ctrl_o_goes_back_to_the_file_a_jump_left() {
        let dir = crate::testing::TempDir::new("jumps");
        let (first, second) = (dir.join("first.txt"), dir.join("second.txt"));
        std::fs::write(&first, "one\ntwo\n").unwrap();
        std::fs::write(&second, "x\n").unwrap();
        let name = |editor: &crate::editor::Editor| {
            let path = editor.buffer().path().unwrap();
            path.file_name().unwrap().to_string_lossy().into_owned()
        };

        let keys = format!("j:e {}<CR>", second.display());
        let back = editor_after(Buffer::open(&first).unwrap(), &format!("{keys}<C-o>"));
        assert_eq!(name(&back), "first.txt");
        assert_eq!(back.cursor().pos, Position::new(1, 0));
        let forward = editor_after(Buffer::open(&first).unwrap(), &format!("{keys}<C-o><C-i>"));
        assert_eq!(name(&forward), "second.txt");
        let tabs = editor_after(Buffer::open(&first).unwrap(), &format!("{keys}H<C-o>"));
        assert_eq!(name(&tabs), "second.txt", "H to another tab is a jump too");
    }
}
