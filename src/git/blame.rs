//! Annotate with Git Blame: who last changed each line and when. Read
//! once per file at the last commit; lines edited since then follow through a line diff, so
//! typing never runs git.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use similar::{DiffOp, TextDiff};

use super::run;

/// The commit that last changed some lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameCommit {
    pub hash: String,
    pub author: String,
    /// The day it was made, where it was made: `2026-11-16`.
    pub date: String,
    pub summary: String,
}

impl BlameCommit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(8)]
    }
}

pub struct Blame {
    commits: Vec<BlameCommit>,
    /// For each line of the committed text, its commit (an index into `commits`).
    committed: Vec<usize>,
    /// The committed text, to follow edits.
    text: String,
    /// For each line of the text now, the committed line it still is; None once edited.
    origins: Vec<Option<usize>>,
    /// The buffer revision `origins` was worked out for.
    revision: Option<usize>,
}

impl Blame {
    /// `path` at the last commit.
    pub fn read(root: &Path, path: &Path) -> io::Result<Self> {
        let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
        let output = run(root, &["blame", "--porcelain", "HEAD", "--", &relative])?;
        Ok(parse(&String::from_utf8_lossy(&output)))
    }

    /// Follows the text now (at buffer `revision`); `text` is asked for only when it changed.
    pub fn follow(&mut self, revision: usize, text: impl FnOnce() -> String) {
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        self.origins = origins(&self.text, &text());
    }

    /// Who last changed `line` of the text now; None for a line not committed yet.
    pub fn line(&self, line: usize) -> Option<&BlameCommit> {
        let committed = (*self.origins.get(line)?)?;
        Some(&self.commits[self.committed[committed]])
    }
}

/// `git blame --porcelain`: a header per line (`hash old new [count]`), the commit's details
/// the first time it shows, then the line itself after a tab.
fn parse(output: &str) -> Blame {
    let mut commits: Vec<BlameCommit> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut committed = Vec::new();
    let mut text = String::new();
    let mut current = 0;
    let mut time = 0;
    for line in output.lines() {
        if let Some(content) = line.strip_prefix('\t') {
            committed.push(current);
            text.push_str(content);
            text.push('\n');
            continue;
        }
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if key.len() == 40 && key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            current = *known.entry(key.to_string()).or_insert_with(|| {
                commits.push(BlameCommit {
                    hash: key.to_string(),
                    author: String::new(),
                    date: String::new(),
                    summary: String::new(),
                });
                commits.len() - 1
            });
            continue;
        }
        let Some(commit) = commits.get_mut(current) else {
            continue;
        };
        match key {
            "author" => commit.author = value.to_string(),
            "author-time" => time = value.parse().unwrap_or(0),
            "author-tz" => commit.date = date(time, value),
            "summary" => commit.summary = value.to_string(),
            _ => {}
        }
    }
    let origins = (0..committed.len()).map(Some).collect();
    Blame {
        commits,
        committed,
        text,
        origins,
        revision: None,
    }
}

/// For each line of `current`, the line of `base` it still is, if unchanged.
fn origins(base: &str, current: &str) -> Vec<Option<usize>> {
    let diff = TextDiff::configure()
        .timeout(std::time::Duration::from_millis(100))
        .diff_lines(base, current);
    let mut origins = Vec::new();
    for op in diff.ops() {
        match *op {
            DiffOp::Equal { old_index, len, .. } => {
                origins.extend((old_index..old_index + len).map(Some));
            }
            DiffOp::Insert { new_len, .. } | DiffOp::Replace { new_len, .. } => {
                origins.extend(std::iter::repeat_n(None, new_len));
            }
            DiffOp::Delete { .. } => {}
        }
    }
    origins
}

/// The day of `seconds` since 1970 in time zone `zone` (`+0100`), as `YYYY-MM-DD`.
fn date(seconds: i64, zone: &str) -> String {
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let digits = zone.trim_start_matches(['+', '-']);
    let hours: i64 = digits.get(..2).and_then(|h| h.parse().ok()).unwrap_or(0);
    let minutes: i64 = digits.get(2..4).and_then(|m| m.parse().ok()).unwrap_or(0);
    let local = seconds + sign * (hours * 3600 + minutes * 60);
    // days to a civil date (Howard Hinnant's algorithm)
    let days = local.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit_all, git_repository};

    #[test]
    fn dates_are_the_authors_day() {
        assert_eq!(date(0, "+0000"), "1970-01-01");
        // 2024-02-29 23:30 UTC is already March 1st an hour east
        assert_eq!(date(1_709_249_400, "+0000"), "2024-02-29");
        assert_eq!(date(1_709_249_400, "+0100"), "2024-03-01");
        assert_eq!(date(1_709_249_400, "-0800"), "2024-02-29");
    }

    #[test]
    fn each_line_has_its_commit_and_edited_lines_have_none() {
        let dir = git_repository("blame", &[("a.txt", "one\ntwo\n")]);
        std::fs::write(dir.join("a.txt"), "one\nTWO\nthree\n").unwrap();
        commit_all(&dir, "change two");

        let mut blame = Blame::read(&dir, &dir.join("a.txt")).unwrap();
        let summary = |blame: &Blame, line| blame.line(line).map(|c| c.summary.clone());
        assert_eq!(summary(&blame, 0).as_deref(), Some("start"));
        assert_eq!(summary(&blame, 1).as_deref(), Some("change two"));
        assert_eq!(summary(&blame, 2).as_deref(), Some("change two"));
        let commit = blame.line(1).unwrap();
        assert_eq!((commit.author.as_str(), commit.date.len()), ("t", 10));

        // a line typed above shifts the others down; the typed one is not committed yet
        blame.follow(1, || "new\none\nTWO\nthree\n".to_string());
        assert_eq!(summary(&blame, 0), None);
        assert_eq!(summary(&blame, 1).as_deref(), Some("start"));
        assert_eq!(summary(&blame, 3).as_deref(), Some("change two"));

        assert!(
            Blame::read(&dir, &dir.join("new.txt")).is_err(),
            "not committed"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
