//! The Project tool window.

use std::path::{Path, PathBuf};

use super::{Focus, Session, relative_name};
use crate::action::ProjectAction;
use crate::file_dialog::{FileDialog, Request as FileRequest};
use crate::popup::Popup;
use crate::project::ProjectTree;

impl Session {
    pub(super) fn move_tree_selection(&mut self, rows: isize) {
        if let Some(tree) = self.project_mut() {
            tree.move_by(rows);
        }
    }

    pub(super) fn toggle_project(&mut self) {
        self.is_commit_shown = false;
        if self.is_project_shown && self.focus == Focus::Project {
            self.is_project_shown = false;
            self.focus = Focus::Editor;
            return;
        }
        self.show_project();
    }

    /// Shows the Project tool window and focuses it.
    pub(super) fn show_project(&mut self) {
        if self.project.is_none() {
            match ProjectTree::open(Path::new(".")) {
                Ok(tree) => self.project = Some(tree),
                Err(error) => {
                    self.editor.show_message(format!("project: {error}"));
                    return;
                }
            }
        }
        self.is_project_shown = true;
        self.focus = Focus::Project;
    }

    /// As LazyVim's explorer: while the Project tool window shows, the file being edited is
    /// selected in it, its folders opened.
    pub(super) fn follow_current_file(&mut self) {
        let Some(tree) = self.project.as_mut().filter(|_| self.is_project_shown) else {
            // shown again, it finds the file again
            self.followed = None;
            return;
        };
        let current = self.editor.buffer().path();
        if current == self.followed.as_deref() {
            return;
        }
        self.followed = current.map(Path::to_path_buf);
        if let Some(full) = current.and_then(|path| path.canonicalize().ok()) {
            tree.reveal(&full);
        }
    }

    pub(super) fn project_action(&mut self, action: ProjectAction) {
        let Some(tree) = self.project_mut() else {
            return;
        };
        let selected = tree.selected_entry().map(|entry| entry.path.clone());
        if matches!(action, ProjectAction::Copy | ProjectAction::Cut) {
            if let Some(path) = &selected {
                let is_cut = action == ProjectAction::Cut;
                tree.set_clipboard(Some((path.clone(), is_cut)));
                let name = relative_name(&self.project_root(), path);
                let verb = if is_cut { "Cut" } else { "Copied" };
                self.editor.show_message(format!("{verb} {name}"));
            }
            return;
        }
        if action == ProjectAction::Paste {
            let plan = self
                .project
                .as_ref()
                .filter(|_| self.is_project_shown)
                .and_then(|tree| {
                    let (source, is_cut) = tree.clipboard()?;
                    let folder = tree.folder_for_new();
                    let name = source.file_name()?;
                    let to = folder.join(name);
                    Some((source.to_path_buf(), is_cut, folder, to))
                });
            let Some((source, is_cut, folder, to)) = plan else {
                self.editor
                    .show_message("project: nothing copied or cut yet".to_string());
                return;
            };
            if std::fs::symlink_metadata(&to).is_ok() {
                // a name already taken: ask for a new one, proposed as name-new
                self.open_popup(Popup::File(FileDialog::paste(&source, is_cut, &folder)));
                return;
            }
            // a cut is a move: an open tab of the file follows it, as with `r`
            let request = if is_cut {
                FileRequest::Rename {
                    from: source,
                    to: to.clone(),
                }
            } else {
                FileRequest::Copy {
                    from: source,
                    to: to.clone(),
                }
            };
            if self.run_file_request(&request)
                && let Some(tree) = self.project_mut()
            {
                // pasted once: the item is not waiting to be pasted anymore
                tree.set_clipboard(None);
            }
            return;
        }
        let dialog = match action {
            ProjectAction::Add => Some(FileDialog::new_file(&tree.folder_for_new(), tree.root())),
            ProjectAction::Rename => selected.as_deref().map(FileDialog::rename),
            ProjectAction::Delete => selected
                .as_deref()
                .map(|path| FileDialog::delete(path, tree.root())),
            _ => None,
        };
        if let Some(dialog) = dialog {
            self.open_popup(Popup::File(dialog));
            return;
        }
        let opened = match action {
            ProjectAction::Add
            | ProjectAction::Rename
            | ProjectAction::Delete
            | ProjectAction::Copy
            | ProjectAction::Cut
            | ProjectAction::Paste => return,
            ProjectAction::Refresh => {
                if let Err(error) = tree.reload() {
                    self.editor.show_message(format!("project: {error}"));
                }
                return;
            }
            ProjectAction::ToggleHidden | ProjectAction::ToggleIgnored => {
                let message = toggle_filter(tree, action == ProjectAction::ToggleHidden);
                self.editor.show_message(message);
                self.remember_tree_filter();
                return;
            }
            ProjectAction::Open | ProjectAction::OpenInSplit { .. } => tree.open_selected(),
            ProjectAction::Toggle => tree.toggle_selected(),
            ProjectAction::Down => return tree.move_by(1),
            ProjectAction::Up => return tree.move_by(-1),
            ProjectAction::First => return tree.select_first(),
            ProjectAction::Last => return tree.select_last(),
            ProjectAction::Close => return tree.close_selected(),
            ProjectAction::Hide => {
                self.is_project_shown = false;
                self.focus = Focus::Editor;
                return;
            }
        };
        match opened {
            Ok(Some(path)) => {
                match action {
                    ProjectAction::OpenInSplit { vertical } => {
                        self.editor.split_open(vertical, &path)
                    }
                    _ => self.editor.open_file(&path),
                }
                self.focus = Focus::Editor;
            }
            Ok(None) => {}
            Err(error) => self.editor.show_message(format!("project: {error}")),
        }
    }
}

/// Whether `path` lies inside `root` (and isn't `root` itself), by its parts: it may not exist
/// yet, and each `..` steps back out.
pub(super) fn is_inside(root: &Path, path: &Path) -> bool {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                if !resolved.pop() {
                    return false;
                }
            }
            std::path::Component::CurDir => {}
            other => resolved.push(other),
        }
    }
    resolved.starts_with(root) && resolved != root
}

/// `H` / `I` in the Project tool window: hidden or ignored files on or off, in the tree and
/// in searches; says which, as LazyVim's explorer.
pub(super) fn toggle_filter(tree: &mut ProjectTree, is_hidden: bool) -> String {
    let mut filter = tree.filter();
    let (shows, what) = if is_hidden {
        (&mut filter.shows_hidden, "Hidden")
    } else {
        (&mut filter.shows_ignored, "Ignored")
    };
    *shows = !*shows;
    let is_shown = *shows;
    if let Err(error) = tree.set_filter(filter) {
        return format!("project: {error}");
    }
    let state = if is_shown { "shown" } else { "left out" };
    format!("{what} files {state} (tree and searches)")
}
