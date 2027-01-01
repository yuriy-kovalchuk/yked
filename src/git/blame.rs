//! Annotate with Git Blame: who last changed each line and when. Read
//! once per file at the last commit; lines edited since then follow through a line diff, so
//! typing never runs git.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use similar::DiffOp;
use unicode_width::UnicodeWidthStr;

use super::diff::line_diff;
use super::run;
use crate::text::counted;

/// The commit that last changed some lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameCommit {
    pub hash: String,
    pub author: String,
    /// The day it was made, where it was made: `2026-11-16`.
    pub date: String,
    /// When it was made, in seconds since 1970; None if git's answer couldn't be read.
    pub time: Option<i64>,
    pub summary: String,
    /// The file's name in it, from the repository's top folder.
    file: String,
    /// The commit and the name the file had before; None when this one added it.
    previous: Option<(String, String)>,
}

impl BlameCommit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(8)]
    }

    /// How long ago it was made: `3 days ago`; empty if its time couldn't be read.
    pub fn age(&self) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |now| now.as_secs() as i64);
        self.time.map_or_else(String::new, |time| ago(now - time))
    }

    /// Whether it added the file.
    pub fn is_first(&self) -> bool {
        self.previous.is_none()
    }

    /// The file before this commit and after it; None if it isn't text git can give.
    pub fn texts(&self, root: &Path) -> Option<(String, String)> {
        let show = |commit: &str, file: &str| {
            let text = run(root, &["show", &format!("{commit}:{file}")]).ok()?;
            String::from_utf8(text).ok()
        };
        let before = match &self.previous {
            Some((commit, file)) => show(commit, file)?,
            None => String::new(),
        };
        Some((before, show(&self.hash, &self.file)?))
    }
}

pub struct Blame {
    commits: Vec<BlameCommit>,
    /// For each line of the committed text, its commit (an index into `commits`).
    committed: Vec<usize>,
    /// For each line of the committed text, its line in that commit.
    lines_there: Vec<usize>,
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
        self.commits.get(self.committed[committed])
    }

    /// The same, with the line it was in that commit.
    pub fn origin(&self, line: usize) -> Option<(&BlameCommit, usize)> {
        let committed = (*self.origins.get(line)?)?;
        let commit = self.commits.get(self.committed[committed])?;
        Some((commit, self.lines_there[committed]))
    }

    /// The file at the last commit.
    pub fn committed_text(&self) -> &str {
        &self.text
    }

    /// Columns the longest author's name takes.
    pub fn author_width(&self) -> usize {
        let names = self.commits.iter().map(|commit| commit.author.width());
        names.max().unwrap_or(0)
    }

    /// How old `commit` is among this file's: 0.0 for its newest change, 1.0 for its oldest.
    pub fn age(&self, commit: &BlameCommit) -> f32 {
        // a commit whose time couldn't be read counts as new, and sets no end of the range
        let times = self.commits.iter().filter_map(|commit| commit.time);
        let (Some(oldest), Some(newest), Some(time)) =
            (times.clone().min(), times.max(), commit.time)
        else {
            return 0.0;
        };
        if newest == oldest {
            return 0.0;
        }
        (newest - time) as f32 / (newest - oldest) as f32
    }
}

/// A blame from `git blame --porcelain` output, for tests elsewhere.
#[cfg(test)]
pub fn from_porcelain(output: &str) -> Blame {
    parse(output)
}

/// `git blame --porcelain`: a header per line (`hash old new [count]`), the commit's details
/// the first time it shows, then the line itself after a tab.
fn parse(output: &str) -> Blame {
    let mut commits: Vec<BlameCommit> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let (mut committed, mut lines_there) = (Vec::new(), Vec::new());
    let mut line_there = 0;
    let mut text = String::new();
    let mut current = 0;
    let mut time = None;
    for line in output.lines() {
        if let Some(content) = line.strip_prefix('\t') {
            committed.push(current);
            lines_there.push(line_there);
            text.push_str(content);
            text.push('\n');
            continue;
        }
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        // SHA-1 or SHA-256, as the repository has them
        if matches!(key.len(), 40 | 64) && key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let number = value.split(' ').next().and_then(|n| n.parse().ok());
            line_there = number.unwrap_or(1_usize).saturating_sub(1);
            current = *known.entry(key.to_string()).or_insert_with(|| {
                commits.push(BlameCommit {
                    hash: key.to_string(),
                    author: String::new(),
                    date: String::new(),
                    time: None,
                    summary: String::new(),
                    file: String::new(),
                    previous: None,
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
            "author-time" => time = value.parse().ok(),
            "author-tz" => {
                commit.date = time.map(|time| date(time, value)).unwrap_or_default();
                commit.time = time;
            }
            "summary" => commit.summary = value.to_string(),
            "filename" => commit.file = value.to_string(),
            "previous" => {
                commit.previous = value
                    .split_once(' ')
                    .map(|(hash, file)| (hash.to_string(), file.to_string()));
            }
            _ => {}
        }
    }
    let origins = (0..committed.len()).map(Some).collect();
    Blame {
        commits,
        committed,
        lines_there,
        text,
        origins,
        revision: None,
    }
}

/// For each line of `current`, the line of `base` it still is, if unchanged.
fn origins(base: &str, current: &str) -> Vec<Option<usize>> {
    let diff = line_diff(base, current, std::time::Duration::from_millis(100));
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

/// `3 weeks ago`, in the largest unit there are at least two of (or one, for the smallest).
fn ago(seconds: i64) -> String {
    let (minute, hour, day) = (60, 3600, 86_400);
    let units = [
        (365 * day, "year"),
        (30 * day, "month"),
        (7 * day, "week"),
        (day, "day"),
        (hour, "hour"),
        (minute, "minute"),
    ];
    let unit = units
        .iter()
        .find(|(length, _)| seconds >= 2 * length)
        .or(units.last().filter(|(length, _)| seconds >= *length));
    unit.map_or("just now".to_string(), |(length, name)| {
        format!("{} ago", counted((seconds / length) as usize, name))
    })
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
    fn ages_are_in_the_unit_that_says_enough() {
        let day = 86_400;
        let ages = [
            (-5, "just now"),
            (59, "just now"),
            (60, "1 minute ago"),
            (119 * 60, "119 minutes ago"),
            (2 * 3600, "2 hours ago"),
            (day, "24 hours ago"),
            (13 * day, "13 days ago"),
            (21 * day, "3 weeks ago"),
            (90 * day, "3 months ago"),
            (800 * day, "2 years ago"),
        ];
        for (seconds, age) in ages {
            assert_eq!(ago(seconds), age);
        }
    }

    #[test]
    fn a_commit_gives_the_file_before_and_after_it() {
        let dir = git_repository("blame-texts", &[("a.txt", "one\ntwo\n3\n4\n5\n")]);
        git_mv(&dir);
        std::fs::write(dir.join("b.txt"), "zero\none\nTWO\n3\n4\n5\n").unwrap();
        commit_all(&dir, "rename and change");
        let blame = Blame::read(&dir, &dir.join("b.txt")).unwrap();
        let (commit, line) = blame.origin(2).unwrap();
        assert_eq!((commit.is_first(), line), (false, 2));
        let (before, after) = commit.texts(&dir).unwrap();
        assert_eq!(before, "one\ntwo\n3\n4\n5\n", "under its old name");
        assert_eq!(after, "zero\none\nTWO\n3\n4\n5\n");
        // a line that moved down since is told where it was
        let (commit, line) = blame.origin(1).unwrap();
        assert_eq!((commit.is_first(), line), (true, 0));
    }

    fn git_mv(dir: &Path) {
        run(dir, &["mv", "a.txt", "b.txt"]).unwrap();
    }

    #[test]
    fn dates_are_the_authors_day() {
        assert_eq!(date(0, "+0000"), "1970-01-01");
        // 2024-02-29 23:30 UTC is already March 1st an hour east
        assert_eq!(date(1_709_249_400, "+0000"), "2024-02-29");
        assert_eq!(date(1_709_249_400, "+0100"), "2024-03-01");
        assert_eq!(date(1_709_249_400, "-0800"), "2024-02-29");
    }

    #[test]
    fn a_commits_age_runs_from_the_files_newest_change_to_its_oldest() {
        let commit = |hash: char, line: usize, time: u32, summary: &str| {
            let hash = hash.to_string().repeat(40);
            format!(
                "{hash} {line} {line} 1\nauthor a\nauthor-time {time}\nauthor-tz +0000\n\
                 summary {summary}\n\tline {line}\n"
            )
        };
        let output = [
            commit('a', 1, 1000, "oldest"),
            commit('b', 2, 1500, "middle"),
            commit('c', 3, 2000, "newest"),
        ]
        .concat();
        let blame = parse(&output);
        let age = |line| blame.age(blame.line(line).unwrap());
        assert_eq!((age(0), age(1), age(2)), (1.0, 0.5, 0.0));
    }

    #[test]
    fn a_commit_with_no_readable_time_doesnt_count_as_the_oldest() {
        let output = "a".repeat(40)
            + " 1 1 1\nauthor a\nauthor-time 1000\nauthor-tz +0000\nsummary old\n\tx\n"
            + &"b".repeat(40)
            + " 2 2 1\nauthor b\nauthor-time soon\nauthor-tz +0000\nsummary odd\n\ty\n"
            + &"c".repeat(40)
            + " 3 3 1\nauthor c\nauthor-time 2000\nauthor-tz +0000\nsummary new\n\tz\n";
        let blame = parse(&output);
        let age = |line| blame.age(blame.line(line).unwrap());
        assert_eq!((age(0), age(1), age(2)), (1.0, 0.0, 0.0));
        assert_eq!(blame.line(1).unwrap().date, "", "no date to show");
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
    }

    #[test]
    fn a_lone_carriage_return_does_not_shift_the_lines() {
        assert_eq!(
            origins("a\rb\nc\n", "a\rb\nx\nc\n"),
            [Some(0), None, Some(1)]
        );
    }

    #[test]
    fn long_object_names_are_read_too() {
        let hash = "ab".repeat(32);
        let blame = parse(&format!("{hash} 1 1 1\nauthor A\nsummary s\n\tline\n"));
        assert_eq!(blame.line(0).unwrap().hash, hash);
        // and output that is none of it holds no commit
        assert!(parse("nonsense\n\tline\n").line(0).is_none());
    }
}
