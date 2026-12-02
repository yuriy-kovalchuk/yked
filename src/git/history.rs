//! Commits that are already made: taking the last one off its branch with its changes kept, and
//! doing the opposite of any commit with a new one.

use std::path::Path;

use super::branch::{BranchError, conflicts_or};
use super::{head, revision, run};

/// Takes the last commit off the current branch; its changes come back as uncommitted edits,
/// unstaged: what the commit added is unversioned again, what it changed is an unstaged edit.
/// `picked` is the commit the Log offered: when HEAD moved on, nothing is undone.
pub fn undo_last(root: &Path, picked: &str) -> Result<(), BranchError> {
    let head = head(root).map_err(BranchError::from_git)?;
    if head != picked {
        return Err(BranchError::Failed(format!(
            "'{picked}' is not the last commit of this branch any more"
        )));
    }
    // --mixed, not --soft: nothing of the undone commit is left staged in the index
    run(root, &["reset", "--mixed", "HEAD~1"])
        .map(drop)
        .map_err(|error| conflicts_or(root, error))
}

/// Applies the opposite of `picked` to the files without committing it, so the Commit window can
/// show the changes and be asked to record them. It may stop at conflicts, as a merge does.
pub fn revert(root: &Path, picked: &str) -> Result<(), BranchError> {
    revision(picked).map_err(BranchError::from_git)?;
    run(root, &["revert", "--no-commit", picked])
        .map(drop)
        .map_err(|error| conflicts_or(root, error))
}

/// Ends an applied revert without git committing it: git's own "Revert …" message, read before
/// git forgets the revert, and the changes stay uncommitted.
pub fn finish_revert(root: &Path) -> Option<String> {
    let message = super::merge::merge_message(root);
    run(root, &["revert", "--quit"]).ok()?;
    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::run;
    use crate::testing::{commit_all, git_repository};

    fn text_in(dir: &Path, name: &str) -> String {
        std::fs::read_to_string(dir.join(name)).unwrap()
    }

    fn subject(dir: &Path) -> String {
        let one = String::from_utf8(run(dir, &["log", "-1", "--format=%s"]).unwrap()).unwrap();
        one.trim().to_string()
    }

    #[test]
    fn undoing_a_commit_keeps_its_changes_as_uncommitted_ones() {
        let dir = git_repository("undo-commit", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        commit_all(&dir, "added a line");
        let hash = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let hash = hash.trim().to_string();

        undo_last(&dir, &hash).unwrap();

        assert_eq!(subject(&dir), "start", "the commit is off the branch");
        assert_eq!(
            text_in(&dir, "a.txt"),
            "1\n2\n",
            "its changes are still there"
        );
        let changes = String::from_utf8(run(&dir, &["status", "--porcelain"]).unwrap()).unwrap();
        assert!(changes.contains("a.txt"), "{changes}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_undone_commit_leaves_its_added_file_unversioned_and_its_edits_unstaged() {
        let dir = git_repository("undo-unstaged", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        run(&dir, &["add", "-A"]).unwrap();
        commit_all(&dir, "a new file and a line");
        let hash = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();

        undo_last(&dir, hash.trim()).unwrap();

        let changes = String::from_utf8(run(&dir, &["status", "--porcelain"]).unwrap()).unwrap();
        assert!(
            changes.contains("?? new.txt"),
            "the added file is unversioned again: {changes}"
        );
        assert!(
            changes.contains(" M a.txt"),
            "the changed file is an unstaged edit: {changes}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_last_commit_is_undone() {
        let dir = git_repository("undo-not-head", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        commit_all(&dir, "older");
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n").unwrap();
        commit_all(&dir, "newer");
        let older = String::from_utf8(run(&dir, &["rev-parse", "HEAD~1"]).unwrap()).unwrap();
        let older = older.trim().to_string();

        // the log read before a second commit would offer this one
        let reason = undo_last(&dir, &older).unwrap_err().to_string();
        assert!(reason.contains("not the last commit"), "{reason}");
        assert_eq!(subject(&dir), "newer", "nothing moved");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_commit_with_nothing_before_it_cannot_be_undone() {
        let dir = git_repository("undo-first", &[("a.txt", "1\n")]);
        let hash = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let reason = undo_last(&dir, hash.trim()).unwrap_err().to_string();
        assert!(reason.contains("HEAD~1"), "{reason}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reverting_an_older_commit_applies_the_opposite_without_committing() {
        let dir = git_repository("revert-commit", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        commit_all(&dir, "added a line");
        let added = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let added = added.trim().to_string();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        run(&dir, &["add", "b.txt"]).unwrap();
        commit_all(&dir, "and a file");

        revert(&dir, &added).unwrap();

        assert_eq!(subject(&dir), "and a file", "nothing was committed");
        assert_eq!(text_in(&dir, "a.txt"), "1\n", "its opposite is in the file");
        assert_eq!(text_in(&dir, "b.txt"), "b\n", "the later commit stays");
        let changes = String::from_utf8(run(&dir, &["status", "--porcelain"]).unwrap()).unwrap();
        assert!(
            changes.contains("a.txt"),
            "it is ready to commit: {changes}"
        );

        let message = finish_revert(&dir).unwrap();
        assert!(message.starts_with("Revert \"added a line\""), "{message}");
        assert!(
            run(&dir, &["rev-parse", "--verify", "REVERT_HEAD"]).is_err(),
            "git no longer thinks a revert is running"
        );
        assert_eq!(
            text_in(&dir, "a.txt"),
            "1\n",
            "the change is still there to commit"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_revert_that_clashes_with_later_work_stops_at_conflicts() {
        let dir = git_repository("revert-conflicts", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        commit_all(&dir, "added a line");
        let added = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let added = added.trim().to_string();
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n").unwrap();
        commit_all(&dir, "and another");

        assert_eq!(revert(&dir, &added).unwrap_err(), BranchError::Conflicts);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_commit_that_is_not_there_is_refused() {
        let dir = git_repository("revert-unknown", &[("a.txt", "1\n")]);
        let reason = revert(&dir, "-x").unwrap_err().to_string();
        assert!(reason.contains("starts with '-'"), "{reason}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
