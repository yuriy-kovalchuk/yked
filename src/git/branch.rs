//! Branches through the installed `git`: listing them, and the branch operations
//! (checkout, Smart Checkout, new, rename, delete, merge, rebase).

use std::collections::HashMap;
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
    /// Whether the remote branch it follows no longer exists.
    pub is_gone: bool,
    /// How long ago its last commit was made: `3 days ago`.
    pub age: String,
}

impl Branch {
    /// Its full name, which no tag or other branch shares.
    pub fn reference(&self) -> String {
        let kind = if self.is_remote { "remotes" } else { "heads" };
        format!("refs/{kind}/{}", self.name)
    }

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
        if let Some(files) = untracked_in_the_way(&message) {
            BranchError::Failed(format!("untracked files are in the way: {files}"))
        } else if message.contains("would be overwritten") {
            BranchError::LocalChanges
        } else if message.contains("not fully merged") {
            BranchError::NotMerged
        } else {
            BranchError::Failed(first_line(&message))
        }
    }
}

/// The untracked files git says it would overwrite, when they are all that is in the way:
/// stashing leaves them where they are, so it can't help.
fn untracked_in_the_way(message: &str) -> Option<String> {
    if message.contains("local changes") {
        return None;
    }
    let (_, files) = message.split_once("untracked working tree files would be overwritten")?;
    let files = files.lines().filter_map(|line| line.strip_prefix('\t'));
    Some(files.collect::<Vec<_>>().join(", "))
}

type Done = Result<(), BranchError>;

/// The local branches, the current one first, then the remote ones; of each, those worked on
/// last come first.
pub fn branches(root: &Path) -> Result<Vec<Branch>, BranchError> {
    let format = "%(refname)%00%(refname:short)%00%(upstream:short)%00%(upstream:track,nobracket)%00%(HEAD)%00%(committerdate:relative)";
    let output = run(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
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
            let [reference, name, upstream, track, head, age] = fields[..] else {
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
                is_gone: track == "gone",
                age: short_age(age),
            })
        })
        .collect();
    branches.sort_by_key(|branch| (branch.is_remote, !branch.is_current));
    Ok(branches)
}

/// `1 year, 2 months ago` as `1 year ago`: enough to tell branches apart.
pub(super) fn short_age(age: &str) -> String {
    match age.split_once(',') {
        Some((most, _)) => format!("{most} ago"),
        None => age.to_string(),
    }
}

/// How far every branch is from the one the others start from.
#[derive(Debug, Default)]
pub struct Comparison {
    /// That branch's full name.
    pub base: String,
    /// By full name: the commits only the branch has, and those only the base has.
    pub counts: HashMap<String, (usize, usize)>,
}

/// Compares every branch with the base: the remote's default branch, else `main` or `master`,
/// else the current one. Slow in a long history.
pub fn compare(root: &Path) -> Option<Comparison> {
    let text = |args: &[&str]| {
        let output = run(root, args).ok()?;
        Some(String::from_utf8_lossy(&output).trim().to_string())
    };
    let default = text(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]);
    let mut bases = Vec::new();
    if let Some(remote) = default {
        // the local copy first: it is what branches are merged into here
        bases.push(remote.replacen("refs/remotes/origin/", "refs/heads/", 1));
        bases.push(remote);
    }
    bases.extend(["refs/heads/main", "refs/heads/master"].map(str::to_string));
    bases.extend(text(&["symbolic-ref", "--quiet", "HEAD"]));
    let base = bases
        .into_iter()
        .find(|name| run(root, &["show-ref", "--verify", "--quiet", name]).is_ok())?;
    let counts = counts_at_once(root, &base).or_else(|| counts_one_by_one(root, &base))?;
    Some(Comparison { base, counts })
}

type Counts = HashMap<String, (usize, usize)>;

fn counts_at_once(root: &Path, base: &str) -> Option<Counts> {
    let format = format!("--format=%(refname)%00%(ahead-behind:{base})");
    let listed = run(
        root,
        &["for-each-ref", &format, "refs/heads", "refs/remotes"],
    )
    .ok()?;
    let listed = String::from_utf8_lossy(&listed);
    let counts = listed.lines().filter_map(|line| {
        let (name, counts) = line.split_once('\0')?;
        let (ahead, behind) = counts.split_once(' ')?;
        Some((
            name.to_string(),
            (ahead.parse().ok()?, behind.parse().ok()?),
        ))
    });
    Some(counts.collect())
}

/// The same for a git older than 2.41, which can't tell in one go.
fn counts_one_by_one(root: &Path, base: &str) -> Option<Counts> {
    let names = [
        "for-each-ref",
        "--format=%(refname)",
        "refs/heads",
        "refs/remotes",
    ];
    let names = run(root, &names).ok()?;
    let names = String::from_utf8_lossy(&names);
    let counts = names.lines().filter_map(|name| {
        let range = format!("{base}...{name}");
        let counts = run(root, &["rev-list", "--left-right", "--count", &range]).ok()?;
        let counts = String::from_utf8_lossy(&counts);
        let (behind, ahead) = counts.trim().split_once('\t')?;
        Some((
            name.to_string(),
            (ahead.parse().ok()?, behind.parse().ok()?),
        ))
    });
    Some(counts.collect())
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
    let is_stashed = super::stash(root, "yked: Smart Checkout").map_err(BranchError::from_git)?;
    let checked_out = checkout(root, branch);
    if !is_stashed {
        return checked_out;
    }
    if let Err(error) = checked_out {
        // the checkout failed after all: the changes go back where they were
        return Err(match run(root, &["stash", "pop"]) {
            Ok(_) => error,
            Err(_) => BranchError::Failed(format!(
                "{error} (your local changes are kept in the stash)"
            )),
        });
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
        assert_eq!(names(&dir)[0], ("other".into(), true));
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "1\n2\nmine\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("b.txt")).unwrap(),
            "other\n"
        );
    }

    #[test]
    fn smart_checkout_with_nothing_to_stash_leaves_an_older_stash_alone() {
        let dir = git_repository("smart-older-stash", &[("a.txt", "a\n")]);
        new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("new.txt"), "theirs\n").unwrap();
        run(&dir, &["add", "new.txt"]).unwrap();
        commit_all(&dir, "other's file");
        checkout(&dir, &local(&dir, "main")).unwrap();
        std::fs::write(dir.join("a.txt"), "put away long ago\n").unwrap();
        run(&dir, &["stash", "push", "-m", "older"]).unwrap();
        // no change git would stash: the file in the way is untracked
        std::fs::write(dir.join("new.txt"), "mine\n").unwrap();

        let other = local(&dir, "other");
        let in_the_way = BranchError::Failed("untracked files are in the way: new.txt".into());
        // Smart Checkout can't help with it, so it is not offered
        assert_eq!(checkout(&dir, &other), Err(in_the_way.clone()));
        assert_eq!(smart_checkout(&dir, &other), Err(in_the_way));
        let text = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(text("a.txt"), "a\n");
        assert_eq!(text("new.txt"), "mine\n");
        let stashes = run(&dir, &["stash", "list"]).unwrap();
        assert!(String::from_utf8_lossy(&stashes).contains("older"));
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
            is_gone: false,
            age: String::new(),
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
            is_gone: false,
            age: String::new(),
        };
        assert_eq!(local_name(&remote), "feature/x");
    }

    #[test]
    fn the_current_branch_comes_first_then_those_worked_on_last() {
        let dir = crate::testing::git_repository("branch-order", &[("a.txt", "a\n")]);
        for (name, date) in [
            ("old", "2001-01-01"),
            ("newer", "2020-01-01"),
            ("mid", "2010-01-01"),
        ] {
            run(&dir, &["checkout", "-q", "-b", name, "main"]).unwrap();
            let text = format!("{name}\n");
            std::fs::write(dir.join("a.txt"), text).unwrap();
            run(&dir, &["add", "a.txt"]).unwrap();
            let status = std::process::Command::new("git")
                .current_dir(dir.path())
                .env("GIT_COMMITTER_DATE", format!("{date}T12:00:00"))
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", name])
                .status();
            assert!(status.unwrap().success());
        }
        run(&dir, &["checkout", "-q", "old"]).unwrap();
        let listed = branches(&dir).unwrap();
        let names: Vec<&str> = listed.iter().map(|branch| branch.name.as_str()).collect();
        assert_eq!(names, ["old", "main", "newer", "mid"]);
        assert!(listed[0].age.ends_with("years ago"), "{}", listed[0].age);
        assert_eq!(short_age("1 year, 2 months ago"), "1 year ago");
        assert_eq!(short_age("3 days ago"), "3 days ago");
    }

    #[test]
    fn branches_are_compared_with_the_one_they_start_from() {
        let (dir, _) = crate::testing::git_repository_with_remote("branch-compare");
        new_branch(&dir, "work", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "work\n").unwrap();
        commit_all(&dir, "work");
        new_branch(&dir, "old", "main").unwrap();
        checkout(&dir, &local(&dir, "main")).unwrap();
        std::fs::write(dir.join("b.txt"), "main\n").unwrap();
        commit_all(&dir, "main moves on");

        let compared = compare(&dir).unwrap();
        assert_eq!(compared.base, "refs/heads/main");
        assert_eq!(compared.counts["refs/heads/work"], (1, 1));
        assert_eq!(compared.counts["refs/heads/old"], (0, 1), "merged");
        assert_eq!(compared.counts["refs/heads/main"], (0, 0));
        assert_eq!(compared.counts["refs/remotes/origin/main"], (0, 1));
        let slowly = counts_one_by_one(&dir, &compared.base).unwrap();
        for name in [
            "refs/heads/work",
            "refs/heads/old",
            "refs/remotes/origin/main",
        ] {
            assert_eq!(slowly[name], compared.counts[name], "{name}");
        }
    }

    #[test]
    fn a_branch_whose_remote_branch_was_deleted_says_so() {
        let (dir, _) = crate::testing::git_repository_with_remote("branch-gone");
        assert!(!local(&dir, "main").is_gone);
        run(&dir, &["update-ref", "-d", "refs/remotes/origin/main"]).unwrap();
        assert!(local(&dir, "main").is_gone);
    }
}
