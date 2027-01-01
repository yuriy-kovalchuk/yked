//! `git status --porcelain=v2 --branch -z` read into what each file's colour and the branch
//! widget need.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Where a file stands with git.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    /// Not tracked yet ("unversioned").
    Untracked,
    Ignored,
    /// Unmerged, with conflicts to resolve.
    Conflict,
}

/// A file that differs from the last commit, as the Commit tool window lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Full path; an untracked folder git reports whole is one change.
    pub path: PathBuf,
    /// Where a renamed file was; committing the rename takes both paths.
    pub old_path: Option<PathBuf>,
    pub status: FileStatus,
}

/// The repository's state: the branch, and every file that isn't simply unchanged.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Status {
    /// The branch name, or the short commit id when no branch is checked out.
    pub branch: String,
    /// The checked-out commit's id; `(initial)` before the first commit.
    pub commit: String,
    /// Commits the upstream branch has that this one hasn't (incoming), and the other way
    /// round (outgoing), as of the last fetch; 0 without an upstream.
    pub behind: usize,
    pub ahead: usize,
    files: HashMap<PathBuf, FileStatus>,
    /// Untracked or ignored folders git reports whole, without their files.
    folders: Vec<(PathBuf, FileStatus)>,
    /// Folders holding a changed file, which show as modified too.
    changed_folders: HashSet<PathBuf>,
    /// Folders holding untracked files, shown as untracked unless they hold changes too.
    untracked_folders: HashSet<PathBuf>,
    /// Every change except ignored files, in git's order (by path).
    changes: Vec<Change>,
}

/// Columns of a short commit id.
const SHORT_ID: usize = 8;

impl Status {
    /// Reads `output` of git run in the repository at `root`; paths become `root`-based.
    pub fn parse(root: &Path, output: &[u8]) -> Status {
        let mut status = Status::default();
        let mut records = output.split(|&byte| byte == 0);
        while let Some(record) = records.next() {
            let text = String::from_utf8_lossy(record);
            if let Some(header) = text.strip_prefix("# ") {
                match header.split_once(' ') {
                    Some(("branch.oid", id)) => status.commit = id.to_string(),
                    Some(("branch.head", head)) => status.branch = head.to_string(),
                    Some(("branch.ab", counts)) => {
                        let count = |sign: char| {
                            counts
                                .split(' ')
                                .find_map(|part| part.strip_prefix(sign)?.parse().ok())
                                .unwrap_or(0)
                        };
                        status.ahead = count('+');
                        status.behind = count('-');
                    }
                    _ => {}
                }
                continue;
            }
            let Some((kind, path, file_status)) = entry(record) else {
                continue;
            };
            // a rename is followed by its old path, which is gone
            let old_path = (kind == b'2')
                .then(|| records.next())
                .flatten()
                .filter(|_| file_status == FileStatus::Renamed)
                .map(|old| root.join(OsStr::from_bytes(old)));
            status.add(root, path, old_path, file_status);
        }
        if status.branch == "(detached)" {
            status.branch = status.commit.chars().take(SHORT_ID).collect();
        }
        status
    }

    /// The status of `path` (a file or folder, by full path), if it isn't simply unchanged.
    pub fn of(&self, path: &Path) -> Option<FileStatus> {
        if let Some(&status) = self.files.get(path) {
            return Some(status);
        }
        let whole_folder = self
            .folders
            .iter()
            .find(|(folder, _)| path.starts_with(folder))
            .map(|&(_, status)| status);
        whole_folder
            .or_else(|| {
                self.changed_folders
                    .contains(path)
                    .then_some(FileStatus::Modified)
            })
            .or_else(|| {
                self.untracked_folders
                    .contains(path)
                    .then_some(FileStatus::Untracked)
            })
    }

    /// Every change except ignored files, in git's order (by path).
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    fn add(&mut self, root: &Path, path: &[u8], old_path: Option<PathBuf>, status: FileStatus) {
        let is_folder = path.ends_with(b"/");
        let path = root.join(OsStr::from_bytes(path.strip_suffix(b"/").unwrap_or(path)));
        if status != FileStatus::Ignored {
            self.changes.push(Change {
                path: path.clone(),
                old_path,
                status,
            });
        }
        if is_folder {
            self.folders.push((path, status));
            return;
        }
        let folders = path
            .ancestors()
            .skip(1)
            .take_while(|folder| *folder != root)
            .map(Path::to_path_buf);
        match status {
            FileStatus::Ignored => {}
            FileStatus::Untracked => self.untracked_folders.extend(folders),
            _ => self.changed_folders.extend(folders),
        }
        self.files.insert(path, status);
    }
}

/// One file record: its kind (`1`, `2`, `u`, `?`, `!`), its path and its status.
fn entry(record: &[u8]) -> Option<(u8, &[u8], FileStatus)> {
    let kind = *record.first()?;
    // fields before the path: ordinary 8, renamed 9, unmerged 10, then the path itself
    let (fields, status) = match kind {
        b'?' | b'!' => {
            // no status fields: the path follows the kind and one space
            let path = record.get(2..)?;
            let status = if kind == b'?' {
                FileStatus::Untracked
            } else {
                FileStatus::Ignored
            };
            return (!path.is_empty()).then_some((kind, path, status));
        }
        b'1' => (8, None),
        b'2' => (9, None),
        b'u' => (10, Some(FileStatus::Conflict)),
        _ => return None,
    };
    let mut parts = record.splitn(fields + 1, |&byte| byte == b' ');
    let changes = parts.nth(1)?;
    let path = parts.nth(fields - 2)?;
    if path.is_empty() {
        return None;
    }
    let status = status.unwrap_or(match changes {
        // the last commit's file is still there when one is a copy of it
        _ if kind == b'2' && !changes.contains(&b'R') => FileStatus::Added,
        _ if kind == b'2' => FileStatus::Renamed,
        // what counts is the file on disk against the last commit, so a difference sitting only
        // in git's index is no change: staged as new and then deleted on disk leaves nothing
        [b'A', b'D'] => return None,
        [b'A', _] => FileStatus::Added,
        [b'D', _] | [_, b'D'] => FileStatus::Deleted,
        _ => FileStatus::Modified,
    });
    Some((kind, path, status))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/repo";

    /// Captured from `git status --porcelain=v2 --branch -z --ignored=traditional`, NULs
    /// written as `\0` (`scratch/` as `--untracked-files=normal` reports a new folder).
    const OUTPUT: &[u8] = b"# branch.oid 1a2b3c4d5e6f\0# branch.head main\0\
        # branch.upstream origin/main\0# branch.ab +1 -3\0\
        1 .M N... 100644 100644 100644 aaaa bbbb src/main.rs\0\
        1 A. N... 000000 100644 100644 0000 cccc src/new file.rs\0\
        1 .D N... 100644 100644 000000 dddd dddd gone.txt\0\
        2 R. N... 100644 100644 100644 eeee eeee R100 docs/after.md\0docs/before.md\0\
        u UU N... 100644 100644 100644 100644 ffff gggg hhhh both.txt\0\
        ? notes.txt\0? scratch/\0? docs/drafts/idea.md\0? new/a.txt\0! target/\0! .env\0";

    fn path(relative: &str) -> PathBuf {
        Path::new(ROOT).join(relative)
    }

    #[test]
    fn a_staged_new_file_deleted_on_disk_is_no_change() {
        // `AD`: staged as new and then deleted from disk (an undone commit, the file deleted in
        // the Project tree); there is nothing left of it to commit
        let record = b"1 AD N... 000000 100644 000000 0000 aaaa bbbb gone.txt";
        assert_eq!(entry(record), None);
    }

    #[test]
    fn files_get_their_status() {
        let status = Status::parse(Path::new(ROOT), OUTPUT);
        assert_eq!(status.branch, "main");
        assert_eq!((status.behind, status.ahead), (3, 1));
        for (file, expected) in [
            ("src/main.rs", FileStatus::Modified),
            ("src/new file.rs", FileStatus::Added),
            ("gone.txt", FileStatus::Deleted),
            ("docs/after.md", FileStatus::Renamed),
            ("both.txt", FileStatus::Conflict),
            ("notes.txt", FileStatus::Untracked),
            (".env", FileStatus::Ignored),
        ] {
            assert_eq!(status.of(&path(file)), Some(expected), "{file}");
        }
        assert_eq!(status.of(&path("docs/before.md")), None);
        let rename = &status.changes()[3];
        assert_eq!(rename.path, path("docs/after.md"));
        assert_eq!(rename.old_path, Some(path("docs/before.md")));
        // ignored files are not changes to commit
        assert_eq!(status.changes().len(), 9);
        assert_eq!(status.of(&path("README.md")), None);
    }

    #[test]
    fn folders_take_the_status_of_what_they_hold() {
        let status = Status::parse(Path::new(ROOT), OUTPUT);
        assert_eq!(
            status.of(&path("scratch/a/b.txt")),
            Some(FileStatus::Untracked)
        );
        assert_eq!(status.of(&path("target")), Some(FileStatus::Ignored));
        assert_eq!(
            status.of(&path("target/debug/yked")),
            Some(FileStatus::Ignored)
        );
        assert_eq!(status.of(&path("src")), Some(FileStatus::Modified));
        assert_eq!(status.of(&path("docs")), Some(FileStatus::Modified));
        // only untracked files inside: untracked; changes win over them
        assert_eq!(status.of(&path("new")), Some(FileStatus::Untracked));
        assert_eq!(status.of(&path("docs/drafts")), Some(FileStatus::Untracked));
        assert_eq!(status.of(Path::new(ROOT)), None);
    }

    #[test]
    fn garbage_records_are_ignored() {
        // empty records, unknown kinds, too few fields, empty paths, a broken header, invalid UTF-8
        let garbage: &[u8] =
            b"1 too few fields\0\0garbage\0u short\0? \0!\0?\xff\0# broken\0\xff\xfe\0";
        let status = Status::parse(Path::new(ROOT), garbage);
        assert!(status.changes().is_empty());
        assert!(status.files.is_empty());
        assert_eq!(status.branch, "");
    }

    #[test]
    fn a_detached_head_shows_the_commit() {
        let output = b"# branch.oid 1a2b3c4d5e6f\0# branch.head (detached)\0";
        let status = Status::parse(Path::new(ROOT), output);
        assert_eq!(status.branch, "1a2b3c4d");
    }
}
