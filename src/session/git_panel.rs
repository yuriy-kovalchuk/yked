//! The Git panel.

use std::path::Path;

use super::popups::PREVIEW_SCROLL;
use super::{Focus, Session, relative_name};
use crate::action::GitAction;
use crate::branches::Row;
use crate::diff_view::{DiffView, Right};
use crate::git::{Status as GitStatus, log};
use crate::git_panel::{GitPanel, Pane};
use crate::popup::QueryInput;

impl Session {
    /// `<Space>gg`: the Git panel; `<Space>gf`: the current file's history in it.
    pub(super) fn open_git(&mut self, is_file_history: bool) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Git: not in a git repository".to_string());
            return;
        };
        let path = self
            .editor
            .buffer()
            .path()
            .and_then(|path| path.canonicalize().ok());
        if is_file_history && path.is_none() {
            self.editor
                .show_message("History: the file isn't saved yet".to_string());
            return;
        }
        let path = path.filter(|_| is_file_history);
        match GitPanel::open(&root, path.as_deref()) {
            Ok(mut panel) => {
                panel.read_at = self.head();
                self.git_panel = Some(panel);
                self.focus = Focus::Git;
            }
            Err(error) => self.editor.show_message(format!("Git: {error}")),
        }
    }

    /// The Git panel with commit `hash` selected.
    pub(super) fn show_commit(&mut self, hash: &str) {
        self.open_git(false);
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        if !panel.select_commit(hash) {
            let short = &hash[..hash.len().min(8)];
            self.editor
                .show_message(format!("Git: commit {short} isn't in the log"));
        }
    }

    /// The checked-out branch and commit and how far from its upstream, to tell when the log
    /// changed.
    pub(super) fn head(&self) -> String {
        self.git_status().map_or_else(String::new, |status| {
            let GitStatus {
                branch,
                commit,
                behind,
                ahead,
                ..
            } = status;
            format!("{branch} {commit} {behind} {ahead}")
        })
    }

    pub(super) fn reload_git_panel(&mut self) {
        let head = self.head();
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        panel.read_at = head;
        if let Err(error) = panel.reload() {
            self.editor.show_message(format!("Git: {error}"));
        }
    }

    /// The panel stays open under what it opened (a diff, the Commit dialog, a popup), and
    /// closes once the editor or the tree has focus again.
    pub(super) fn drop_git_panel_behind_editor(&mut self) {
        if matches!(self.focus, Focus::Editor | Focus::Project) {
            self.git_panel = None;
        }
    }

    pub(super) fn git_action(&mut self, action: GitAction) {
        let Some(panel) = &mut self.git_panel else {
            return;
        };
        let half_page = PREVIEW_SCROLL as isize;
        match action {
            GitAction::Move { down } => panel.move_by(if down { 1 } else { -1 }),
            GitAction::HalfPage { down } => {
                panel.move_by(if down { half_page } else { -half_page })
            }
            GitAction::ToEnd { bottom } => {
                panel.move_by(if bottom { isize::MAX } else { isize::MIN })
            }
            GitAction::NextPane => panel.next_pane(),
            GitAction::Filter => panel.start_filter(),
            GitAction::Fold { open } => panel.fold(open),
            GitAction::New => self.name_new_ref(),
            GitAction::Actions => match panel.pane {
                Pane::Branches => self.open_branch_actions(),
                Pane::Log | Pane::Files | Pane::Diff => self.open_commit_actions(),
            },
            GitAction::StopFilter { is_kept } => panel.stop_filter(is_kept),
            GitAction::Backspace => panel.backspace(),
            GitAction::MoveCursor { chars } => panel.move_cursor(chars),
            GitAction::TagCommit => self.tag_commit(),
            GitAction::ForcePush => self.ask_force_push(),
            GitAction::Back => {
                if !panel.back() {
                    self.focus = Focus::Editor;
                }
            }
            GitAction::Close => self.focus = Focus::Editor,
            GitAction::Open => match panel.pane {
                Pane::Branches => {
                    let row = panel.branches.selected_row();
                    if !matches!(row, Some(Row::Branch(_) | Row::Tag(_))) {
                        self.open_branch_actions();
                    } else if let Err(error) = panel.toggle_branch_filter() {
                        self.editor.show_message(format!("Git: {error}"));
                    }
                }
                Pane::Log => panel.focus(Pane::Files),
                Pane::Files if panel.selected_file().is_none() => match panel.selected_row() {
                    Some(_) => panel.toggle_folder(),
                    // the line that sums the files up: the whole message is beside it
                    None => panel.focus(Pane::Diff),
                },
                Pane::Files | Pane::Diff => self.open_commit_file_diff(),
            },
        }
    }

    /// `<CR>` on a file of a commit in the Git panel: what the commit changed in it.
    fn open_commit_file_diff(&mut self) {
        let (Some(root), Some(panel)) = (self.git_root(), &self.git_panel) else {
            return;
        };
        let (Some(commit), Some(change)) = (panel.selected_commit(), panel.selected_file()) else {
            return;
        };
        match log::file_texts(root, commit, change) {
            Ok((base, current)) => {
                let before = match commit.parents.first() {
                    Some(parent) => parent[..parent.len().min(8)].to_string(),
                    None => "(nothing before)".to_string(),
                };
                let title = relative_name(root, &change.path);
                let view = DiffView::new(&change.path, title, Right::Commit, &base, &current)
                    .with_titles(before, commit.short_hash().to_string());
                self.open_diff(view);
            }
            Err(reason) => self.editor.show_message(format!("Diff: {reason}")),
        }
    }
}
