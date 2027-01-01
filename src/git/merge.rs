//! Conflicts: which files have them, the three versions of each (the common
//! base, yours, theirs) cut into regions, and resolving: accept a side, or save a merged text.

use std::ops::Range;
use std::path::{Path, PathBuf};

use super::diff::{change_blocks, side_by_side};
use super::run;
use crate::text::counted;

/// A stretch of the base text and what each side made of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub kind: RegionKind,
    /// Line ranges in the base, yours and theirs.
    pub base: Range<usize>,
    pub ours: Range<usize>,
    pub theirs: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    /// Neither side changed it.
    Same,
    /// Only yours changed it.
    Ours,
    /// Only theirs changed it.
    Theirs,
    /// Both changed it the same way.
    Both,
    /// Both changed it differently: a conflict.
    Conflict,
}

/// `base` cut into regions by how `ours` and `theirs` changed it. Changes that overlap or
/// touch are one region, a conflict unless they are the same.
pub fn regions(base: &str, ours: &str, theirs: &str) -> Vec<Region> {
    let ours_blocks = change_blocks(&side_by_side(base, ours));
    let theirs_blocks = change_blocks(&side_by_side(base, theirs));
    let base_len = base.lines().count();
    let (ours_lines, theirs_lines): (Vec<&str>, Vec<&str>) =
        (ours.lines().collect(), theirs.lines().collect());
    let (mut next_ours, mut next_theirs) = (0, 0);
    // where each text is: base line, and the matching yours and theirs lines
    let (mut base_at, mut ours_at, mut theirs_at) = (0, 0, 0);
    let mut regions = Vec::new();
    loop {
        let starts = [
            ours_blocks.get(next_ours).map(|block| block.old.start),
            theirs_blocks.get(next_theirs).map(|block| block.old.start),
        ];
        let Some(start) = starts.into_iter().flatten().min() else {
            break;
        };
        if start > base_at {
            let same = start - base_at;
            regions.push(Region {
                kind: RegionKind::Same,
                base: base_at..start,
                ours: ours_at..ours_at + same,
                theirs: theirs_at..theirs_at + same,
            });
            (ours_at, theirs_at) = (ours_at + same, theirs_at + same);
        }
        // take every block of either side that overlaps or touches the region so far
        let mut end = start;
        let (mut last_ours, mut last_theirs) = (None, None);
        loop {
            let mut took = false;
            while let Some(block) = ours_blocks
                .get(next_ours)
                .filter(|block| block.old.start <= end)
            {
                end = end.max(block.old.end);
                last_ours = Some(block);
                next_ours += 1;
                took = true;
            }
            while let Some(block) = theirs_blocks
                .get(next_theirs)
                .filter(|block| block.old.start <= end)
            {
                end = end.max(block.old.end);
                last_theirs = Some(block);
                next_theirs += 1;
                took = true;
            }
            if !took {
                break;
            }
        }
        // a side's end: after its last block, the rest of the region maps one to one
        let side_end = |at: usize, last: Option<&super::diff::ChangeBlock>| {
            last.map_or(at + (end - start), |block| {
                block.new.end + (end - block.old.end)
            })
        };
        let ours = ours_at..side_end(ours_at, last_ours);
        let theirs = theirs_at..side_end(theirs_at, last_theirs);
        let kind = match (last_ours, last_theirs) {
            (Some(_), None) => RegionKind::Ours,
            (None, Some(_)) => RegionKind::Theirs,
            _ if ours_lines[ours.clone()] == theirs_lines[theirs.clone()] => RegionKind::Both,
            _ => RegionKind::Conflict,
        };
        (base_at, ours_at, theirs_at) = (end, ours.end, theirs.end);
        regions.push(Region {
            kind,
            base: start..end,
            ours,
            theirs,
        });
    }
    if base_at < base_len {
        let same = base_len - base_at;
        regions.push(Region {
            kind: RegionKind::Same,
            base: base_at..base_len,
            ours: ours_at..ours_at + same,
            theirs: theirs_at..theirs_at + same,
        });
    }
    regions
}

/// What stopped at the conflicts, which says how to finish once they are resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Finished by committing.
    Merge,
    /// Finished by continuing the rebase.
    Rebase,
    /// Finished by continuing the revert (`git revert --continue`).
    Revert,
    /// Finished by continuing the cherry-pick.
    CherryPick,
    /// Unstashed local changes (after Update Project or Smart Checkout): nothing to finish.
    Other,
}

pub fn operation(root: &Path) -> Operation {
    let exists = |name: &str| git_path(root, name).is_some_and(|path| path.exists());
    if exists("rebase-merge") || exists("rebase-apply") {
        Operation::Rebase
    } else if exists("REVERT_HEAD") {
        Operation::Revert
    } else if exists("CHERRY_PICK_HEAD") {
        Operation::CherryPick
    } else if exists("MERGE_HEAD") {
        Operation::Merge
    } else {
        Operation::Other
    }
}

/// Where git keeps its file `name`.
fn git_path(root: &Path, name: &str) -> Option<PathBuf> {
    let path = run(root, &["rev-parse", "--git-path", name]).ok()?;
    Some(root.join(String::from_utf8_lossy(&path).trim()))
}

/// The names of what is being put together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sides {
    pub yours: String,
    pub theirs: String,
    /// `merging feature into main`.
    pub what: String,
}

pub fn sides(root: &Path) -> Sides {
    let text = |args: &[&str]| {
        let output = run(root, args).unwrap_or_default();
        String::from_utf8_lossy(&output).trim().to_string()
    };
    let short = |revision: &str| text(&["rev-parse", "--short=8", revision]);
    // the branch at a commit, else its hash
    let name = |revision: &str| {
        let format = "--format=%(refname:short)";
        let at = format!("--points-at={revision}");
        let found = text(&[
            "for-each-ref",
            "--count=1",
            &at,
            format,
            "refs/heads",
            "refs/remotes",
        ]);
        if found.is_empty() {
            short(revision)
        } else {
            found
        }
    };
    let on = match text(&["rev-parse", "--abbrev-ref", "HEAD"]) {
        branch if branch == "HEAD" => short("HEAD"),
        branch => branch,
    };
    let (yours, theirs, what) = match operation(root) {
        Operation::Merge => {
            let theirs = name("MERGE_HEAD");
            let what = format!("merging {theirs} into {on}");
            (on, theirs, what)
        }
        Operation::Rebase => {
            let read = |file: &str| {
                let kept = ["rebase-merge", "rebase-apply"].iter().find_map(|folder| {
                    std::fs::read_to_string(git_path(root, &format!("{folder}/{file}"))?).ok()
                });
                kept.unwrap_or_default().trim().to_string()
            };
            let yours = read("head-name");
            let yours = yours.trim_start_matches("refs/heads/").to_string();
            let theirs = name(&read("onto"));
            let what = format!("rebasing {yours} onto {theirs}");
            (yours, theirs, what)
        }
        Operation::CherryPick => {
            let theirs = short("CHERRY_PICK_HEAD");
            let what = format!("cherry-picking {theirs} onto {on}");
            (on, theirs, what)
        }
        Operation::Revert => {
            let commit = short("REVERT_HEAD");
            let what = format!("reverting {commit} on {on}");
            (on, format!("without {commit}"), what)
        }
        Operation::Other => {
            let what = format!("putting your changes back on {on}");
            (on, "your changes".to_string(), what)
        }
    };
    Sides {
        yours,
        theirs,
        what,
    }
}

/// What is in conflict in a file: `2 conflicts`, or which side deleted it.
pub fn describe(root: &Path, path: &Path) -> String {
    let (ours, theirs) = stages(root);
    let listed = relative(root, path)
        .ok()
        .and_then(|relative| run(root, &["ls-files", "-u", "--", &relative]).ok())
        .unwrap_or_default();
    let listed = String::from_utf8_lossy(&listed);
    let has = |stage: u8| {
        let mut stages = listed.lines().map(|line| line.split_whitespace().nth(2));
        stages.any(|found| found == Some(&stage.to_string()))
    };
    if !has(ours) {
        return "deleted in yours".to_string();
    }
    if !has(theirs) {
        return "deleted in theirs".to_string();
    }
    match versions(root, path) {
        Ok(versions) => {
            let regions = regions(&versions.base, &versions.ours, &versions.theirs);
            let conflicts = regions.iter().filter(|it| it.kind == RegionKind::Conflict);
            counted(conflicts.count(), "conflict")
        }
        Err(_) => "binary".to_string(),
    }
}

/// The three versions of a conflicted file: the common base, yours and theirs (empty where a
/// side has none, as when one side deleted it). During a rebase git calls the branch being
/// rebased "theirs"; here yours is always your work.
pub struct Versions {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    /// Which conflict they are of: git's entries for the file.
    pub conflict: String,
}

/// Which git stage holds yours and which theirs: 2 and 3, swapped during a rebase.
fn stages(root: &Path) -> (u8, u8) {
    if operation(root) == Operation::Rebase {
        (3, 2)
    } else {
        (2, 3)
    }
}

pub fn versions(root: &Path, path: &Path) -> Result<Versions, String> {
    let relative = relative(root, path)?;
    let (ours, theirs) = stages(root);
    if unmerged(root, &relative)?
        .iter()
        .any(|entry| !entry.is_text)
    {
        return Err("A link: accept a side instead".to_string());
    }
    let stage = |number: u8| -> Result<String, String> {
        let text = run(root, &["show", &format!(":{number}:{relative}")]).unwrap_or_default();
        String::from_utf8(text).map_err(|_| "Binary file: accept a side instead".to_string())
    };
    Ok(Versions {
        base: stage(1)?,
        ours: stage(ours)?,
        theirs: stage(theirs)?,
        conflict: conflict_of(root, &relative)?,
    })
}

/// Git's entries for the file at `relative`, with an object id for each side.
fn conflict_of(root: &Path, relative: &str) -> Result<String, String> {
    run(root, &["ls-files", "-u", "--", relative])
        .map(|listed| String::from_utf8_lossy(&listed).into_owned())
        .map_err(|error| error.to_string())
}

/// An error when the file at `path` is not in the `conflict` any more that its
/// [versions](Versions) were read from.
pub fn is_still(root: &Path, path: &Path, conflict: &str) -> Result<(), String> {
    if conflict_of(root, &relative(root, path)?)? == conflict {
        return Ok(());
    }
    Err("this conflict is another one now; leave with q and open it again".to_string())
}

/// One side of a conflicted file, as git's index has it.
struct Unmerged {
    /// 1 for the base, 2 and 3 for the sides.
    stage: u8,
    /// Whether it is a file, not a link or a submodule.
    is_text: bool,
}

/// The sides of the conflict in the file at `relative`; an error when it has none any more.
fn unmerged(root: &Path, relative: &str) -> Result<Vec<Unmerged>, String> {
    let entries: Vec<Unmerged> = conflict_of(root, relative)?
        .lines()
        .filter_map(|line| {
            // mode, object, stage, then the name after a tab
            let mut fields = line.split_whitespace();
            let is_text = fields.next()?.starts_with("100");
            let stage = fields.nth(1)?.parse().ok()?;
            Some(Unmerged { stage, is_text })
        })
        .collect();
    if entries.is_empty() {
        return Err(format!("{relative} has no conflict any more"));
    }
    Ok(entries)
}

/// Accept Yours / Accept Theirs: the whole file from that side (or its deletion), resolved.
pub fn accept(root: &Path, path: &Path, yours: bool) -> Result<(), String> {
    let relative = relative(root, path)?;
    let (ours, theirs) = stages(root);
    let stage = if yours { ours } else { theirs };
    let entries = unmerged(root, &relative)?;
    let result = if entries.iter().any(|entry| entry.stage == stage) {
        // git writes it, as it does any file: a link comes back as one
        let side = if stage == 2 { "--ours" } else { "--theirs" };
        run(root, &["checkout", side, "--", &relative])
            .and_then(|_| run(root, &["add", "--", &relative]))
    } else {
        run(root, &["rm", "-q", "--", &relative])
    };
    result.map(drop).map_err(|error| error.to_string())
}

/// Whether the file still has the lines git marks a conflict with.
pub fn has_markers(path: &Path) -> bool {
    let text = std::fs::read(path).unwrap_or_default();
    let mut lines = text.split(|&byte| byte == b'\n');
    lines.any(|line| line.starts_with(b"<<<<<<< "))
        && lines.any(|line| line.starts_with(b">>>>>>> "))
}

/// Saves a merged text as the file's resolution.
pub fn resolve(root: &Path, path: &Path, text: &str) -> Result<(), String> {
    let relative = relative(root, path)?;
    let entries = unmerged(root, &relative)?;
    let is_link = std::fs::symlink_metadata(path).is_ok_and(|it| it.is_symlink());
    if is_link || entries.iter().any(|entry| !entry.is_text) {
        return Err("a link: accept a side instead".to_string());
    }
    std::fs::write(path, text).map_err(|error| error.to_string())?;
    run(root, &["add", "--", &relative])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Continue Rebase: the next commit is replayed, which can stop at new conflicts.
pub fn continue_rebase(root: &Path) -> Result<(), String> {
    // the commit message is kept as it was: no editor to open
    run(root, &["-c", "core.editor=true", "rebase", "--continue"])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Makes the commit a cherry-pick stopped at, now that its conflicts are resolved; when they
/// were resolved to what is here already, there is none to make.
pub fn continue_pick(root: &Path) -> Result<(), String> {
    let is_empty = run(root, &["diff", "--cached", "--quiet"]).is_ok();
    let step = if is_empty { "--skip" } else { "--continue" };
    // the commit message is kept as it was: no editor to open
    run(root, &["-c", "core.editor=true", "cherry-pick", step])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Abort: the merge or rebase is undone, back to before it started.
pub fn abort(root: &Path) -> Result<(), String> {
    let args: &[&str] = match operation(root) {
        Operation::Rebase => &["rebase", "--abort"],
        Operation::Revert => &["revert", "--abort"],
        Operation::CherryPick => &["cherry-pick", "--abort"],
        Operation::Merge => &["merge", "--abort"],
        Operation::Other => return Err("Nothing to abort".to_string()),
    };
    run(root, args).map(drop).map_err(|error| error.to_string())
}

/// The merge's prepared commit message, for the Commit dialog.
pub fn merge_message(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(git_path(root, "MERGE_MSG")?).ok()?;
    let lines: Vec<&str> = text.lines().filter(|line| !line.starts_with('#')).collect();
    Some(lines.join("\n").trim().to_string())
}

fn relative(root: &Path, path: &Path) -> Result<String, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "the file is outside the repository".to_string())?;
    let relative = super::git_path(relative).map_err(|error| error.to_string())?;
    Ok(relative.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::branch;
    use crate::git::history;
    use crate::testing::{TempDir, commit_all, git_repository};

    fn kinds(base: &str, ours: &str, theirs: &str) -> Vec<(RegionKind, Range<usize>)> {
        regions(base, ours, theirs)
            .into_iter()
            .map(|region| (region.kind, region.base))
            .collect()
    }

    #[test]
    fn changes_on_one_side_merge_and_clashing_ones_conflict() {
        let base = "a\nb\nc\nd\ne\nf\ng\n";
        use RegionKind::*;
        assert_eq!(
            kinds(base, "A\nb\nc\nd\ne\nf\ng\n", "a\nb\nc\nd\ne\nf\nG\n"),
            [(Ours, 0..1), (Same, 1..6), (Theirs, 6..7)]
        );
        assert_eq!(
            kinds(base, "a\nb\nC1\nd\ne\nf\ng\n", "a\nb\nC2\nd\ne\nf\ng\n"),
            [(Same, 0..2), (Conflict, 2..3), (Same, 3..7)]
        );
        assert_eq!(
            kinds(base, "a\nb\nX\nd\ne\nf\ng\n", "a\nb\nX\nd\ne\nf\ng\n"),
            [(Same, 0..2), (Both, 2..3), (Same, 3..7)]
        );
        // an insertion on one side and an edit of the next line on the other touch
        let regions = regions(base, "a\nnew\nb\nc\nd\ne\nf\ng\n", "a\nB\nc\nd\ne\nf\ng\n");
        assert_eq!(regions[1].kind, Conflict);
        assert_eq!(
            (regions[1].ours.clone(), regions[1].theirs.clone()),
            (1..3, 1..2)
        );
    }

    #[test]
    fn regions_keep_every_side_in_step() {
        let base = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let ours = "1\nnew\n2\n3\n4\n5\n6\n7\n8\n";
        let theirs = "1\n2\n3\n4\n5\n7\n8\nend\n";
        let regions = regions(base, ours, theirs);
        let last = regions.last().unwrap();
        assert_eq!(last.ours.end, ours.lines().count());
        assert_eq!(last.theirs.end, theirs.lines().count());
        for pair in regions.windows(2) {
            assert_eq!(pair[0].base.end, pair[1].base.start);
            assert_eq!(pair[0].ours.end, pair[1].ours.start);
            assert_eq!(pair[0].theirs.end, pair[1].theirs.start);
        }
    }

    fn conflicted(name: &str) -> TempDir {
        let dir = git_repository(name, &[("a.txt", "a\nb\nc\n")]);
        let commit = |dir: &Path, message: &str| {
            run(
                dir,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.com",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-qam",
                    message,
                ],
            )
            .unwrap();
        };
        branch::new_branch(&dir, "other", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
        commit(&dir, "theirs");
        run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
        commit(&dir, "yours");
        assert!(branch::merge(&dir, "other").is_err());
        dir
    }

    /// A repository whose last-but-one commit cannot be reverted cleanly: the revert stopped at
    /// conflicts, and with it the commit it wanted to undo.
    fn conflicted_revert(name: &str) -> (TempDir, String) {
        let dir = git_repository(name, &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
        commit_all(&dir, "added a line");
        let added = String::from_utf8(run(&dir, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n").unwrap();
        commit_all(&dir, "and another");
        assert!(history::revert(&dir, added.trim()).is_err());
        (dir, added.trim().to_string())
    }

    #[test]
    fn a_revert_stops_at_conflicts_and_is_finished_without_a_commit_when_resolved() {
        let (dir, _) = conflicted_revert("revert-continue");
        assert_eq!(operation(&dir), Operation::Revert);

        resolve(&dir, &dir.join("a.txt"), "1\n3\n").unwrap();
        let message = history::finish_revert(&dir).unwrap();

        assert_eq!(operation(&dir), Operation::Other);
        assert!(message.starts_with("Revert \"added a line\""), "{message}");
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "1\n3\n",
            "the resolved text stays"
        );
        let subjects = String::from_utf8(run(&dir, &["log", "--format=%s"]).unwrap()).unwrap();
        assert!(!subjects.contains("Revert"), "{subjects}");
        let changes = String::from_utf8(run(&dir, &["status", "--porcelain"]).unwrap()).unwrap();
        assert!(changes.contains("a.txt"), "left to commit: {changes}");
    }

    #[test]
    fn a_revert_stopped_at_conflicts_can_be_aborted() {
        let (dir, _) = conflicted_revert("revert-abort");

        abort(&dir).unwrap();

        assert_eq!(operation(&dir), Operation::Other);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "1\n2\n3\n",
            "nothing changed"
        );
        let subjects = String::from_utf8(run(&dir, &["log", "--format=%s"]).unwrap()).unwrap();
        assert!(!subjects.contains("Revert"), "{subjects}");
    }

    #[test]
    fn a_conflicted_file_shows_its_three_versions_and_can_be_resolved() {
        let dir = conflicted("versions");
        let path = dir.join("a.txt");
        assert_eq!(operation(&dir), Operation::Merge);
        assert_eq!(
            crate::git::conflicted_files(&dir),
            std::slice::from_ref(&path)
        );
        let versions = versions(&dir, &path).unwrap();
        assert_eq!(
            (
                versions.base.as_str(),
                versions.ours.as_str(),
                versions.theirs.as_str()
            ),
            ("a\nb\nc\n", "a\nYOURS\nc\n", "a\nTHEIRS\nc\n")
        );
        assert!(
            merge_message(&dir)
                .unwrap()
                .starts_with("Merge branch 'other'")
        );

        resolve(&dir, &path, "a\nYOURS\nTHEIRS\nc\n").unwrap();
        assert!(crate::git::conflicted_files(&dir).is_empty());
        abort(&dir).unwrap();
        assert_eq!(operation(&dir), Operation::Other);
    }

    #[test]
    fn in_a_rebase_yours_is_still_your_work_and_it_continues() {
        let dir = git_repository("rebase", &[("a.txt", "a\nb\nc\n")]);
        let commit = |message: &str| {
            run(
                &dir,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.com",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-qam",
                    message,
                ],
            )
            .unwrap();
        };
        branch::new_branch(&dir, "topic", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "a\nTOPIC\nc\n").unwrap();
        commit("my work");
        run(&dir, &["checkout", "-q", "main"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\nMAIN\nc\n").unwrap();
        commit("upstream work");
        run(&dir, &["checkout", "-q", "topic"]).unwrap();
        assert_eq!(
            branch::rebase(&dir, "main"),
            Err(branch::BranchError::Conflicts)
        );
        assert_eq!(operation(&dir), Operation::Rebase);

        let path = dir.join("a.txt");
        let versions = versions(&dir, &path).unwrap();
        assert_eq!(
            versions.ours, "a\nTOPIC\nc\n",
            "yours: the branch being rebased"
        );
        assert_eq!(versions.theirs, "a\nMAIN\nc\n");
        accept(&dir, &path, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\nTOPIC\nc\n");
        continue_rebase(&dir).unwrap();
        assert_eq!(operation(&dir), Operation::Other);
    }

    #[test]
    fn accepting_a_side_takes_its_whole_file() {
        let dir = conflicted("accept");
        let path = dir.join("a.txt");
        accept(&dir, &path, false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\nTHEIRS\nc\n");
        assert!(crate::git::conflicted_files(&dir).is_empty());
    }

    #[test]
    fn a_link_in_conflict_is_restored_and_its_target_left_alone() {
        let dir = git_repository("merge-link", &[("a.txt", "a\n")]);
        let outside = TempDir::new("merge-link-outside");
        for name in ["base", "ours", "theirs"] {
            std::fs::write(outside.join(name), "precious\n").unwrap();
        }
        let link = dir.join("link");
        let point_at = |name: &str| {
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(outside.join(name), &link).unwrap();
            run(&dir, &["add", "link"]).unwrap();
            commit_all(&dir, name);
        };
        point_at("base");
        branch::new_branch(&dir, "other", "main").unwrap();
        point_at("theirs");
        run(&dir, &["checkout", "-q", "main"]).unwrap();
        point_at("ours");
        assert!(branch::merge(&dir, "other").is_err());
        assert!(versions(&dir, &link).is_err(), "no text to merge");
        assert!(resolve(&dir, &link, "text").is_err());
        accept(&dir, &link, false).unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), outside.join("theirs"));
        for name in ["base", "ours", "theirs"] {
            let text = std::fs::read_to_string(outside.join(name)).unwrap();
            assert_eq!(text, "precious\n", "{name}");
        }
    }

    #[test]
    fn a_conflict_resolved_elsewhere_is_left_as_it_is() {
        let dir = conflicted("resolved-elsewhere");
        let file = dir.join("a.txt");
        std::fs::write(&file, "by hand\n").unwrap();
        run(&dir, &["add", "a.txt"]).unwrap();
        assert!(accept(&dir, &file, true).is_err());
        assert!(resolve(&dir, &file, "old choice\n").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "by hand\n");
    }
}
