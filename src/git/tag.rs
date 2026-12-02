//! Tags through the installed `git`: listing them, marking a commit, forgetting a mark, and
//! looking at one without a branch.

use std::path::Path;

use super::{revision, run};

/// A tag: its name and the commit it marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The commit, short. An annotated tag marks a tag object, so this is the commit inside it.
    pub commit: String,
}

type Done = Result<(), String>;

/// Every tag, by name.
pub fn tags(root: &Path) -> Result<Vec<Tag>, String> {
    let format = "--format=%(refname:short)%00%(objectname:short)%00%(*objectname:short)";
    let listed =
        run(root, &["for-each-ref", format, "refs/tags"]).map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\0').collect();
            let [name, object, peeled] = fields[..] else {
                return None;
            };
            let commit = if peeled.is_empty() { object } else { peeled };
            Some(Tag {
                name: name.to_string(),
                commit: commit.to_string(),
            })
        })
        .collect())
}

/// Marks `at` (a commit, or "HEAD") as `name`.
pub fn create(root: &Path, name: &str, at: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    let at = revision(at).map_err(|error| error.to_string())?;
    run(root, &["tag", name, at])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Forgets the tag `name`.
pub fn delete(root: &Path, name: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    run(root, &["tag", "-d", name])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Looks at the tagged commit without a branch: the way git puts you on one, HEAD detached.
pub fn checkout(root: &Path, name: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    run(root, &["checkout", "--quiet", name])
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit_all, git_repository};

    fn names(root: &Path) -> Vec<String> {
        tags(root)
            .unwrap()
            .into_iter()
            .map(|tag| tag.name)
            .collect()
    }

    #[test]
    fn tags_are_listed_with_the_commit_they_mark() {
        let dir = git_repository("tag-list", &[("a.txt", "1\n")]);
        let head = String::from_utf8(run(&dir, &["rev-parse", "--short", "HEAD"]).unwrap())
            .unwrap()
            .trim()
            .to_string();
        run(&dir, &["tag", "v1", "HEAD"]).unwrap();
        run(&dir, &["tag", "-a", "-m", "a note", "v2"]).unwrap();
        assert_eq!(names(&dir), ["v1", "v2"]);
        let listed = tags(&dir).unwrap();
        assert!(
            listed.iter().all(|tag| tag.commit == head),
            "both mark the last commit: {listed:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tag_starts_a_branch_at_the_commit_it_marks() {
        let dir = git_repository("tag-branch", &[("a.txt", "1\n")]);
        run(&dir, &["tag", "v1", "HEAD"]).unwrap();
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        run(&dir, &["commit", "-qam", "later"]).unwrap();
        crate::git::branch::new_branch(&dir, "from-v1", "v1").unwrap();
        let at = |name: &str| {
            String::from_utf8(run(&dir, &["rev-parse", name]).unwrap())
                .unwrap()
                .trim()
                .to_string()
        };
        assert_eq!(at("from-v1"), at("v1"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tag_marks_the_last_commit_and_can_be_forgotten_again() {
        let dir = git_repository("tag-make", &[("a.txt", "1\n")]);
        create(&dir, "v1.0", "HEAD").unwrap();
        assert_eq!(names(&dir), ["v1.0"]);
        // an old commit, by its hash
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "second");
        let first = run(&dir, &["rev-parse", "HEAD~1"]).unwrap();
        let first = String::from_utf8_lossy(&first).trim().to_string();
        create(&dir, "before", &first).unwrap();
        assert_eq!(names(&dir), ["before", "v1.0"]);
        delete(&dir, "v1.0").unwrap();
        assert_eq!(names(&dir), ["before"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checking_out_a_tag_detaches_head() {
        let dir = git_repository("tag-checkout", &[("a.txt", "1\n")]);
        create(&dir, "v1", "HEAD").unwrap();
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "second");
        checkout(&dir, "v1").unwrap();
        assert!(
            run(&dir, &["symbolic-ref", "-q", "HEAD"]).is_err(),
            "no branch is checked out any more"
        );
        let head = run(&dir, &["rev-parse", "HEAD"]).unwrap();
        let tagged = run(&dir, &["rev-parse", "v1^{}"]).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&head).trim(),
            String::from_utf8_lossy(&tagged).trim(),
            "HEAD is at the tagged commit"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tag_named_like_an_option_is_refused() {
        let dir = git_repository("tag-option", &[("a.txt", "1\n")]);
        let written = dir.join("written.log");
        assert!(create(&dir, &format!("--output={}", written.display()), "HEAD").is_err());
        assert!(delete(&dir, "--format=%H").is_err());
        assert!(!written.exists(), "git wrote the file");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
