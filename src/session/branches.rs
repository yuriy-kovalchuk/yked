//! The Git Branches popup, and carrying out what it asks for.

use std::path::Path;

use super::Session;
use crate::branches::{Branches, Request, Row};
use crate::git::branch::{self, BranchError};
use crate::git::remote::Operation;
use crate::git::{self, history, remotes, tag};
use crate::git_panel::{GitPanel, Pane};
use crate::popup::Popup;

impl Session {
    /// `<Space>gb`: the Git Branches popup.
    pub(super) fn open_branches(&mut self) {
        self.open_branches_as(|branches| branches);
    }

    /// The Branches popup, as `shape` makes it: to pick a branch for something, say.
    pub(super) fn open_branches_as(&mut self, shape: impl FnOnce(Branches) -> Branches) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Branches: not in a git repository".to_string());
            return;
        };
        match branch_popup(&root) {
            Ok(popup) => {
                let mut popup = shape(popup);
                popup.compare_in_background(&root);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `n` in the Git panel: the name of a new branch, tag or remote, as the group the selection
    /// is in; from a commit, of a branch starting there.
    pub(super) fn name_new_ref(&mut self) {
        let (Some(root), Some(panel)) = (self.git_root(), &self.git_panel) else {
            return;
        };
        let from = panel
            .selected_commit()
            .filter(|_| panel.pane != Pane::Branches);
        let from = from.map(|commit| commit.short_hash().to_string());
        let row = match panel.branches.selected_row() {
            Some(Row::Tag(_) | Row::NewTag) => Row::NewTag,
            Some(Row::Remote(_) | Row::AddRemote) => Row::AddRemote,
            _ => Row::NewBranch,
        };
        match branch_popup(root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                match from {
                    Some(from) => popup.name_branch(&from),
                    None => drop(popup.open_row(row)),
                }
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `<Space>` on a branch, tag or remote in the Git panel: its actions in the Git Branches
    /// popup.
    pub(super) fn open_branch_actions(&mut self) {
        let (Some(root), Some(row)) = (
            self.git_root(),
            self.git_panel
                .as_ref()
                .and_then(|panel| panel.branches.selected_row()),
        ) else {
            return;
        };
        match branch_popup(root) {
            Ok(mut popup) => {
                // the panel's list may be filtered: find the same line by what it is
                popup.opened_over_a_list();
                let row = self
                    .git_panel
                    .as_ref()
                    .and_then(|panel| popup.same_row(&panel.branches, row));
                let Some(row) = row else {
                    self.reload_git_panel();
                    self.editor
                        .show_message("Branches: it is not there any more".to_string());
                    return;
                };
                let request = popup.open_row(row);
                self.open_popup(Popup::Branches(Box::new(popup)));
                if let Some(request) = request {
                    self.run_branch_request(request);
                }
            }
            Err(error) => self.editor.show_message(format!("Branches: {error}")),
        }
    }

    /// `P` in the Git panel: Force Push, asked about first: what the others put on the remote
    /// while we weren't looking goes.
    pub(super) fn ask_force_push(&mut self) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Force Push: not in a git repository".to_string());
            return;
        };
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                popup.confirm(
                    "Force Push overwrites the remote: its new commits go. Do it?".to_string(),
                    Request::Remote(Operation::ForcePush),
                );
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Force Push: {error}")),
        }
    }

    /// `<Space>` on a commit in the Git panel, or a double click on it: its actions in the
    /// Branches popup.
    pub(super) fn open_commit_actions(&mut self) {
        let (Some(root), Some(commit)) = (
            self.git_root().map(Path::to_path_buf),
            self.git_panel.as_ref().and_then(GitPanel::selected_commit),
        ) else {
            return;
        };
        let (hash, subject) = (commit.hash.clone(), commit.subject.clone());
        // only the branch's last commit can be taken off it, and the log may be out of date
        let is_head = git::head(&root).is_ok_and(|head| head == hash);
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.open_commit(&hash, &subject, is_head);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Commit: {error}")),
        }
    }

    /// `t` in the Git panel's Log: the Branches popup, straight to typing a tag's name for
    /// the commit under its cursor.
    pub(super) fn tag_commit(&mut self) {
        let Some(commit) = self.git_panel.as_ref().and_then(GitPanel::selected_commit) else {
            return;
        };
        let at = commit.short_hash().to_string();
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        match branch_popup(&root) {
            Ok(mut popup) => {
                popup.opened_over_a_list();
                popup.name_tag(&at);
                self.open_popup(Popup::Branches(Box::new(popup)));
            }
            Err(error) => self.editor.show_message(format!("Tag: {error}")),
        }
    }

    /// Carries out what the Git Branches popup asks; where git refuses with a way out
    /// (local changes, an unmerged branch), the popup asks about it.
    pub(super) fn run_branch_request(&mut self, request: Request) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        if let Request::Remote(operation) = request {
            self.close_popup();
            self.start_remote(operation);
            return;
        }
        if self.start_remote_task(&root, &request) {
            return;
        }
        // what runs in the background works on the branch it began with
        if self.says_busy() {
            return;
        }
        // git works on files, so unsaved edits are saved first
        self.editor.save_all();
        let result = match &request {
            Request::Checkout(target) => branch::checkout(&root, target),
            Request::SmartCheckout(target) => branch::smart_checkout(&root, target),
            Request::NewBranch { name, from } => branch::new_branch(&root, name, from),
            Request::Rename { from, to } => branch::rename(&root, from, to),
            Request::Delete { name, force } => branch::delete(&root, name, *force),
            Request::Merge(name) => branch::merge(&root, name),
            Request::Rebase(name) => branch::rebase(&root, name),
            Request::NewTag { name, at } => {
                tag::create(&root, name, at).map_err(BranchError::Failed)
            }
            Request::DeleteTag { name } => tag::delete(&root, name).map_err(BranchError::Failed),
            Request::CheckoutTag { name } => {
                tag::checkout(&root, name).map_err(BranchError::Failed)
            }
            Request::AddRemote { name, url } => {
                remotes::add(&root, name, url).map_err(BranchError::Failed)
            }
            Request::RemoveRemote { name } => {
                remotes::remove(&root, name).map_err(BranchError::Failed)
            }
            Request::UndoCommit { hash } => history::undo_last(&root, hash),
            Request::RevertCommit { hash } => history::revert(&root, hash),
            Request::CherryPickCommit { hash } => history::cherry_pick(&root, hash),
            Request::SetRemoteUrl { name, url } => {
                remotes::set_url(&root, name, url).map_err(BranchError::Failed)
            }
            Request::Remote(_)
            | Request::PushTag { .. }
            | Request::FetchRemote { .. }
            | Request::PushRemote { .. }
            | Request::PruneRemote { .. }
            | Request::DeleteRemoteBranch { .. } => unreachable!("runs in the background"),
        };
        self.editor.reload_changed_files();
        self.reload_git_panel();
        let current = match &self.popup {
            Some(Popup::Branches(branches)) => branches.current().to_string(),
            _ => String::new(),
        };
        let is_revert = result.is_ok() && matches!(request, Request::RevertCommit { .. });
        let message = match (result, request) {
            (Err(BranchError::LocalChanges), Request::Checkout(target)) => {
                let question = format!(
                    "Local changes are in the way of '{}'. Smart Checkout: stash, check out, unstash?",
                    target.name
                );
                if let Some(Popup::Branches(branches)) = &mut self.popup {
                    branches.confirm(question, Request::SmartCheckout(target));
                }
                return;
            }
            (Err(BranchError::NotMerged), Request::Delete { name, .. }) => {
                let question = format!("'{name}' is not fully merged. Delete it anyway?");
                if let Some(Popup::Branches(branches)) = &mut self.popup {
                    branches.confirm(question, Request::Delete { name, force: true });
                }
                return;
            }
            (Err(BranchError::Conflicts), _) => {
                self.close_popup();
                self.open_conflicts();
                return;
            }
            (Err(error), _) => error.to_string(),
            (Ok(()), request) => done_message(&request, &current),
        };
        self.close_popup();
        if is_revert {
            // git applied the opposite without committing it: the Commit window records it
            if let Some(message) = history::finish_revert(&root) {
                self.commit.suggest_message(message);
            }
            self.toggle_commit();
        }
        self.editor.show_message(message);
    }
}

/// The Git Branches popup, listing `root`'s branches, tags and remotes.
fn branch_popup(root: &Path) -> Result<Branches, String> {
    Ok(Branches::new(
        branch::branches(root).map_err(|error| error.to_string())?,
        tag::tags(root)?,
        remotes::remotes(root)?,
    )
    .with_tabs())
}

/// What a branch request did, for the message line.
fn done_message(request: &Request, current: &str) -> String {
    match request {
        Request::Checkout(target) => format!("Checked out '{}'", target.name),
        Request::SmartCheckout(target) => {
            format!("Checked out '{}', local changes kept", target.name)
        }
        Request::NewBranch { name, .. } => format!("Created and checked out '{name}'"),
        Request::Rename { from, to } => format!("Renamed '{from}' to '{to}'"),
        Request::Delete { name, .. } => format!("Deleted branch '{name}'"),
        Request::Merge(name) => format!("Merged '{name}' into '{current}'"),
        Request::Rebase(name) => format!("Rebased '{current}' onto '{name}'"),
        Request::Remote(operation) => format!("{} started", operation.label()),
        Request::NewTag { name, at } if at == "HEAD" => {
            format!("Tagged the last commit '{name}'")
        }
        Request::NewTag { name, at } => format!("Tagged '{at}' '{name}'"),
        Request::DeleteTag { name } => format!("Deleted the tag '{name}'"),
        Request::CheckoutTag { name } => {
            format!("Looking at '{name}', no branch checked out")
        }
        Request::PushTag { name } => format!("Sending '{name}' started"),
        Request::AddRemote { name, url } => format!("Added the remote '{name}' ({url})"),
        Request::RemoveRemote { name } => format!("Removed the remote '{name}'"),
        Request::SetRemoteUrl { name, url } => {
            format!("'{name}' now points at {url}")
        }
        Request::FetchRemote { name } => format!("Fetching '{name}' started"),
        Request::PushRemote { name } => format!("Pushing to '{name}' started"),
        Request::PruneRemote { name } => format!("Pruning '{name}' started"),
        Request::DeleteRemoteBranch { remote, branch } => {
            format!("Taking '{branch}' off '{remote}' started")
        }
        Request::UndoCommit { hash } => format!(
            "Undone: '{}' is off the branch and its changes are here again",
            short(hash)
        ),
        Request::CherryPickCommit { hash } => {
            format!("Cherry-picked '{}' onto {current}", short(hash))
        }
        Request::RevertCommit { hash } => {
            format!(
                "Reverted '{}': its opposite is ready to commit",
                short(hash)
            )
        }
    }
}

/// `hash` as the message line shows it.
pub(super) fn short(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}
