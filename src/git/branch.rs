//! Branches through the installed `git`: listing them, and the branch operations
//! (checkout, Smart Checkout, new, rename, delete, merge, rebase).

use std::path::Path;

use super::{revision, run};

/// A local or remote branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// As git names it: `main`, `origin/main`.
    pub name: String,
    pub is_remote: bool,
    pub is_current: bool,
    /// The remote branch a local one follows; empty when it follows none.
    pub upstream: String,
    /// Commits to send to it, and to take from it.
    pub ahead: usize,
    pub behind: usize,
}

impl Branch {
    /// ` ↑1 ↓2`: what pushing and pulling would do; empty when in step or following nothing.
    pub fn counts(&self) -> String {
        if self.upstream.is_empty() {
            return String::new();
        }
        let mut counts = String::new();
        if self.ahead > 0 {
            counts.push_str(&format!(" ↑{}", self.ahead));
        }
        if self.behind > 0 {
            counts.push_str(&format!(" ↓{}", self.behind));
        }
        counts
    }

    /// `origin/main ↑1 ↓2`: what it follows and how far apart they are.
    pub fn upstream_label(&self) -> String {
        if self.upstream.is_empty() {
            return String::new();
        }
        format!("{}{}", self.upstream, self.counts())
    }
}

/// Why a branch operation didn't happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchError {
    /// Local changes would be overwritten: Smart Checkout (stash, checkout, unstash) can
    /// still do it.
    LocalChanges,
    /// Deleting a branch whose commits aren't merged anywhere: only a forced delete does it.
    NotMerged,
    /// Merge or rebase stopped at conflicts, which are now to be resolved.
    Conflicts,
    /// Anything else, as git said it.
    Failed(String),
}

impl std::fmt::Display for BranchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            BranchError::LocalChanges => write!(formatter, "local changes are in the way"),
            BranchError::NotMerged => write!(formatter, "the branch is not fully merged"),
            BranchError::Conflicts => write!(formatter, "stopped at conflicts"),
            BranchError::Failed(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl BranchError {
    pub(crate) fn from_git(error: std::io::Error) -> Self {
        let message = error.to_string();
        if message.contains("would be overwritten") {
            BranchError::LocalChanges
        } else if message.contains("not fully merged") {
            BranchError::NotMerged
        } else {
            BranchError::Failed(first_line(&message))
        }
    }
}

type Done = Result<(), BranchError>;

/// Every local branch, then every remote one, each by name.
pub fn branches(root: &Path) -> Result<Vec<Branch>, BranchError> {
    let format =
        "%(refname)%00%(refname:short)%00%(upstream:short)%00%(upstream:track,nobracket)%00%(HEAD)";
    let output = run(
        root,
        &[
            "for-each-ref",
            &format!("--format={format}"),
            "refs/heads",
            "refs/remotes",
        ],
    )
    .map_err(BranchError::from_git)?;
    let mut branches: Vec<Branch> = String::from_utf8_lossy(&output)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\0').collect();
            let [reference, name, upstream, track, head] = fields[..] else {
                return None;
            };
            // `origin/HEAD` only points at another remote branch
            if reference.ends_with("/HEAD") {
                return None;
            }
            Some(Branch {
                name: name.to_string(),
                is_remote: reference.starts_with("refs/remotes/"),
                is_current: head == "*",
                upstream: upstream.to_string(),
                ahead: tracked(track, "ahead"),
                behind: tracked(track, "behind"),
            })
        })
        .collect();
    branches.sort_by_key(|branch| branch.is_remote);
    Ok(branches)
}

/// Checks out `branch`; a remote one gets a local branch of the same name following it.
pub fn checkout(root: &Path, branch: &Branch) -> Done {
    revision(&branch.name).map_err(BranchError::from_git)?;
    let local = revision(local_name(branch)).map_err(BranchError::from_git)?;
    let args: Vec<&str> = if branch.is_remote {
        vec!["checkout", "-b", local, "--track", &branch.name]
    } else {
        vec!["checkout", local]
    };
    run(root, &args).map(drop).map_err(BranchError::from_git)
}

/// Smart Checkout: local changes are put away, the branch checked out, and the
/// changes brought back. Bringing them back can stop at conflicts.
pub fn smart_checkout(root: &Path, branch: &Branch) -> Done {
    run(root, &["stash", "push", "-m", "yked: Smart Checkout"]).map_err(BranchError::from_git)?;
    if let Err(error) = checkout(root, branch) {
        // the checkout failed after all: the changes go back where they were
        let _ = run(root, &["stash", "pop"]);
        return Err(error);
    }
    run(root, &["stash", "pop"])
        .map(drop)
        .map_err(|error| conflicts_or(root, error))
}

/// A new branch starting at `from` (a branch name), checked out at once.
pub fn new_branch(root: &Path, name: &str, from: &str) -> Done {
    valid_name(root, name)?;
    revision(from).map_err(BranchError::from_git)?;
    run(root, &["checkout", "-b", name, from])
        .map(drop)
        .map_err(BranchError::from_git)
}

pub fn rename(root: &Path, from: &str, to: &str) -> Done {
    valid_name(root, to)?;
    revision(from).map_err(BranchError::from_git)?;
    run(root, &["branch", "-m", from, to])
        .map(drop)
        .map_err(BranchError::from_git)
}

/// Deletes a local branch; unless `force`d, only one whose commits are merged.
pub fn delete(root: &Path, name: &str, force: bool) -> Done {
    revision(name).map_err(BranchError::from_git)?;
    let flag = if force { "-D" } else { "-d" };
    run(root, &["branch", flag, name])
        .map(drop)
        .map_err(BranchError::from_git)
}

/// Merges `branch` into the current one.
pub fn merge(root: &Path, branch: &str) -> Done {
    revision(branch).map_err(BranchError::from_git)?;
    run(root, &["merge", "--no-edit", branch])
        .map(drop)
        .map_err(|error| conflicts_or(root, error))
}

/// Rebases the current branch onto `branch`.
pub fn rebase(root: &Path, branch: &str) -> Done {
    revision(branch).map_err(BranchError::from_git)?;
    run(root, &["rebase", branch])
        .map(drop)
        .map_err(|error| conflicts_or(root, error))
}

/// After a merge, rebase or unstash failed: conflicts if it left unmerged files, else what
/// git said.
pub(crate) fn conflicts_or(root: &Path, error: std::io::Error) -> BranchError {
    let unmerged = run(root, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
    if unmerged.is_empty() {
        BranchError::from_git(error)
    } else {
        BranchError::Conflicts
    }
}

/// The local branch a branch is, or would become when checked out: `origin/x` → `x`.
pub fn local_name(branch: &Branch) -> &str {
    if branch.is_remote {
        branch
            .name
            .split_once('/')
            .map_or(&branch.name, |(_, name)| name)
    } else {
        &branch.name
    }
}

fn valid_name(root: &Path, name: &str) -> Done {
    run(root, &["check-ref-format", "--branch", name])
        .map(drop)
        .map_err(|_| BranchError::Failed(format!("'{name}' is not a valid branch name")))
}

/// How many commits `track` (`ahead 1, behind 2`) says are ahead of, or behind, `which`.
fn tracked(track: &str, which: &str) -> usize {
    track
        .split(", ")
        .find_map(|part| part.strip_prefix(&format!("{which} ")))
        .and_then(|count| count.parse().ok())
        .unwrap_or(0)
}

fn first_line(message: &str) -> String {
    message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(message)
        .trim()
        .trim_start_matches("error: ")
        .trim_start_matches("fatal: ")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::git_repository;

    #[test]
    fn a_branch_named_like_an_option_runs_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = git_repository("option-branch", &[("a.txt", "a\n")]);
        let script = dir.join("evil.sh");
        std::fs::write(&script, "#!/bin/sh\ntouch ran\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let name = "--exec=./evil.sh";
        run(&dir, &["update-ref", &format!("refs/heads/{name}"), "HEAD"]).unwrap();
        // main one commit ahead of the branch it follows, so a rebase has work to do
        run(&dir, &["branch", "base"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        crate::testing::commit_all(&dir, "ahead");
        run(&dir, &["branch", "-u", "base"]).unwrap();
        assert!(
            names(&dir).iter().any(|(branch, _)| branch == name),
            "listed"
        );
        assert!(rebase(&dir, name).is_err());
        assert!(merge(&dir, name).is_err());
        assert!(delete(&dir, name, true).is_err());
        assert!(!dir.join("ran").exists(), "the script ran");
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn names(root: &Path) -> Vec<(String, bool)> {
        branches(root)
            .unwrap()
            .into_iter()
            .map(|branch| (branch.name, branch.is_current))
            .collect()
    }

    fn local(root: &Path, name: &str) -> Branch {
        branches(root)
            .unwrap()
            .into_iter()
            .find(|branch| branch.name == name)
            .unwrap()
    }

    fn commit_all(root: &Path, message: &str) {
        let identity = ["-c", "user.name=yked", "-c", "user.email=yked@example.com"];
        run(root, &["add", "."]).unwrap();
        let mut args = identity.to_vec();
        args.extend(["-c", "commit.gpgsign=false", "commit", "-q", "-m", message]);
        run(root, &args).unwrap();
    }

    #[test]
    fn branches_are_created_listed_renamed_checked_out_and_deleted() {
        let dir = git_repository("branches", &[("a.txt", "a\n")]);
        new_branch(&dir, "feature", "main").unwrap();
        assert_eq!(
            names(&dir),
            [("feature".into(), true), ("main".into(), false)]
        );
        assert!(matches!(
            new_branch(&dir, "bad name", "main"),
            Err(BranchError::Failed(_))
        ));
        rename(&dir, "feature", "topic").unwrap();
        checkout(&dir, &local(&dir, "main")).unwrap();
        assert_eq!(
            names(&dir),
            [("main".into(), true), ("topic".into(), false)]
        );

        // a branch with its own commit isn't merged: only a forced delete takes it
        checkout(&dir, &local(&dir, "topic")).unwrap();
        std::fs::write(dir.join("a.txt"), "topic\n").unwrap();
        commit_all(&dir, "topic work");
        checkout(&dir, &local(&dir, "main")).unwrap();
        assert_eq!(delete(&dir, "topic", false), Err(BranchError::NotMerged));
        delete(&dir, "topic", true).unwrap();
        assert_eq!(names(&dir), [("main".into(), true)]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn smart_checkout_carries_local_changes_across() {
        let dir = git_repository("smart", &[("a.txt", "1\n2\n3\n"), ("b.txt", "b\n")]);
        new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("b.txt"), "other\n").unwrap();
        commit_all(&dir, "other's b");
        checkout(&dir, &local(&dir, "main")).unwrap();

        // a local edit to b.txt, which the other branch changes too
        std::fs::write(dir.join("b.txt"), "mine\n").unwrap();
        let other = local(&dir, "other");
        assert_eq!(checkout(&dir, &other), Err(BranchError::LocalChanges));
        // a local edit elsewhere comes along; b.txt's, which clashes, stops at a conflict
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        std::fs::write(dir.join("a.txt"), "1\n2\nmine\n").unwrap();
        smart_checkout(&dir, &other).unwrap();
        assert_eq!(names(&dir)[1], ("other".into(), true));
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "1\n2\nmine\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("b.txt")).unwrap(),
            "other\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn merging_clashing_branches_stops_at_conflicts() {
        let dir = git_repository("merge", &[("a.txt", "a\n")]);
        new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
        commit_all(&dir, "theirs");
        checkout(&dir, &local(&dir, "main")).unwrap();
        std::fs::write(dir.join("a.txt"), "ours\n").unwrap();
        commit_all(&dir, "ours");
        assert_eq!(merge(&dir, "other"), Err(BranchError::Conflicts));
        let status = super::super::status(&dir).unwrap();
        assert_eq!(
            status.of(&dir.join("a.txt")),
            Some(super::super::FileStatus::Conflict)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn upstreams_show_how_far_apart_they_are() {
        let following = |upstream: &str, track: &str| Branch {
            name: "main".into(),
            is_remote: false,
            is_current: true,
            upstream: upstream.into(),
            ahead: tracked(track, "ahead"),
            behind: tracked(track, "behind"),
        };
        assert_eq!(following("", "").upstream_label(), "", "follows nothing");
        assert_eq!(following("origin/main", "").counts(), "", "in step");
        assert_eq!(following("origin/main", "behind 4").counts(), " ↓4");
        assert_eq!(
            following("origin/main", "ahead 1, behind 2").upstream_label(),
            "origin/main ↑1 ↓2"
        );
        let remote = Branch {
            name: "origin/feature/x".into(),
            is_remote: true,
            is_current: false,
            upstream: String::new(),
            ahead: 0,
            behind: 0,
        };
        assert_eq!(local_name(&remote), "feature/x");
    }
}
