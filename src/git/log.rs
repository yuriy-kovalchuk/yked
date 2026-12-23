//! The history, as the Log tab shows it: the commits of every branch (or of one
//! file), a commit's changed files, and a file's text before and after a commit.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::branch::short_age;
use super::diff::parse_numstat;
use super::{Change, FileStatus, run};

/// How many commits the Log reads at a time; more are read as the selection nears the end.
pub const PAGE: usize = 10_000;
/// Between a commit's fields in git's output.
const FIELD: char = '\u{1f}';

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    /// The first one is the commit it was made on; more for a merge.
    pub parents: Vec<String>,
    pub author: String,
    /// When it was made, in local time.
    pub date: String,
    /// How long ago that was: `3 days ago`.
    pub age: String,
    /// The branches and tags pointing at it.
    pub refs: Vec<String>,
    pub subject: String,
}

impl Commit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(8)]
    }
}

/// Every branch's commits (local, remote and tags), children before parents; with `branch`,
/// only that branch's; with `path`, only the commits that changed that file, on the current
/// branch (or on `branch`).
pub fn log(
    root: &Path,
    path: Option<&Path>,
    branch: Option<&str>,
    limit: usize,
) -> io::Result<Vec<Commit>> {
    let max_count = format!("--max-count={limit}");
    let branch = branch.map(super::revision).transpose()?;
    let format = format!("--format=%H{FIELD}%P{FIELD}%an{FIELD}%ad{FIELD}%ar{FIELD}%D{FIELD}%s");
    let mut args = vec![
        "log",
        "-z",
        "--topo-order",
        // with a path, the parents are those of the commits shown, so the graph joins up
        "--parents",
        &max_count,
        "--date=format-local:%Y-%m-%d %H:%M",
        &format,
        branch.unwrap_or("HEAD"),
    ];
    let relative;
    match path {
        Some(path) => {
            relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
            args.extend(["--", &relative]);
        }
        None if branch.is_none() => args.extend(["--branches", "--remotes", "--tags"]),
        None => {}
    }
    let output = run(root, &args)?;
    Ok(String::from_utf8_lossy(&output)
        .split('\0')
        .filter_map(parse_commit)
        .collect())
}

fn parse_commit(record: &str) -> Option<Commit> {
    let mut fields = record.trim_start_matches('\n').split(FIELD);
    let mut next = || fields.next().map(str::to_string);
    let hash = next()?;
    let parents = next()?.split_whitespace().map(str::to_string).collect();
    let (author, date, age) = (next()?, next()?, next()?);
    let (refs, subject) = (next()?, next()?);
    let refs = refs
        .split(", ")
        .filter(|name| !name.is_empty() && !name.ends_with("/HEAD"))
        .map(|name| name.strip_prefix("HEAD -> ").unwrap_or(name).to_string())
        .collect();
    Some(Commit {
        hash,
        parents,
        author,
        date,
        age: short_age(&age),
        refs,
        subject,
    })
}

/// The whole message of commit `hash`.
pub fn message(root: &Path, hash: &str) -> io::Result<String> {
    let output = run(root, &["show", "-s", "--format=%B", hash])?;
    Ok(String::from_utf8_lossy(&output).trim_end().to_string())
}

/// The files `commit` changed, against its first parent (a merge: what it brought in).
pub fn changed_files(root: &Path, commit: &Commit) -> io::Result<Vec<Change>> {
    let mut args = vec![
        "diff-tree",
        "-r",
        "-z",
        "-M",
        "--name-status",
        "--no-commit-id",
    ];
    match commit.parents.first() {
        Some(parent) => args.push(parent),
        None => args.push("--root"),
    }
    args.push(&commit.hash);
    let output = run(root, &args)?;
    let mut fields = output
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty());
    let mut changes = Vec::new();
    let full = |field: &[u8]| root.join(OsStr::from_bytes(field));
    while let (Some(code), Some(path)) = (fields.next(), fields.next()) {
        let change = match code[0] {
            b'R' => Change {
                old_path: Some(full(path)),
                path: full(fields.next().unwrap_or(path)),
                status: FileStatus::Renamed,
            },
            kind => {
                // a copy is a new file, from where it was copied
                let path = if kind == b'C' {
                    fields.next().unwrap_or(path)
                } else {
                    path
                };
                let status = match kind {
                    b'A' | b'C' => FileStatus::Added,
                    b'D' => FileStatus::Deleted,
                    _ => FileStatus::Modified,
                };
                Change {
                    path: full(path),
                    old_path: None,
                    status,
                }
            }
        };
        changes.push(change);
    }
    Ok(changes)
}

/// The lines each file `commit` changed adds and removes, against its first parent; a binary
/// file has no count.
pub fn line_counts(root: &Path, commit: &Commit) -> io::Result<HashMap<PathBuf, (usize, usize)>> {
    let from = commit.parents.first().map_or("--root", String::as_str);
    let options = ["diff-tree", "-r", "-z", "-M", "--numstat", "--no-commit-id"];
    let mut args = options.to_vec();
    args.extend([from, &commit.hash]);
    Ok(parse_numstat(root, &run(root, &args)?))
}

/// A file `commit` changed: its text before (in the first parent) and after.
pub fn file_texts(
    root: &Path,
    commit: &Commit,
    change: &Change,
) -> Result<(String, String), String> {
    let show = |revision: &str, path: &Path| {
        let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
        run(root, &["show", &format!("{revision}:{relative}")]).map_err(|error| error.to_string())
    };
    let base = match (commit.parents.first(), change.status) {
        (None, _) | (_, FileStatus::Added) => Vec::new(),
        (Some(parent), _) => show(parent, change.old_path.as_ref().unwrap_or(&change.path))?,
    };
    let current = match change.status {
        FileStatus::Deleted => Vec::new(),
        _ => show(&commit.hash, &change.path)?,
    };
    match (String::from_utf8(base), String::from_utf8(current)) {
        (Ok(base), Ok(current)) => Ok((base, current)),
        _ => Err("Binary file: no text to compare".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::branch;
    use crate::testing::{commit_all, git_repository};

    #[test]
    fn a_branch_named_like_an_option_writes_no_file() {
        let dir = git_repository("log-option", &[("a.txt", "1\n")]);
        let written = dir.join("written.log");
        let name = format!("--output={}", written.display());
        crate::git::run(&dir, &["update-ref", &format!("refs/heads/{name}"), "HEAD"]).unwrap();
        assert!(log(&dir, None, Some(&name), PAGE).is_err());
        assert!(!written.exists(), "git wrote the file");
    }

    #[test]
    fn the_log_lists_every_branch_with_parents_refs_and_files() {
        let dir = git_repository("log", &[("a.txt", "1\n"), ("b.txt", "b\n")]);
        branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("b.txt"), "B\n").unwrap();
        commit_all(&dir, "on other");
        run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "on main");

        let commits = log(&dir, None, None, PAGE).unwrap();
        let subjects: Vec<&str> = commits.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(subjects.len(), 3, "{subjects:?}");
        assert_eq!(subjects[2], "start", "parents come after their children");
        let main = commits.iter().find(|c| c.subject == "on main").unwrap();
        assert_eq!(main.refs, ["main"]);
        assert_eq!(main.parents, [commits[2].hash.clone()]);
        assert_eq!(main.author, "t");

        let files = changed_files(&dir, main).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(
            (files[0].path.clone(), files[0].status),
            (dir.join("a.txt"), FileStatus::Modified)
        );
        assert_eq!(
            file_texts(&dir, main, &files[0]).unwrap(),
            ("1\n".to_string(), "2\n".to_string())
        );
        assert_eq!(line_counts(&dir, main).unwrap()[&files[0].path], (1, 1));
        let start = &commits[2];
        assert_eq!(line_counts(&dir, start).unwrap().len(), 2);
        assert_eq!(
            changed_files(&dir, start).unwrap().len(),
            2,
            "the root commit"
        );
        assert_eq!(message(&dir, &start.hash).unwrap(), "start");

        let history = log(&dir, Some(&dir.join("b.txt")), None, PAGE).unwrap();
        let subjects: Vec<&str> = history.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(
            subjects,
            ["start"],
            "only main's commits that changed b.txt"
        );
    }
}
