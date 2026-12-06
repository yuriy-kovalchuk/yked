//! The recovery offer: when a file opens and its unsaved text from a previous session is
//! kept, the editor asks for it. `y` loads the text as one change, `n` or `<Esc>` drops it,
//! any other key leaves both alone. Changed buffers are kept by `note_recovery`, called at
//! the end of every `Editor::apply`.

use std::path::PathBuf;

use super::Editor;
use crate::recovery::Recovery;
use crate::text::{Cursor, Position};

/// What the status line says while an offer waits for its answer.
pub(super) const OFFER: &str =
    "Unsaved changes from a previous session: y loads them, n or Esc drops them";

impl Editor {
    /// Keeps the text of changed buffers under `folder` between runs (crash recovery).
    pub fn with_recovery_folder(mut self, folder: PathBuf) -> Self {
        self.recovery = Some(Recovery::new(folder));
        self
    }

    /// Whether a file with kept unsaved text waits for the answer to loading it.
    pub fn is_offering_recovery(&self) -> bool {
        self.recovery_offer.is_some()
    }

    /// The answer to the offer: `Some(true)` loads the kept text as one change (`u` takes
    /// it back), `Some(false)` drops it, `None` (any other key) leaves both alone.
    pub fn answer_recovery(&mut self, answer: Option<bool>) {
        let Some(path) = self.recovery_offer.take() else {
            return;
        };
        match answer {
            Some(true) => {
                if let Some(text) = self
                    .recovery
                    .as_ref()
                    .and_then(|recovery| recovery.load(&path))
                {
                    self.load_recovered(&text);
                    self.status = Some(format!(
                        "Loaded the unsaved changes kept for {}",
                        path.display()
                    ));
                }
            }
            Some(false) => {
                if let Some(recovery) = &mut self.recovery {
                    recovery.clear(&path);
                }
                self.status = Some(format!(
                    "The changes kept for {} are dropped",
                    path.display()
                ));
            }
            None => {}
        }
    }

    /// The kept text replaces the buffer's text as one change, so `u` takes it back.
    fn load_recovered(&mut self, text: &str) {
        let end = self
            .doc
            .buffer
            .position_of(self.doc.buffer.text().chars().count());
        self.doc.buffer.commit_change(Position::new(0, 0));
        self.doc.buffer.remove(Position::new(0, 0), end);
        self.doc.buffer.insert(Position::new(0, 0), text);
        self.doc.buffer.commit_change(Position::new(0, 0));
        self.view.cursor = Cursor::at(Position::new(0, 0));
    }

    /// Keeps the changed buffer's text, and drops the kept text of a buffer this editor
    /// changed and is clean again (saved or undone back). A file kept by an earlier session
    /// is left alone until this one changes it. Called at the end of every `apply`.
    pub(super) fn note_recovery(&mut self) {
        let Some(recovery) = &mut self.recovery else {
            return;
        };
        let Some(path) = self.doc.buffer.path() else {
            return;
        };
        let path = path.to_path_buf();
        if self.doc.buffer.is_dirty() {
            recovery.store(&path, &self.doc.buffer.text());
            self.last_kept = Some(path);
        } else if self.last_kept.as_ref() == Some(&path) {
            recovery.clear(&path);
            self.last_kept = None;
        }
    }

    /// The path to offer recovery for when `buffer` opens: one whose unsaved text from a
    /// previous session is still kept.
    pub(super) fn recovery_offer_for(&self, buffer: &crate::text::Buffer) -> Option<PathBuf> {
        let recovery = self.recovery.as_ref()?;
        let path = buffer.path()?;
        recovery.has(path).then(|| path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::testing::TempDir;
    use crate::text::Buffer;
    use crate::vim::Mode;

    /// An editor keeping recoveries under a fresh folder, and the folder's kept texts.
    fn editor_keeping(dir: &TempDir) -> Editor {
        Editor::for_test(Buffer::default()).with_recovery_folder(dir.path().join("kept"))
    }

    /// A file on disk with its unsaved text kept, and an editor about to open it. The kept
    /// text has no line break at its end: a buffer's `text()` leaves the file's final line
    /// break out, and `save` puts it back.
    fn offering(dir: &TempDir) -> (Editor, std::path::PathBuf, Recovery) {
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "on disk\n").unwrap();
        let mut recovery = Recovery::new(dir.path().join("kept"));
        recovery.store(&file, "kept text");
        let mut editor = editor_keeping(dir);
        editor.open_file(&file);
        (editor, file, recovery)
    }

    #[test]
    fn a_file_with_kept_text_asks_for_it() {
        let dir = TempDir::new("recovery-offer");
        let (editor, _, _) = offering(&dir);
        assert!(editor.is_offering_recovery());
        assert_eq!(editor.status(), Some(OFFER));
    }

    #[test]
    fn yes_loads_the_kept_text_as_one_change() {
        let dir = TempDir::new("recovery-yes");
        let (mut editor, file, recovery) = offering(&dir);
        editor.apply(&Action::RecoveryAnswer(Some(true)));
        assert!(!editor.is_offering_recovery());
        assert_eq!(editor.buffer().text(), "kept text");
        assert!(editor.buffer().is_dirty(), "the loaded text is unsaved");
        // the kept text stays for now: a crash before saving must not lose it
        assert!(recovery.has(&file));
        // and `u` takes the load back
        editor.apply(&Action::Undo);
        assert_eq!(editor.buffer().text(), "on disk");
    }

    #[test]
    fn no_drops_the_kept_text_and_leaves_the_file_alone() {
        let dir = TempDir::new("recovery-no");
        let (mut editor, file, recovery) = offering(&dir);
        editor.apply(&Action::RecoveryAnswer(Some(false)));
        assert!(!editor.is_offering_recovery());
        assert!(!recovery.has(&file));
        assert_eq!(editor.buffer().text(), "on disk");
        assert!(!editor.buffer().is_dirty());
    }

    #[test]
    fn any_other_key_leaves_both_alone() {
        let dir = TempDir::new("recovery-other");
        let (mut editor, file, recovery) = offering(&dir);
        editor.apply(&Action::RecoveryAnswer(None));
        assert!(!editor.is_offering_recovery());
        assert!(recovery.has(&file));
        assert_eq!(editor.buffer().text(), "on disk");
    }

    #[test]
    fn a_changed_buffer_is_kept_and_saving_drops_it() {
        let dir = TempDir::new("recovery-keep");
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        let mut editor = Editor::for_test(Buffer::open(&file).unwrap())
            .with_recovery_folder(dir.path().join("kept"));
        let kept = Recovery::new(dir.path().join("kept"));
        assert!(!kept.has(&file));
        editor.apply(&Action::SetMode(Mode::Insert));
        editor.apply(&Action::InsertChar('x'));
        assert!(kept.has(&file), "the change is not kept");
        assert_eq!(kept.load(&file).as_deref(), Some("xa"));
        editor.apply(&Action::Save);
        assert!(!kept.has(&file), "saving drops the kept text");
    }

    #[test]
    fn undoing_back_to_the_file_drops_the_kept_text() {
        let dir = TempDir::new("recovery-undo");
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        let mut editor = Editor::for_test(Buffer::open(&file).unwrap())
            .with_recovery_folder(dir.path().join("kept"));
        let kept = Recovery::new(dir.path().join("kept"));
        editor.apply(&Action::SetMode(Mode::Insert));
        editor.apply(&Action::InsertChar('x'));
        assert!(kept.has(&file));
        editor.apply(&Action::SetMode(Mode::Normal));
        editor.apply(&Action::Undo);
        assert!(!kept.has(&file));
    }
}
