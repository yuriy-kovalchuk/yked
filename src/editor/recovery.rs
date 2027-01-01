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

/// A file whose unsaved text this session keeps, and the revision last written.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    path: PathBuf,
    revision: usize,
}

impl Editor {
    /// Keeps the text of changed buffers under `folder` between runs (crash recovery).
    pub fn with_recovery_folder(mut self, folder: PathBuf) -> Self {
        self.recovery = Some(Recovery::new(folder));
        // the files open already, as the first one named on the command line
        let offers = self
            .documents()
            .filter_map(|(_, doc)| self.recovery_offer_for(&doc.buffer))
            .collect();
        self.recovery_offers = offers;
        self
    }

    /// Whether the active file has kept unsaved text and waits for the answer to loading it.
    pub fn is_offering_recovery(&self) -> bool {
        self.offer_index().is_some()
    }

    fn offer_index(&self) -> Option<usize> {
        let path = self.doc.buffer.path()?;
        self.recovery_offers.iter().position(|offer| offer == path)
    }

    /// The answer to the offer: `Some(true)` loads the kept text as one change (`u` takes
    /// it back), `Some(false)` drops it, `None` (any other key) leaves both alone.
    pub fn answer_recovery(&mut self, answer: Option<bool>) {
        let Some(index) = self.offer_index() else {
            return;
        };
        let path = self.recovery_offers.remove(index);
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

    /// Keeps the changed buffer's text, and drops the kept text of files this editor changed
    /// that have no unsaved changes any more: saved, undone back, closed, or dropped by
    /// quitting. A file kept by an earlier session is left alone until this one changes it.
    /// Called at the end of every `apply`, and now and then while nothing is typed, for what
    /// was typed since the last time it was due.
    pub fn note_recovery(&mut self) {
        let is_unsaved = |kept: &Kept| {
            !self.should_quit
                && self
                    .documents()
                    .any(|(_, doc)| doc.buffer.path() == Some(&kept.path) && doc.buffer.is_dirty())
        };
        let (kept, done) = self.kept.iter().cloned().partition(is_unsaved);
        self.kept = kept;
        let Some(recovery) = &mut self.recovery else {
            return;
        };
        let done: Vec<Kept> = done;
        for kept in &done {
            recovery.clear(&kept.path);
        }
        if self.should_quit {
            return;
        }
        let documents = std::iter::once(&self.doc).chain(self.docs.values());
        for buffer in documents.map(|doc| &doc.buffer).filter(|it| it.is_dirty()) {
            let Some(path) = buffer.path() else {
                continue;
            };
            let revision = buffer.revision();
            let kept = self.kept.iter_mut().find(|kept| kept.path == path);
            let is_kept = kept.as_ref().is_some_and(|kept| kept.revision == revision);
            // the text is only put together when it is written
            if is_kept || !recovery.is_due(path) {
                continue;
            }
            if !recovery.store(path, &buffer.text()) {
                // tried again when it is due again
                continue;
            }
            match kept {
                Some(kept) => kept.revision = revision,
                None => self.kept.push(Kept {
                    path: path.to_path_buf(),
                    revision,
                }),
            }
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

    #[test]
    fn the_first_file_asks_for_its_kept_text() {
        let dir = TempDir::new("recovery-first");
        let (_, file, _) = offering(&dir);
        let mut editor = Editor::for_test(Buffer::open(&file).unwrap())
            .with_recovery_folder(dir.path().join("kept"));
        assert_eq!(editor.status(), Some(OFFER));
        editor.apply(&Action::RecoveryAnswer(Some(true)));
        assert_eq!(editor.buffer().text(), "kept text");
    }

    #[test]
    fn kept_text_is_only_asked_for_and_loaded_in_its_own_file() {
        let dir = TempDir::new("recovery-two-files");
        let (_, file, _) = offering(&dir);
        let other = dir.path().join("other.txt");
        std::fs::write(&other, "other\n").unwrap();
        // as `yked other.txt a.txt` opens them
        let mut editor = Editor::for_test(Buffer::open(&other).unwrap())
            .with_recovery_folder(dir.path().join("kept"));
        editor.open(Buffer::open(&file).unwrap());
        editor.switch_tab(0);
        assert!(!editor.is_offering_recovery());
        assert_ne!(editor.status(), Some(OFFER));
        editor.apply(&Action::RecoveryAnswer(Some(true)));
        assert_eq!(editor.buffer().text(), "other");

        editor.switch_tab(1);
        assert_eq!(editor.status(), Some(OFFER));
        editor.apply(&Action::RecoveryAnswer(Some(true)));
        assert_eq!(editor.buffer().text(), "kept text");
    }

    #[test]
    fn saved_or_dropped_changes_are_not_asked_for_again() {
        for keys in [
            ":wq<CR>", "ZZ", ":q!<CR>", ":qa!<CR>", ":wqa<CR>", ":e!<CR>",
        ] {
            let dir = TempDir::new("recovery-left-over");
            let file = dir.path().join("a.txt");
            std::fs::write(&file, "a\n").unwrap();
            let mut editor = Editor::for_test(Buffer::open(&file).unwrap())
                .with_recovery_folder(dir.path().join("kept"));
            let kept = Recovery::new(dir.path().join("kept"));
            editor = crate::testing::typed_into(editor, "x");
            assert!(kept.has(&file), "{keys}");
            editor = crate::testing::typed_into(editor, keys);
            assert!(!kept.has(&file), "{keys}");
        }
    }

    #[test]
    fn the_last_typing_is_kept_without_another_key() {
        let dir = TempDir::new("recovery-idle");
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        let mut editor = Editor::for_test(Buffer::open(&file).unwrap())
            .with_recovery_folder(dir.path().join("kept"));
        editor.apply(&Action::SetMode(Mode::Insert));
        editor.apply(&Action::InsertChar('x'));
        editor.apply(&Action::InsertChar('y'));
        std::thread::sleep(std::time::Duration::from_millis(1100));
        // what the session does while nothing is typed
        editor.note_recovery();
        let kept = Recovery::new(dir.path().join("kept"));
        assert_eq!(kept.load(&file).as_deref(), Some("xya"));
    }

    #[test]
    fn text_that_could_not_be_kept_is_tried_again_without_another_key() {
        let dir = TempDir::new("recovery-again");
        let file = dir.join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        let mut editor =
            Editor::for_test(Buffer::open(&file).unwrap()).with_recovery_folder(dir.join("kept"));
        // the folder can't be made: a file is in its place
        let folder = dir.join("kept");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::write(&folder, "").unwrap();
        editor.apply(&Action::SetMode(Mode::Insert));
        editor.apply(&Action::InsertChar('x'));
        std::fs::remove_file(&folder).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        editor.note_recovery();
        assert!(Recovery::new(folder).has(&file));
    }
}
