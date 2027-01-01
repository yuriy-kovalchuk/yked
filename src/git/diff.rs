//! Which lines of a file differ from its last commit, for the gutter markers and `]h` / `[h`.

use std::collections::HashMap;
use std::io;
use std::ops::Range;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use similar::{ChangeTag, DiffOp, DiffTag, TextDiff};

use super::{Change, FileStatus, Status, run};

/// How long a diff may take before it settles for a rougher answer; huge rewrites stay fast.
const DIFF_TIMEOUT: Duration = Duration::from_millis(50);

/// `base` against `current` line by line. Only `\n` breaks a line, as for `str::lines`, the
/// editor and git; `diff_lines` breaks at a lone `\r` too, and its line numbers would be off.
pub(super) fn line_diff<'a>(
    base: &'a str,
    current: &'a str,
    timeout: Duration,
) -> TextDiff<'a, 'a, str> {
    let lines = |text: &'a str| text.split_inclusive('\n').collect::<Vec<_>>();
    TextDiff::configure()
        .timeout(timeout)
        .diff_slices(&lines(base), &lines(current))
}

/// Lines that changed together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// The lines now there; empty for a deletion, which happened just before `lines.start`.
    pub lines: Range<usize>,
    pub kind: HunkKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkKind {
    Added,
    Modified,
    Deleted,
}

/// Lines of unchanged text shown around each change in a diff, as `git diff` does.
const CONTEXT_LINES: usize = 3;

/// One line of a unified diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    /// The line's number (from 1) in the old and the new text, where it is in them.
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
    /// Which changed block (from 0) an added or removed line belongs to.
    pub block: Option<usize>,
}

/// A changed line of a diff: a removed line by its number (from 1) in the old text, an added
/// one by its number in the new.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineId {
    Old(usize),
    New(usize),
}

impl DiffLine {
    /// Which changed line this is; None for context and gaps.
    pub fn id(&self) -> Option<LineId> {
        match self.kind {
            DiffLineKind::Removed => self.old.map(LineId::Old),
            DiffLineKind::Added => self.new.map(LineId::New),
            DiffLineKind::Context | DiffLineKind::Gap => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
    /// Unchanged lines left out between two changes.
    Gap,
}

/// `base` turned into `current` as a unified diff: the changed lines with a few unchanged
/// ones around them, and a gap where more were left out.
pub fn unified(base: &str, current: &str) -> Vec<DiffLine> {
    let diff = line_diff(base, current, DIFF_TIMEOUT);
    let mut lines: Vec<DiffLine> = Vec::new();
    // changed lines in a row form one block, numbered as `change_blocks` numbers them
    let mut blocks = 0;
    for (index, group) in diff.grouped_ops(CONTEXT_LINES).iter().enumerate() {
        if index > 0 {
            lines.push(DiffLine {
                kind: DiffLineKind::Gap,
                old: None,
                new: None,
                text: String::new(),
                block: None,
            });
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let kind = match change.tag() {
                ChangeTag::Equal => DiffLineKind::Context,
                ChangeTag::Delete => DiffLineKind::Removed,
                ChangeTag::Insert => DiffLineKind::Added,
            };
            let is_changed = kind != DiffLineKind::Context;
            let follows_change = lines.last().is_some_and(|line| line.block.is_some());
            if is_changed && !follows_change {
                blocks += 1;
            }
            lines.push(DiffLine {
                kind,
                old: change.old_index().map(|index| index + 1),
                new: change.new_index().map(|index| index + 1),
                text: change.value().trim_end_matches(['\n', '\r']).to_string(),
                block: is_changed.then(|| blocks - 1),
            });
        }
    }
    lines
}

/// One row of a side-by-side diff: a line of the old text, of the new, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffRow {
    /// Line indexes (from 0) in the old and new text; None where that side has a gap.
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub kind: RowKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Same,
    Added,
    Removed,
    /// Old lines replaced by new ones, side by side; the shorter side gets gaps.
    Modified,
}

/// `base` and `current` lined up row by row, as a side-by-side diff shows them.
pub fn side_by_side(base: &str, current: &str) -> Vec<DiffRow> {
    let diff = line_diff(base, current, DIFF_TIMEOUT);
    let mut rows = Vec::new();
    for op in diff.ops() {
        let (tag, old, new) = op.as_tag_tuple();
        let kind = match tag {
            DiffTag::Equal => RowKind::Same,
            DiffTag::Delete => RowKind::Removed,
            DiffTag::Insert => RowKind::Added,
            DiffTag::Replace => RowKind::Modified,
        };
        for index in 0..old.len().max(new.len()) {
            rows.push(DiffRow {
                old: (index < old.len()).then_some(old.start + index),
                new: (index < new.len()).then_some(new.start + index),
                kind,
            });
        }
    }
    rows
}

/// A run of changed rows: the old lines it replaces and the new lines it has (either may be
/// empty, a pure addition or deletion; an empty range still says where).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeBlock {
    pub old: Range<usize>,
    pub new: Range<usize>,
    /// The rows it spans.
    pub rows: Range<usize>,
}

/// The changed blocks of side-by-side `rows`, in order.
pub fn change_blocks(rows: &[DiffRow]) -> Vec<ChangeBlock> {
    let mut blocks: Vec<ChangeBlock> = Vec::new();
    // the next line index on each side, so an empty side still knows its place
    let (mut old_next, mut new_next) = (0, 0);
    let mut was_changed = false;
    for (index, row) in rows.iter().enumerate() {
        let is_changed = row.kind != RowKind::Same;
        if is_changed && !was_changed {
            blocks.push(ChangeBlock {
                old: old_next..old_next,
                new: new_next..new_next,
                rows: index..index,
            });
        }
        old_next = row.old.map_or(old_next, |line| line + 1);
        new_next = row.new.map_or(new_next, |line| line + 1);
        if let Some(block) = blocks.last_mut().filter(|_| is_changed) {
            block.old.end = old_next;
            block.new.end = new_next;
            block.rows.end = index + 1;
        }
        was_changed = is_changed;
    }
    blocks
}

/// `base` with only the changed lines `is_taken` says yes to made as in `current` (a removed
/// line taken goes, an added one taken comes in): what a partial commit records. The lines
/// are those `unified` shows, so their ids match.
pub fn apply_lines(base: &str, current: &str, is_taken: impl Fn(LineId) -> bool) -> String {
    let diff = line_diff(base, current, DIFF_TIMEOUT);
    let mut text = String::new();
    for change in diff.iter_all_changes() {
        let is_kept = match change.tag() {
            ChangeTag::Equal => true,
            ChangeTag::Delete => !change
                .old_index()
                .is_some_and(|at| is_taken(LineId::Old(at + 1))),
            ChangeTag::Insert => change
                .new_index()
                .is_some_and(|at| is_taken(LineId::New(at + 1))),
        };
        if !is_kept {
            continue;
        }
        // a last line without a line break gets one when another line follows it
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(change.value());
    }
    text
}

/// How alike two lines must be (0 to 1) for their changed chars to be picked out; lines
/// rewritten from scratch are better shown whole.
const MIN_LIKENESS: f32 = 0.4;

/// The chars that differ between a replaced line and its replacement, as char columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedChars {
    pub old: Vec<Range<usize>>,
    pub new: Vec<Range<usize>>,
}

/// The chars that differ between a replaced `old` line and its `new` one, to mark
/// the changed words; None when the lines hardly match.
pub fn changed_chars(old: &str, new: &str) -> Option<ChangedChars> {
    let diff = TextDiff::configure()
        .timeout(DIFF_TIMEOUT)
        .diff_chars(old, new);
    if diff.ratio() < MIN_LIKENESS {
        return None;
    }
    let mut changed = ChangedChars::default();
    for op in diff.ops() {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        if !old_range.is_empty() {
            changed.old.push(old_range);
        }
        if !new_range.is_empty() {
            changed.new.push(new_range);
        }
    }
    Some(changed)
}

/// What committing `change` compares: its text in the last commit and the file on disk; an
/// explanation instead when it isn't text.
pub fn change_texts(root: &Path, change: &Change) -> Result<(String, String), String> {
    let base = match change.status {
        FileStatus::Untracked | FileStatus::Added => Vec::new(),
        _ => {
            let path = change.old_path.as_ref().unwrap_or(&change.path);
            let relative = path.strip_prefix(root).map_err(|error| error.to_string())?;
            let spec = format!(
                "HEAD:{}",
                super::git_path(relative).map_err(|it| it.to_string())?
            );
            run(root, &["show", &spec]).unwrap_or_default()
        }
    };
    let current = match change.status {
        FileStatus::Deleted => Vec::new(),
        _ => content(&change.path).map_err(|error| error.to_string())?,
    };
    match (String::from_utf8(base), String::from_utf8(current)) {
        (Ok(base), Ok(current)) => Ok((base, current)),
        _ => Err("Binary file: no text to compare".to_string()),
    }
}

/// Whether `change` is of a link: one on disk, or one in the last commit. Its one line is where
/// it points, so part of its change is no link at all.
pub fn is_link_change(root: &Path, change: &Change) -> bool {
    let is_link_now = std::fs::symlink_metadata(&change.path).is_ok_and(|it| it.is_symlink());
    let was_link = || {
        let path = change.old_path.as_ref().unwrap_or(&change.path);
        let name = path.strip_prefix(root).ok().map(super::git_path)?.ok()?;
        let listed = run(root, &["ls-tree", "HEAD", "--", name]).ok()?;
        Some(listed.starts_with(LINK_MODE))
    };
    is_link_now || was_link() == Some(true)
}

/// How `git ls-tree` starts the line of a link.
const LINK_MODE: &[u8] = b"120000 ";

/// What git keeps of the file at `path`: its bytes, and for a link where it points, not what is
/// there.
fn content(path: &Path) -> io::Result<Vec<u8>> {
    let kind = std::fs::symlink_metadata(path)?.file_type();
    if kind.is_symlink() {
        return Ok(std::fs::read_link(path)?.into_os_string().into_vec());
    }
    if !kind.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    std::fs::read(path)
}

/// The biggest new file whose lines are counted.
const COUNTED_BYTES: u64 = 1 << 20;

/// The lines each file adds and removes, from git's `--numstat -z`.
pub(super) fn parse_numstat(root: &Path, output: &[u8]) -> HashMap<PathBuf, (usize, usize)> {
    let output = String::from_utf8_lossy(output);
    let mut counts = HashMap::new();
    let mut fields = output.split('\0');
    while let Some(field) = fields.next() {
        let mut parts = field.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        // a renamed file has its old and its new path in fields of their own
        let path = if path.is_empty() {
            fields.next();
            fields.next().unwrap_or_default()
        } else {
            path
        };
        if let (Ok(added), Ok(removed)) = (added.parse(), removed.parse()) {
            counts.insert(root.join(path), (added, removed));
        }
    }
    counts
}

/// How many lines each of `changes` adds and removes, by path; a binary file has no count.
pub fn line_counts(root: &Path, changes: &[Change]) -> HashMap<PathBuf, (usize, usize)> {
    let args = [
        "diff",
        "--numstat",
        "-z",
        "--no-ext-diff",
        "--no-textconv",
        "HEAD",
    ];
    // fails before the first commit: every file is new then
    let output = run(root, &args).unwrap_or_default();
    let mut counts = parse_numstat(root, &output);
    for change in changes {
        let is_new = matches!(change.status, FileStatus::Untracked | FileStatus::Added);
        let is_small = || {
            let size = std::fs::metadata(&change.path).map(|it| (it.is_file(), it.len()));
            matches!(size, Ok((true, len)) if len <= COUNTED_BYTES)
        };
        if is_new
            && !counts.contains_key(&change.path)
            && is_small()
            && let Ok(text) = std::fs::read_to_string(&change.path)
        {
            counts.insert(change.path.clone(), (text.lines().count(), 0));
        }
    }
    counts
}

/// The hunks that turn `base` into `current`, lines numbered as in `current`.
pub fn hunks(base: &str, current: &str) -> Vec<Hunk> {
    let diff = line_diff(base, current, DIFF_TIMEOUT);
    diff.ops()
        .iter()
        .filter_map(|op| match *op {
            DiffOp::Equal { .. } => None,
            DiffOp::Insert {
                new_index, new_len, ..
            } => Some(Hunk {
                lines: new_index..new_index + new_len,
                kind: HunkKind::Added,
            }),
            DiffOp::Delete { new_index, .. } => Some(Hunk {
                lines: new_index..new_index,
                kind: HunkKind::Deleted,
            }),
            DiffOp::Replace {
                new_index, new_len, ..
            } => Some(Hunk {
                lines: new_index..new_index + new_len,
                kind: HunkKind::Modified,
            }),
        })
        .collect()
}

/// The hunks of each open file against the last commit, worked out again when its text
/// changes. Files are known by the path their buffer has.
#[derive(Default)]
pub struct LineChanges {
    /// The commit the bases come from; a new one makes them all stale.
    commit: String,
    /// Each file's text in that commit; None when it has no markers (untracked, ignored,
    /// outside the repository).
    bases: HashMap<PathBuf, Option<String>>,
    /// Each file's hunks, and the buffer revision they were worked out for.
    hunks: HashMap<PathBuf, (usize, Vec<Hunk>)>,
}

impl LineChanges {
    /// The hunks last worked out for `path`.
    pub fn of(&self, path: &Path) -> &[Hunk] {
        self.hunks.get(path).map_or(&[], |(_, hunks)| hunks)
    }

    /// Brings `path`'s hunks up to date with its text at `revision`. `text` is only asked for
    /// when they are out of date.
    pub fn update(
        &mut self,
        root: &Path,
        status: &Status,
        path: &Path,
        revision: usize,
        text: impl FnOnce() -> String,
    ) {
        if status.commit != self.commit {
            self.commit = status.commit.clone();
            self.bases.clear();
            self.hunks.clear();
        }
        if self.hunks.get(path).is_some_and(|(at, _)| *at == revision) {
            return;
        }
        let base = self
            .bases
            .entry(path.to_path_buf())
            .or_insert_with(|| base_text(root, status, path));
        // the buffer keeps the final line break aside; the commit's text has it
        let hunks = base
            .as_deref()
            .map_or_else(Vec::new, |base| hunks(base, &format!("{}\n", text())));
        self.hunks.insert(path.to_path_buf(), (revision, hunks));
    }
}

/// `path`'s text in the last commit; empty for a file added since.
fn base_text(root: &Path, status: &Status, path: &Path) -> Option<String> {
    let full = path.canonicalize().ok()?;
    let relative = full.strip_prefix(root).ok()?.to_str()?;
    match status.of(&full) {
        Some(FileStatus::Untracked | FileStatus::Ignored) => return None,
        Some(FileStatus::Added) => return Some(String::new()),
        _ => {}
    }
    let text = run(root, &["show", &format!("HEAD:{relative}")]).ok()?;
    String::from_utf8(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(lines: Range<usize>, kind: HunkKind) -> Hunk {
        Hunk { lines, kind }
    }

    #[test]
    fn only_committed_and_added_files_have_markers() {
        let dir = crate::testing::git_repository("bases", &[("kept.txt", "a\n")]);
        std::fs::write(dir.join("loose.txt"), "x\n").unwrap();
        let status = super::super::status(&dir).unwrap();
        let mut changes = LineChanges::default();
        for name in ["kept.txt", "loose.txt"] {
            changes.update(&dir, &status, &dir.join(name), 1, || "b".to_string());
        }
        assert_eq!(
            changes.of(&dir.join("kept.txt")),
            [hunk(0..1, HunkKind::Modified)]
        );
        assert_eq!(changes.of(&dir.join("loose.txt")), []);
    }

    #[test]
    fn unified_diffs_keep_three_lines_around_changes() {
        let base: String = (1..=12).map(|n| format!("{n}\n")).collect();
        // line 2 changed, line 11 deleted
        let current: String = (1..=12)
            .filter(|&n| n != 11)
            .map(|n| {
                if n == 2 {
                    "two\n".to_string()
                } else {
                    format!("{n}\n")
                }
            })
            .collect();
        let lines = unified(&base, &current);
        let shown: Vec<(DiffLineKind, Option<usize>, Option<usize>, &str)> = lines
            .iter()
            .map(|line| (line.kind, line.old, line.new, line.text.as_str()))
            .collect();
        use DiffLineKind::*;
        assert_eq!(
            shown,
            [
                (Context, Some(1), Some(1), "1"),
                (Removed, Some(2), None, "2"),
                (Added, None, Some(2), "two"),
                (Context, Some(3), Some(3), "3"),
                (Context, Some(4), Some(4), "4"),
                (Context, Some(5), Some(5), "5"),
                (Gap, None, None, ""),
                (Context, Some(8), Some(8), "8"),
                (Context, Some(9), Some(9), "9"),
                (Context, Some(10), Some(10), "10"),
                (Removed, Some(11), None, "11"),
                (Context, Some(12), Some(11), "12"),
            ]
        );
    }

    #[test]
    fn side_by_side_rows_pair_replaced_lines_and_leave_gaps() {
        let rows = side_by_side("a\nb\nc\nd\n", "a\nB\nB2\nc\n");
        let shown: Vec<_> = rows
            .iter()
            .map(|row| (row.old, row.new, row.kind))
            .collect();
        use RowKind::*;
        assert_eq!(
            shown,
            [
                (Some(0), Some(0), Same),
                (Some(1), Some(1), Modified),
                (None, Some(2), Modified),
                (Some(2), Some(3), Same),
                (Some(3), None, Removed),
            ]
        );
    }

    #[test]
    fn only_taken_lines_are_applied() {
        let base = "a\nb\nc\nd\ne\n";
        let current = "A\nb\nc\nd\nE\nf\n";
        let lines = unified(base, current);
        let in_block = |id: LineId, block: usize| {
            lines
                .iter()
                .any(|line| line.id() == Some(id) && line.block == Some(block))
        };
        assert_eq!(apply_lines(base, current, |_| true), current);
        assert_eq!(apply_lines(base, current, |_| false), base);
        // whole blocks, as `x` ticks them
        assert_eq!(
            apply_lines(base, current, |id| in_block(id, 0)),
            "A\nb\nc\nd\ne\n"
        );
        assert_eq!(
            apply_lines(base, current, |id| in_block(id, 1)),
            "a\nb\nc\nd\nE\nf\n"
        );
        // single lines: E replaces e, the added f stays out
        assert_eq!(
            apply_lines(base, current, |id| matches!(
                id,
                LineId::Old(5) | LineId::New(5)
            )),
            "a\nb\nc\nd\nE\n"
        );
        // only the removal: e goes, nothing comes in its place
        assert_eq!(
            apply_lines(base, current, |id| id == LineId::Old(5)),
            "a\nb\nc\nd\n"
        );
        // an old last line without a line break, kept, before an added line
        assert_eq!(
            apply_lines("x\na", "x\nb\n", |id| id == LineId::New(2)),
            "x\na\nb\n"
        );
        let numbered: Vec<Option<usize>> = unified(base, current)
            .iter()
            .map(|line| line.block)
            .collect();
        assert_eq!(
            numbered,
            [
                Some(0),
                Some(0),
                None,
                None,
                None,
                Some(1),
                Some(1),
                Some(1)
            ],
            "-a +A b c d -e +E +f"
        );
    }

    #[test]
    fn change_blocks_say_which_lines_they_replace() {
        let rows = side_by_side("a\nb\nc\nd\n", "a\nB\nB2\nc\n");
        assert_eq!(
            change_blocks(&rows),
            [
                ChangeBlock {
                    old: 1..2,
                    new: 1..3,
                    rows: 1..3
                },
                ChangeBlock {
                    old: 3..4,
                    new: 4..4,
                    rows: 4..5
                },
            ]
        );
    }

    #[test]
    fn changed_chars_pick_out_the_edit_inside_similar_lines() {
        let changed = changed_chars("let total = 1;", "let sum = 1;").unwrap();
        assert_eq!((changed.old.len(), changed.old[0].clone()), (1, 4..9));
        assert_eq!((changed.new.len(), changed.new[0].clone()), (1, 4..7));
        assert_eq!(changed_chars("abc", "xyz"), None, "nothing in common");
    }

    #[test]
    fn a_change_is_diffed_against_the_last_commit() {
        let dir = crate::testing::git_repository("change-diff", &[("a.txt", "a\n")]);
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        std::fs::write(dir.join("blob.bin"), [0xff, 0xfe, 0x00]).unwrap();
        let status = super::super::status(&dir).unwrap();
        let diff_of = |name: &str| {
            let change = status
                .changes()
                .iter()
                .find(|change| change.path == dir.join(name))
                .unwrap();
            change_texts(&dir, change).map(|(base, current)| unified(&base, &current))
        };
        let kinds = |name: &str| -> Vec<(DiffLineKind, String)> {
            diff_of(name)
                .unwrap()
                .into_iter()
                .map(|line| (line.kind, line.text))
                .collect()
        };
        assert_eq!(
            kinds("a.txt"),
            [
                (DiffLineKind::Removed, "a".to_string()),
                (DiffLineKind::Added, "b".to_string())
            ]
        );
        assert_eq!(kinds("new.txt"), [(DiffLineKind::Added, "n".to_string())]);
        assert!(diff_of("blob.bin").is_err());
    }

    #[test]
    fn added_modified_and_deleted_lines() {
        let base = "a\nb\nc\nd\ne\n";
        assert_eq!(hunks(base, base), []);
        assert_eq!(
            hunks(base, "a\nnew\nb\nc\nd\ne\n"),
            [hunk(1..2, HunkKind::Added)]
        );
        assert_eq!(
            hunks(base, "a\nb\nc\nd\ne\nf\n"),
            [hunk(5..6, HunkKind::Added)]
        );
        assert_eq!(
            hunks(base, "a\nB\nc\nd\ne\n"),
            [hunk(1..2, HunkKind::Modified)]
        );
        assert_eq!(hunks(base, "a\nd\ne\n"), [hunk(1..1, HunkKind::Deleted)]);
        assert_eq!(
            hunks(base, "x\nb\nc\nd\n"),
            [
                hunk(0..1, HunkKind::Modified),
                hunk(4..4, HunkKind::Deleted)
            ]
        );
    }

    #[test]
    fn line_counts_tell_what_each_file_adds_and_removes() {
        let files = [
            ("a.txt", "1\n2\n3\n"),
            ("gone.txt", "x\ny\n"),
            ("bin", "a\n"),
        ];
        let dir = crate::testing::git_repository("line-counts", &files);
        std::fs::write(dir.join("a.txt"), "1\nTWO\n3\n4\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        std::fs::write(dir.join("bin"), [0, 159, 146, 150]).unwrap();
        std::fs::write(dir.join("new.txt"), "n\nm\n").unwrap();
        let status = crate::git::status(&dir).unwrap();
        let counts = line_counts(&dir, status.changes());
        assert_eq!(counts[&dir.join("a.txt")], (2, 1));
        assert_eq!(counts[&dir.join("gone.txt")], (0, 2));
        assert_eq!(counts[&dir.join("new.txt")], (2, 0));
        assert!(!counts.contains_key(&dir.join("bin")));

        // a renamed file counts under its new name
        run(&dir, &["checkout", "-q", "."]).unwrap();
        run(&dir, &["mv", "a.txt", "b.txt"]).unwrap();
        let status = crate::git::status(&dir).unwrap();
        assert_eq!(
            line_counts(&dir, status.changes())[&dir.join("b.txt")],
            (0, 0)
        );
    }

    #[test]
    fn a_lone_carriage_return_does_not_break_a_line() {
        let (base, current) = ("a\r\r\nb\nc\n", "a\r\r\nb\nd\n");
        assert_eq!(hunks(base, current), [hunk(2..3, HunkKind::Modified)]);
        let rows = side_by_side(base, current);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[2].old, rows[2].new), (Some(2), Some(2)));
        let changed: Vec<_> = unified(base, current)
            .iter()
            .filter_map(DiffLine::id)
            .collect();
        assert_eq!(changed, [LineId::Old(3), LineId::New(3)]);
        assert_eq!(apply_lines(base, current, |_| true), current);
    }
}
