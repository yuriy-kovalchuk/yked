//! Git commands that run in the background: Update Project, Push, Fetch.

use std::path::Path;

use super::Session;
use crate::branches::Request;
use crate::find_in_files::FindInFiles;
use crate::git::remote::{self, Operation, Task};
use crate::git_panel::GitPanel;
use crate::popup::Popup;

impl Session {
    /// Whether work is running in the background (a text search), so the screen
    /// should be redrawn as results come in.
    /// What runs in the background and its latest progress, for the message line.
    pub fn progress(&self) -> Option<(&'static str, &str)> {
        let task = self.remote.as_ref()?;
        Some((task.label, &task.progress))
    }

    pub fn is_busy(&self) -> bool {
        // copied text is lit up for a moment, and the screen must be drawn when it goes out
        let is_reading = self.remote.is_some() || !self.annotations.reads.is_empty();
        if is_reading || self.editor.flash().is_some() {
            return true;
        }
        if self.is_commit_shown && self.commit.is_counting()
            || self.git_panel.as_ref().is_some_and(GitPanel::is_loading)
        {
            return true;
        }
        if let Some(Popup::Branches(branches)) = &self.popup {
            return branches.is_comparing();
        }
        if matches!(&self.popup, Some(Popup::Everywhere(it)) if it.files.is_listing()) {
            return true;
        }
        let find = self.popup.as_ref().and_then(Popup::text_search);
        find.is_some_and(FindInFiles::is_searching)
    }

    /// Waits for background work to finish (tests only; the app polls instead).
    #[cfg(test)]
    pub fn wait_for_background(&mut self) {
        use std::time::{Duration, Instant};
        let deadline = Instant::now() + Duration::from_secs(10);
        while (self.remote.is_some()
            || !self.annotations.reads.is_empty()
            || (self.is_commit_shown && self.commit.is_counting())
            || self.git_panel.as_ref().is_some_and(GitPanel::is_loading)
            || matches!(&self.popup, Some(Popup::Branches(it)) if it.is_comparing())
            || matches!(&self.popup, Some(Popup::Everywhere(it)) if it.files.is_listing()))
            && Instant::now() < deadline
        {
            self.tick();
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(git) = self.git.as_mut().filter(|git| git.status().is_none()) {
            git.wait();
        }
        if let Some(find) = self.popup.as_mut().and_then(Popup::text_search_mut) {
            find.wait();
        }
    }

    /// Whether a git operation is running; if so, the message line says which, as only one
    /// runs at a time.
    pub(super) fn says_busy(&mut self) -> bool {
        let Some(running) = &self.remote else {
            return false;
        };
        let message = format!("{} is still running", running.label);
        self.editor.show_message(message);
        true
    }

    /// Update Project, Push or Fetch, in the background; one at a time.
    pub(super) fn start_remote(&mut self, operation: Operation) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message(format!("{}: not in a git repository", operation.label()));
            return;
        };
        if self.says_busy() {
            return;
        }
        // git works on files, so unsaved edits are saved first
        if operation == Operation::Update {
            self.editor.save_all();
        }
        self.remote = Some(Task::start(&root, operation));
    }

    /// Fetch, Push, Prune or sending a tag to a remote, or taking a branch off one: in the
    /// background like Update Project, one operation at a time, with the popup stepping aside
    /// while it runs. True when `request` was one of those.
    pub(super) fn start_remote_task(&mut self, root: &Path, request: &Request) -> bool {
        if !matches!(
            request,
            Request::FetchRemote { .. }
                | Request::PushRemote { .. }
                | Request::PruneRemote { .. }
                | Request::PushTag { .. }
                | Request::DeleteRemoteBranch { .. }
        ) {
            return false;
        }
        if self.says_busy() {
            return true;
        }
        self.remote = Some(match request {
            Request::FetchRemote { name } => remote::fetch_remote(root, name),
            Request::PushRemote { name } => remote::push_remote(root, name),
            Request::PruneRemote { name } => remote::prune_remote(root, name),
            Request::PushTag { name } => remote::push_tag(root, name),
            Request::DeleteRemoteBranch {
                remote: name,
                branch: name_of_branch,
            } => remote::delete_remote_branch(root, name, name_of_branch),
            _ => unreachable!("asked above"),
        });
        // as with Update Project: the popup steps aside, the message line shows the progress
        self.close_popup();
        true
    }
}
