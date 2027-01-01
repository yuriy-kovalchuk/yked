//! The Conflicts dialog and the merge window.

use std::path::Path;

use super::popups::PREVIEW_SCROLL;
use super::{Focus, Session, relative_name};
use crate::action::MergeAction;
use crate::conflicts::Conflicts;
use crate::git::{self, history, merge};
use crate::merge_view::MergeView;
use crate::popup::Popup;
use crate::text::counted;

impl Session {
    /// `<Space>gm`, or when an operation stops at conflicts: the Conflicts dialog.
    pub(super) fn open_conflicts(&mut self) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Conflicts: not in a git repository".to_string());
            return;
        };
        let files = git::conflicted_files(&root);
        let operation = merge::operation(&root);
        if files.is_empty() && operation == merge::Operation::Other {
            self.editor.show_message("No conflicts".to_string());
            return;
        }
        self.open_popup(Popup::Conflicts(Conflicts::read(&root, files, operation)));
    }

    /// The merge or rebase undone, once that was confirmed.
    pub(super) fn abort_operation(&mut self) {
        if self.says_busy() {
            return;
        }
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match merge::abort(&root) {
            Ok(()) => {
                self.close_popup();
                self.editor.reload_changed_files();
                self.editor
                    .show_message("Aborted: back to before it started".to_string());
            }
            Err(error) => {
                self.editor.show_message(error);
                self.refresh_conflicts("");
            }
        }
    }

    /// The Conflicts dialog's letters: `y` / `t` accept a side, `m` merges, `a` asks to abort,
    /// `c` continues a rebase once nothing is left, `j` / `k` move.
    pub(super) fn conflicts_key(&mut self, key: char) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        let Some(Popup::Conflicts(conflicts)) = &mut self.popup else {
            return;
        };
        if let 'j' | 'k' = key {
            conflicts.move_by(if key == 'j' { 1 } else { -1 });
            return;
        }
        if matches!(key, 'y' | 't' | 'c') && self.says_busy() {
            return;
        }
        let Some(Popup::Conflicts(conflicts)) = &mut self.popup else {
            return;
        };
        let file = conflicts.selected_file().map(Path::to_path_buf);
        let result = match (key, file) {
            ('y' | 't', Some(file)) => merge::accept(&root, &file, key == 'y'),
            ('m', Some(file)) => {
                self.open_merge(&file);
                return;
            }
            ('a', _) => {
                conflicts.is_aborting = conflicts.operation != merge::Operation::Other;
                return;
            }
            ('c', None)
                if conflicts.operation == merge::Operation::Rebase
                    && conflicts.files().is_empty() =>
            {
                let result = merge::continue_rebase(&root);
                // the next commit's conflicts are another list
                let files = git::conflicted_files(&root);
                if !files.is_empty() {
                    *conflicts = Conflicts::read(&root, files, conflicts.operation);
                }
                result
            }
            _ => return,
        };
        if let Err(error) = result {
            // a rebase that stops at the next commit's conflicts just shows them
            if key != 'c' || git::conflicted_files(&root).is_empty() {
                self.editor.show_message(error);
            }
        }
        self.refresh_conflicts(if key == 't' { "theirs" } else { "yours" });
    }

    /// After a file was resolved, `how` it was: the files left; with none, how to finish: a merge
    /// goes on to the Commit dialog, its message ready.
    fn refresh_conflicts(&mut self, how: &'static str) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        self.editor.reload_changed_files();
        let files = git::conflicted_files(&root);
        let operation = merge::operation(&root);
        let is_done = files.is_empty() && operation != merge::Operation::Rebase;
        if let Some(Popup::Conflicts(conflicts)) = &mut self.popup {
            conflicts.refresh(files, operation, how);
        }
        if !is_done {
            return;
        }
        self.close_popup();
        match operation {
            merge::Operation::Merge => {
                if let Some(message) = merge::merge_message(&root) {
                    self.commit.suggest_message(message);
                }
                self.editor.show_message(
                    "All conflicts are resolved: commit to finish the merge".to_string(),
                );
                self.toggle_commit();
            }
            merge::Operation::CherryPick => {
                let message = match merge::continue_pick(&root) {
                    Ok(()) => "All conflicts are resolved: the commit is picked".to_string(),
                    Err(error) => format!("Cherry-pick: {error}"),
                };
                self.reload_git_panel();
                self.editor.show_message(message);
            }
            merge::Operation::Revert => {
                // a revert yked applied is not committed by git: the Commit window does it
                if let Some(message) = history::finish_revert(&root) {
                    self.commit.suggest_message(message);
                }
                self.editor.show_message(
                    "All conflicts are resolved: commit to finish the revert".to_string(),
                );
                self.toggle_commit();
            }
            _ => {
                self.editor
                    .show_message("All conflicts are resolved".to_string());
            }
        }
    }

    /// The merge window for `file`, over the Conflicts dialog.
    pub(super) fn open_merge(&mut self, file: &Path) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match merge::versions(&root, file) {
            Ok(versions) => {
                let title = relative_name(&root, file);
                self.merge_view = Some(MergeView::new(file, title, merge::sides(&root), &versions));
                self.focus = Focus::Merge;
            }
            Err(reason) => self.editor.show_message(format!("Merge: {reason}")),
        }
    }

    pub(super) fn merge_action(&mut self, action: MergeAction) {
        let Some(view) = &mut self.merge_view else {
            return;
        };
        match action {
            // leaving is asked about: <CR> leaves, anything else stays
            _ if view.is_leaving => {
                view.is_leaving = false;
                if action == MergeAction::Confirm {
                    self.merge_view = None;
                    self.focus = Focus::Popup;
                }
            }
            MergeAction::Take { yours } => view.take(yours),
            MergeAction::Choose(resolution) => view.choose(resolution),
            MergeAction::Undo => view.undo(),
            MergeAction::Side { right } => view.sideways.scroll(right),
            MergeAction::Change { forward } => {
                view.jump(forward);
            }
            MergeAction::HalfPage { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                view.scroll_by(if down { half_page } else { -half_page });
            }
            MergeAction::ToEnd { bottom } => view.scroll_to_end(bottom),
            MergeAction::Close if view.has_choices() => view.is_leaving = true,
            MergeAction::Close => {
                self.merge_view = None;
                self.focus = Focus::Popup;
            }
            MergeAction::Save | MergeAction::Confirm => self.save_merge(),
        }
    }

    /// The merged text becomes the file's, once every conflict in it has an answer.
    fn save_merge(&mut self) {
        if self.says_busy() {
            return;
        }
        let (Some(root), Some(view)) =
            (self.git_root().map(Path::to_path_buf), &mut self.merge_view)
        else {
            return;
        };
        let left = view.unresolved_count();
        if left > 0 {
            view.show_unresolved();
            let left = counted(left, "conflict");
            let message = format!("{left} left: y yours, t theirs, b both or x neither");
            self.editor.show_message(message);
            return;
        }
        let (path, text) = (view.path.clone(), view.result_text());
        let result = merge::is_still(&root, &path, &view.conflict)
            .and_then(|()| merge::resolve(&root, &path, &text));
        match result {
            Ok(()) => {
                self.merge_view = None;
                self.focus = Focus::Popup;
                self.editor
                    .show_message(format!("Resolved {}", relative_name(&root, &path)));
                self.refresh_conflicts("merged");
            }
            Err(error) => self.editor.show_message(format!("Merge: {error}")),
        }
    }
}
