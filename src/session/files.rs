//! The files shown lately, the lists of files to go to, and files other programs change.

use std::path::{Path, PathBuf};

use super::Session;
use crate::graphics::folder_of;
use crate::popup::{Everywhere, Popup};
use crate::project::Watch;

impl Session {
    /// The file shown now goes first in the recent files.
    pub(super) fn note_recent_file(&mut self) {
        let current = self.editor.buffer().path();
        if current == self.noted.as_deref() {
            return;
        }
        self.noted = current.map(Path::to_path_buf);
        if let Some(path) = current {
            let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            self.recent.note(&full);
        }
    }

    /// `<leader>fr`: the recent files that still exist, the one shown now left out.
    pub(super) fn open_recent_files(&mut self) {
        let current = self
            .noted
            .as_deref()
            .and_then(|path| path.canonicalize().ok());
        let files: Vec<PathBuf> = self
            .recent
            .files()
            .iter()
            .filter(|file| Some(*file) != current.as_ref() && file.is_file())
            .cloned()
            .collect();
        self.open_file_list("Recent Files", &files);
    }

    /// `<leader>,`: the open files, the last shown first, then this one, as LazyVim's
    /// buffer list.
    pub(super) fn open_tab_switcher(&mut self) {
        let open: Vec<PathBuf> = self
            .editor
            .open_files()
            .into_iter()
            .map(|path| path.canonicalize().unwrap_or(path))
            .collect();
        let mut files: Vec<PathBuf> = self
            .recent
            .files()
            .iter()
            .filter(|file| open.contains(file))
            .cloned()
            .collect();
        files.extend(
            open.into_iter()
                .filter(|file| !files.contains(file))
                .collect::<Vec<_>>(),
        );
        if files.len() > 1 {
            files.swap(0, 1);
        }
        self.open_file_list("Open Files", &files);
    }

    fn open_file_list(&mut self, title: &'static str, files: &[PathBuf]) {
        let mut everywhere =
            Everywhere::listed(&self.project_root(), self.file_filter(), title, files);
        everywhere.files.set_open_texts(self.editor.unsaved_texts());
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// Reads open files that another program changed again, in a repository or not; whether
    /// there were any.
    pub(super) fn reload_files_changed_outside(&mut self) -> bool {
        let files = self.editor.open_files();
        if files.is_empty() && self.file_watch.get().is_none() {
            return false;
        }
        self.file_watch.get_or_init(Watch::start);
        let Some(Some(watch)) = self.file_watch.get_mut() else {
            return false;
        };
        let changed = watch.take();
        let folders = files.iter().map(|file| folder_of(file).to_path_buf());
        // a folder made again came with files whose changes nobody saw
        let is_new = watch.follow(&folders.collect());
        // by name, as the watcher may write a path another way
        let is_open = |path: &PathBuf| {
            files
                .iter()
                .any(|file| file.file_name() == path.file_name())
        };
        let has_changed = is_new || changed.iter().any(is_open);
        std::mem::replace(&mut self.has_changed_files, has_changed)
            && self.editor.reload_changed_files() > 0
    }
}
