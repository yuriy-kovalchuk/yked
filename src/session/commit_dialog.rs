//! The Commit dialog, and making the commit it describes.

use std::path::Path;
use std::sync::Arc;

use super::popups::PREVIEW_SCROLL;
use super::{Focus, Session, relative_name};
use crate::action::CommitAction;
use crate::commit::{self, Pane as CommitPane};
use crate::diff_view::{DiffView, Right};
use crate::file_dialog::FileDialog;
use crate::git::remote::{Operation, Outcome, Task};
use crate::git::{self, FileStatus, GitWatch};
use crate::input::{Key, Lookup};
use crate::popup::Popup;
use crate::vim::Mode;

impl Session {
    /// Whether a key typed in the Commit dialog's message is one of the dialog's own (`<Tab>`,
    /// Ctrl+C commit, ...) rather than one for the message box.
    pub(super) fn is_dialog_key(&self, key: Key) -> bool {
        let keymap = self.dispatcher.keymap();
        !self.commit.message_box().is_waiting()
            && matches!(
                keymap.lookup(Mode::CommitMessage, &[key]),
                Lookup::Matched(_)
            )
    }

    /// Shown and focused if it wasn't; hidden if it had focus; focused if it was only shown.
    /// `<Space>gc`: opens the Commit dialog over everything, or closes it.
    pub(super) fn toggle_commit(&mut self) {
        if self.is_commit_shown {
            self.close_commit();
            return;
        }
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Commit: not in a git repository".to_string());
            return;
        };
        // read now: the last status read can be from before a merge or checkout just done
        let fresh = git::status(&root).ok();
        let Some(status) = fresh
            .as_ref()
            .or(self.git.as_ref().and_then(GitWatch::status))
        else {
            return;
        };
        self.commit.update(&root, status);
        self.commit.refresh_preview(&root, true);
        self.commit.count_in_background();
        self.commit.focus(CommitPane::Files);
        self.is_commit_shown = true;
        self.focus_before_commit = self.focus;
        self.focus = Focus::Commit;
    }

    /// Closes the Commit dialog (keeping its ticks and message); focus goes back.
    pub(super) fn close_commit(&mut self) {
        self.is_commit_shown = false;
        self.focus = self.focus_before_commit;
    }

    pub(super) fn commit_action(&mut self, action: CommitAction) {
        self.carry_out_commit_action(action);
        self.refresh_commit_preview();
    }

    /// The Commit dialog's diff follows its selection.
    pub(super) fn refresh_commit_preview(&mut self) {
        if let Some(git) = self.git.as_ref().filter(|_| self.is_commit_shown) {
            self.commit.refresh_preview(git.root(), false);
        }
    }

    fn carry_out_commit_action(&mut self, action: CommitAction) {
        let panel = &mut self.commit;
        match action {
            CommitAction::Down => panel.move_in_pane(true),
            CommitAction::Up => panel.move_in_pane(false),
            CommitAction::Toggle => panel.toggle(),
            CommitAction::ToggleGroup => panel.toggle_group(),
            CommitAction::NextPane => panel.next_pane(),
            CommitAction::Focus(pane) => panel.focus(pane),
            CommitAction::ToggleByLine => panel.toggle_by_line(),
            CommitAction::Back => panel.back(),
            CommitAction::CloseOrUp => panel.close_or_up(),
            CommitAction::Open => {
                if panel.is_folder_selected() {
                    panel.toggle_folder();
                    return;
                }
                let Some(path) = panel.selected_change().map(|change| change.path.clone()) else {
                    return;
                };
                if path.is_file() {
                    self.editor.open_file(&path);
                    self.close_commit();
                    self.focus = Focus::Editor;
                }
            }
            CommitAction::ToggleAmend => {
                let root = self.git.as_ref().map(|git| git.root().to_path_buf());
                panel.toggle_amend(|| git::last_message(&root?));
            }
            CommitAction::RollBack => {
                let (Some(git), Some(change)) = (&self.git, panel.selected_change()) else {
                    return;
                };
                let refusal = match change.status {
                    FileStatus::Untracked => {
                        Some("Roll back: an unversioned file has no commit to go back to")
                    }
                    FileStatus::Conflict => Some("Roll back: resolve the conflicts first"),
                    _ => None,
                };
                match refusal {
                    Some(refusal) => self.editor.show_message(refusal.to_string()),
                    None => {
                        let dialog = FileDialog::roll_back(change, git.root());
                        self.open_popup(Popup::File(dialog));
                    }
                }
            }
            CommitAction::Commit => self.start_commit(false),
            CommitAction::CommitAndPush => self.start_commit(true),
            CommitAction::Close => self.close_commit(),
            CommitAction::ShowDiff => {
                if panel.is_folder_selected() {
                    panel.toggle_folder();
                    return;
                }
                let (Some(git), Some(change)) = (&self.git, panel.selected_change()) else {
                    return;
                };
                let root = git.root();
                match git::change_texts(root, change) {
                    Ok((base, current)) => {
                        let title = relative_name(root, &change.path);
                        let right = Right::WorkingTree;
                        let view = DiffView::new(&change.path, title, right, &base, &current);
                        self.open_diff(view);
                    }
                    Err(reason) => self.editor.show_message(format!("Diff: {reason}")),
                }
            }
            CommitAction::ScrollPreview { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                panel.scroll_preview(if down { half_page } else { -half_page });
            }
        }
    }

    /// Commits the ticked files in the background (a slow hook leaves the screen working);
    /// one git operation at a time.
    fn start_commit(&mut self, then_push: bool) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        if self.says_busy() {
            return;
        }
        if self.commit.has_no_message() {
            self.commit.focus(CommitPane::Message);
            let hint = "Type the commit message, then Ctrl+C commits";
            self.editor.show_message(hint.to_string());
            return;
        }
        let request = match self.commit.prepare(&root) {
            Ok(request) => Arc::new(request),
            Err(problem) => {
                self.editor.show_message(problem);
                return;
            }
        };
        let worker = Arc::clone(&request);
        self.remote = Some(Task::spawn("Commit", move |_| match worker.run() {
            Ok(summary) => Outcome::Done(summary),
            Err(problem) => Outcome::Failed(problem),
        }));
        self.committing = Some((request, then_push));
    }

    /// The commit ended: done, the dialog clears and closes (and the push starts, if one
    /// follows); failed, it keeps the ticks and message to try again.
    pub(super) fn finish_commit(
        &mut self,
        request: &commit::Request,
        is_done: bool,
        then_push: bool,
    ) {
        if !is_done {
            return;
        }
        self.commit.committed(request);
        if self.is_commit_shown && self.focus == Focus::Commit {
            self.close_commit();
        }
        if then_push {
            self.start_remote(Operation::Push);
        }
    }
}
