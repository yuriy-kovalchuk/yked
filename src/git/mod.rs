//! Git, through the `git` command installed on the machine. `GitWatch` keeps the repository's
//! status fresh: a file watcher notices changes, a worker thread runs `git status`, and the
//! session picks up the result.

pub mod blame;
pub mod branch;
mod diff;
pub mod graph;
pub mod history;
pub mod log;
pub mod merge;
pub mod remote;
pub mod remotes;
mod status;
pub mod tag;
pub mod trust;

pub use diff::{
    ChangeBlock, ChangedChars, DiffLine, DiffLineKind, DiffRow, Hunk, HunkKind, LineChanges,
    LineId, RowKind, apply_lines, change_blocks, change_texts, changed_chars, line_counts,
    side_by_side, unified,
};
pub use status::{Change, FileStatus, Status};

use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// The file mode git records for an ordinary file.
const REGULAR_FILE: &str = "100644";

/// How long changes must settle before status is read again; a save or a build changes many
/// files at once.
const SETTLE: Duration = Duration::from_millis(200);

/// Runs `git args` in `dir`; its output, or what git said went wrong.
pub fn run(dir: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    run_in(dir, None, args, None)
}

/// Runs `git args` in `dir`, on `index` instead of the repository's own if given, with
/// `input` on its standard input if given.
fn run_in(
    dir: &Path,
    index: Option<&Path>,
    args: &[&str],
    input: Option<&str>,
) -> io::Result<Vec<u8>> {
    let mut command = git(dir, args);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    match input {
        None => output(command.output()?),
        Some(input) => run_with_input(command, input),
    }
}

/// Runs `command` with `input` on its stdin. The write runs on its own thread: a command
/// that fills its stdout pipe before reading stdin must not deadlock against this write.
fn run_with_input(mut command: Command, input: &str) -> io::Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let result = output(child.wait_with_output()?)?;
    writer.join().expect("the stdin writer thread ran")?;
    Ok(result)
}

fn git(dir: &Path, args: &[&str]) -> Command {
    // no optional locks: reading status must not rewrite the index, which would wake the
    // watcher again
    let mut command = Command::new("git");
    // git must never ask for a password in the terminal yked draws on
    command.env("GIT_TERMINAL_PROMPT", "0");
    if args.contains(&"--") {
        // a path is that file only: `[id].tsx` must not match `i.tsx` as a pattern would. Only
        // where paths are given: a commit's hooks would inherit it, and may use patterns
        command.env("GIT_LITERAL_PATHSPECS", "1");
    }
    command
        .arg("--no-optional-locks")
        // an opened repository's own config must not run a program on every status read
        .args(["-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(dir)
        .args(args);
    command
}

fn output(output: Output) -> io::Result<Vec<u8>> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        // most commands explain on stderr; merge and stash tell of conflicts on stdout
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let message = if stderr.is_empty() {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        } else {
            stderr
        };
        Err(io::Error::other(message))
    }
}

/// A branch or revision name taken from the repository, refused when git would read it as an
/// option (`--exec=…`, `--output=…`): such a branch can come with an ordinary clone.
pub fn revision(name: &str) -> io::Result<&str> {
    if name.starts_with('-') {
        return Err(io::Error::other(format!(
            "'{name}' starts with '-', which git would read as an option"
        )));
    }
    Ok(name)
}

/// `path` as an argument for git. One that isn't UTF-8 is refused: with its odd bytes replaced
/// it could name another file.
fn git_path(path: &Path) -> io::Result<&str> {
    path.to_str().ok_or_else(|| {
        let name = path.display();
        io::Error::other(format!("'{name}' has a name that is not UTF-8"))
    })
}

/// The top folder of the repository holding `dir`, if it is in one.
pub fn repository_root(dir: &Path) -> Option<PathBuf> {
    let output = run(dir, &["rev-parse", "--show-toplevel"]).ok()?;
    let root = String::from_utf8(output).ok()?;
    PathBuf::from(root.trim()).canonicalize().ok()
}

/// The status of the repository at `root`.
pub fn status(root: &Path) -> io::Result<Status> {
    let args = [
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=all",
        "--ignored=traditional",
    ];
    Ok(Status::parse(root, &run(root, &args)?))
}

/// A file to commit: its change, and for a partial commit the text to record instead of
/// what is on disk.
pub struct CommitFile<'a> {
    pub change: &'a Change,
    pub partial: Option<String>,
}

/// Commits exactly `files`: the commit is built in a temporary index from the
/// last commit plus these files, so other staged changes stay staged and partly committed
/// files keep their other edits on disk. `amend` rewrites the last commit; with no files it
/// only changes the message.
pub fn commit(root: &Path, message: &str, files: &[CommitFile], amend: bool) -> io::Result<()> {
    if merge::operation(root) == merge::Operation::Merge {
        // the merge's own changes are in the repository's index: the commit takes them all
        let index = None;
        return commit_with_index(root, index, message, files, amend);
    }
    // another yked can be committing in the same repository
    let name = format!("yked-commit-index-{}", std::process::id());
    let index_path = run(root, &["rev-parse", "--git-path", &name])?;
    let index = root.join(String::from_utf8_lossy(&index_path).trim());
    let result = commit_with_index(root, Some(&index), message, files, amend);
    // a failed commit (a hook said no) leaves nothing behind either
    let _ = std::fs::remove_file(&index);
    result
}

/// Commits `files` on `index`, a temporary one built from HEAD, or the repository's own
/// (None) when a merge is to be finished.
fn commit_with_index(
    root: &Path,
    index: Option<&Path>,
    message: &str,
    files: &[CommitFile],
    amend: bool,
) -> io::Result<()> {
    let relative = |path: &Path| -> io::Result<String> {
        let relative = path.strip_prefix(root).map_err(io::Error::other)?;
        git_path(relative).map(str::to_string)
    };
    let staged = |args: &[&str], input: Option<&str>| run_in(root, index, args, input);
    let has_commits = run(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok();
    match index {
        Some(_) if has_commits => staged(&["read-tree", "HEAD"], None).map(drop)?,
        Some(_) => staged(&["read-tree", "--empty"], None).map(drop)?,
        None => {}
    }
    let mut paths = Vec::new();
    for file in files {
        let path = relative(&file.change.path)?;
        let old = file.change.old_path.as_deref().map(relative).transpose()?;
        match &file.partial {
            None => {
                staged(&["add", "-A", "--", &path], None)?;
            }
            Some(text) => {
                let blob = run_in(root, None, &["hash-object", "-w", "--stdin"], Some(text))?;
                let blob = String::from_utf8_lossy(&blob).trim().to_string();
                // a renamed file is known by its old name so far
                let mut listing = vec!["ls-files", "-s", "--", path.as_str()];
                listing.extend(old.as_deref());
                let listed = staged(&listing, None)?;
                let listed = String::from_utf8_lossy(&listed);
                let mode = listed.split(' ').next().filter(|mode| !mode.is_empty());
                let entry = format!("{},{blob},{path}", mode.unwrap_or(REGULAR_FILE));
                staged(&["update-index", "--add", "--cacheinfo", &entry], None)?;
            }
        }
        // the old name goes, even if there is a new file by it: one that is not in this commit
        let is_chosen = |old: &str| files.iter().any(|it| it.change.path == root.join(old));
        if let Some(old) = old.as_deref().filter(|old| !is_chosen(old)) {
            staged(&["update-index", "--force-remove", "--", old], None)?;
        }
        paths.push(path);
        paths.extend(old);
    }
    let mut args = vec!["commit", "-F", "-"];
    if amend {
        args.push("--amend");
    }
    staged(&args, Some(message))?;
    // the real index catches up with the new commit for these files; the rest stays staged
    if index.is_some() && !paths.is_empty() {
        let mut args = vec!["reset", "-q", "--"];
        args.extend(paths.iter().map(String::as_str));
        run(root, &args)?;
    }
    Ok(())
}

/// Rolls `changes` back to the last commit, on disk and in the index: a modified or deleted
/// file gets its committed text back, an added one goes, a renamed one is back under its old
/// name.
pub fn roll_back(root: &Path, changes: &[Change]) -> io::Result<()> {
    let paths = changes
        .iter()
        .flat_map(|change| std::iter::once(&change.path).chain(&change.old_path))
        .map(|path| git_path(path.strip_prefix(root).unwrap_or(path)))
        .collect::<io::Result<Vec<&str>>>()?;
    let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
    args.extend(paths);
    run(root, &args).map(drop)
}

/// The files that the next commit changes as git's index has them, by full path.
pub fn staged_files(root: &Path) -> Vec<PathBuf> {
    let args = ["diff", "--cached", "--name-only", "--no-renames", "-z"];
    names(root, &run(root, &args).unwrap_or_default())
}

/// The files `listed` by git, each ending in a NUL.
fn names(root: &Path, listed: &[u8]) -> Vec<PathBuf> {
    listed
        .split(|&byte| byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| root.join(OsStr::from_bytes(name)))
        .collect()
}

/// Puts the local changes away in a new stash; false when git found none to put away (only
/// untracked files, say), as `stash pop` would then bring back an older stash.
fn stash(root: &Path, message: &str) -> io::Result<bool> {
    let newest = || run(root, &["rev-parse", "--verify", "-q", "refs/stash"]).ok();
    let before = newest();
    run(root, &["stash", "push", "-m", message])?;
    Ok(newest() != before)
}

/// The files with unresolved conflicts, by full path.
pub fn conflicted_files(root: &Path) -> Vec<PathBuf> {
    let args = ["diff", "--name-only", "--diff-filter=U", "-z"];
    names(root, &run(root, &args).unwrap_or_default())
}

/// The last commit's message, for amending it.
pub fn last_message(root: &Path) -> Option<String> {
    let output = run(root, &["log", "-1", "--format=%B"]).ok()?;
    Some(String::from_utf8_lossy(&output).trim_end().to_string())
}

/// The commit HEAD points at, in full.
pub fn head(root: &Path) -> io::Result<String> {
    let output = run(root, &["rev-parse", "HEAD"])?;
    Ok(String::from_utf8_lossy(&output).trim().to_string())
}

/// The repository's status, read again whenever its files change.
pub struct GitWatch {
    root: PathBuf,
    status: Option<Status>,
    results: Receiver<Status>,
    /// Kept so the watching goes on; dropping it stops the watcher and then the worker.
    _watcher: Option<RecommendedWatcher>,
}

impl GitWatch {
    /// Starts watching the repository holding `dir`; None outside a repository. The second
    /// value says why files can't be watched, if they can't (status is then read once).
    pub fn open(dir: &Path) -> Option<(Self, Option<String>)> {
        let root = repository_root(dir)?;
        let (refresh, requests) = mpsc::channel();
        let (sender, results) = mpsc::channel();
        refresh.send(()).ok()?;
        let watcher = watch(&root, refresh);
        let worker_root = root.clone();
        std::thread::spawn(move || read_on_request(&worker_root, &requests, &sender));
        let (watcher, error) = match watcher {
            Ok(watcher) => (Some(watcher), None),
            Err(error) => (None, Some(format!("git: can't watch files: {error}"))),
        };
        let watch = Self {
            root,
            status: None,
            results,
            _watcher: watcher,
        };
        Some((watch, error))
    }

    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Takes the newest status read: None when none came, else whether it changed. A read
    /// comes after files changed even when their status stays the same.
    pub fn poll(&mut self) -> Option<bool> {
        let newest = self.results.try_iter().last()?;
        let is_changed = self.status.as_ref() != Some(&newest);
        self.status = Some(newest);
        Some(is_changed)
    }

    /// Waits for the status read in progress, for tests.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Ok(status) = self.results.recv_timeout(Duration::from_secs(5)) {
            self.status = Some(status);
        }
        self.poll();
    }
}

fn watch(root: &Path, refresh: Sender<()>) -> notify::Result<RecommendedWatcher> {
    // the repository's ignore rules, as a snapshot per folder; a change inside an ignored
    // folder (a build writing `target/`) cannot change `git status`, so it must not read it
    let mut matchers = ignore_matchers(root);
    let watched = root.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // a file only read (as git status reads them all) is no change: counting it would
        // read status again and again
        let Ok(event) = event else { return };
        if event.kind.is_access() {
            return;
        }
        let mut is_a_change = false;
        for path in &event.paths {
            if is_ignore_file(path) {
                // the rules themselves changed: take them fresh from the disk
                matchers = ignore_matchers(&watched);
                is_a_change = true;
            } else if let Ok(relative) = path.strip_prefix(&watched) {
                let matcher = &mut matchers[0];
                if !matcher.matched(relative, path.is_dir()).is_ignore() {
                    is_a_change = true;
                }
            } else {
                is_a_change = true;
            }
        }
        if !is_a_change {
            return;
        }
        // nobody listens once the session has gone; nothing left to do then
        let _ = refresh.send(());
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    for folder in git_folders_outside(root) {
        watcher.watch(&folder, RecursiveMode::Recursive)?;
    }
    Ok(watcher)
}

/// Where git keeps the index, HEAD and branches when that is not under `root`: in a worktree
/// or a submodule, whose `.git` is a file naming a folder elsewhere.
fn git_folders_outside(root: &Path) -> Vec<PathBuf> {
    let output = run(root, &["rev-parse", "--git-common-dir", "--git-dir"]).unwrap_or_default();
    let mut folders: Vec<PathBuf> = Vec::new();
    for line in String::from_utf8_lossy(&output).lines() {
        // a worktree's own folder is usually inside the common one, watched with it
        if let Ok(folder) = root.join(line).canonicalize()
            && !folder.starts_with(root)
            && !folders.iter().any(|watched| folder.starts_with(watched))
        {
            folders.push(folder);
        }
    }
    folders
}

/// The ignore rules of `root` as path matchers; hidden files are no rule of git's, so they
/// stay in. Each matcher is a snapshot: rebuilt when an ignore file changes.
fn ignore_matchers(root: &Path) -> Vec<ignore::IncrementalIgnore> {
    ignore::WalkBuilder::new(root)
        .hidden(false)
        .build_matchers()
}

/// A file whose change can move what is ignored: `.gitignore`, `.ignore` and git's own
/// exclude file.
fn is_ignore_file(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(".gitignore" | ".ignore")
    ) || path.ends_with(".git/info/exclude")
}

/// Reads status each time it is asked to, until nobody asks or listens any more. Requests
/// that pile up while git runs, or come within SETTLE of each other, are served by one read.
fn read_on_request(root: &Path, requests: &Receiver<()>, results: &Sender<Status>) {
    while requests.recv().is_ok() {
        std::thread::sleep(SETTLE);
        while requests.try_recv().is_ok() {}
        // a failed read (a rebase holding the index) keeps the last status; the next change
        // reads again
        let Ok(status) = status(root) else {
            continue;
        };
        if results.send(status).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::git_repository as repository;

    #[test]
    fn a_command_that_fills_stdout_before_reading_stdin_does_not_deadlock() {
        // writes more than a pipe holds to stdout, then reads all of stdin; the stdin write
        // must run alongside the output read, or both sides block forever
        let mut command = Command::new("sh");
        command.args(["-c", "head -c 200000 /dev/zero; cat > /dev/null"]);
        let input = "x".repeat(200_000);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || sender.send(run_with_input(command, &input)));
        // a deadlock would hang the test forever; fail instead
        let result = receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("the command did not deadlock")
            .unwrap();
        assert_eq!(result.len(), 200_000);
    }

    #[test]
    fn status_of_a_real_repository() {
        let dir = repository("status", &[("kept.txt", "a\n"), ("changed.txt", "a\n")]);
        std::fs::write(dir.join("changed.txt"), "b\n").unwrap();
        std::fs::write(dir.join("new.txt"), "c\n").unwrap();

        let status = status(&dir).unwrap();
        assert_eq!(status.branch, "main");
        assert_eq!(
            status.of(&dir.join("changed.txt")),
            Some(FileStatus::Modified)
        );
        assert_eq!(status.of(&dir.join("new.txt")), Some(FileStatus::Untracked));
        assert_eq!(status.of(&dir.join("kept.txt")), None);
        assert_eq!(repository_root(&dir), Some(dir.to_path_buf()));
    }

    #[test]
    fn the_watch_reads_status_again_when_files_change() {
        let dir = repository("watch", &[("a.txt", "a\n")]);
        let (mut watch, error) = GitWatch::open(&dir).unwrap();
        assert_eq!(error, None);
        watch.wait();
        assert_eq!(watch.status().unwrap().of(&dir.join("a.txt")), None);

        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while watch.status().unwrap().of(&dir.join("a.txt")).is_none()
            && std::time::Instant::now() < deadline
        {
            watch.wait();
        }
        assert_eq!(
            watch.status().unwrap().of(&dir.join("a.txt")),
            Some(FileStatus::Modified)
        );
    }

    #[test]
    fn reading_status_is_not_a_change() {
        // git status opens the repository's folders, which the watcher hears of; if that
        // counted, every read would cause the next one, forever
        let dir = repository("quiet", &[("a.txt", "a\n")]);
        let (mut watch, _) = GitWatch::open(&dir).unwrap();
        watch.wait();
        std::thread::sleep(Duration::from_secs(1));
        watch.results.try_iter().count();
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(watch.results.try_iter().count(), 0);
    }

    #[test]
    fn changes_inside_an_ignored_folder_do_not_read_status() {
        let dir = repository(
            "ignored-folder",
            &[("a.txt", "a\n"), (".gitignore", "target/\n")],
        );
        let target = dir.join("target");
        std::fs::create_dir(&target).unwrap();
        for i in 0..500 {
            std::fs::write(target.join(format!("f{i}.o")), "x").unwrap();
        }
        let (mut watch, _) = GitWatch::open(&dir).unwrap();
        watch.wait();
        // a build's worth of writes inside the ignored folder
        for i in 0..500 {
            std::fs::write(target.join(format!("g{i}.o")), "y").unwrap();
        }
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(watch.results.try_iter().count(), 0);
        // a file git watches still reads status
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        watch.wait();
        assert_eq!(
            watch.status().unwrap().of(&dir.join("a.txt")),
            Some(FileStatus::Modified)
        );
        // and taking the rule away is felt at once: the matchers rebuild when the file changes
        std::fs::write(dir.join(".gitignore"), "other/\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        watch.results.try_iter().count();
        std::fs::write(target.join("h.o"), "z").unwrap();
        std::thread::sleep(Duration::from_secs(1));
        assert!(
            watch.results.try_iter().next().is_some(),
            "a change in target/ went unread after the rule was removed"
        );
    }

    fn commit_of(dir: &Path, names: &[&str], message: &str, amend: bool) {
        let status = status(dir).unwrap();
        let chosen: Vec<CommitFile> = status
            .changes()
            .iter()
            .filter(|change| names.iter().any(|name| change.path == dir.join(name)))
            .map(|change| CommitFile {
                change,
                partial: None,
            })
            .collect();
        commit(dir, message, &chosen, amend).unwrap();
    }

    fn committed_text(dir: &Path, name: &str) -> String {
        let text = run(dir, &["show", &format!("HEAD:{name}")]).unwrap();
        String::from_utf8(text).unwrap()
    }

    #[test]
    fn an_opened_repositorys_config_cannot_run_a_program_on_status() {
        use std::os::unix::fs::PermissionsExt;
        let dir = repository("fsmonitor", &[("a.txt", "a\n")]);
        let marker = dir.join(".git/ran");
        let hook = dir.join(".git/monitor.sh");
        let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
        std::fs::write(&hook, script).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        run(&dir, &["config", "core.fsmonitor", hook.to_str().unwrap()]).unwrap();
        status(&dir).unwrap();
        assert!(!marker.exists(), "core.fsmonitor ran");
    }

    #[test]
    fn rolling_back_restores_modified_deleted_added_and_renamed_files() {
        let dir = repository(
            "roll-back",
            &[("m.txt", "m\n"), ("d.txt", "d\n"), ("old.txt", "o\n")],
        );
        std::fs::write(dir.join("m.txt"), "changed\n").unwrap();
        std::fs::remove_file(dir.join("d.txt")).unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        run(&dir, &["add", "new.txt"]).unwrap();
        run(&dir, &["mv", "old.txt", "moved.txt"]).unwrap();
        let changes = status(&dir).unwrap().changes().to_vec();
        assert_eq!(changes.len(), 4);
        roll_back(&dir, &changes).unwrap();

        assert_eq!(status(&dir).unwrap().changes(), []);
        assert_eq!(std::fs::read_to_string(dir.join("m.txt")).unwrap(), "m\n");
        assert!(dir.join("d.txt").exists() && dir.join("old.txt").exists());
        assert!(!dir.join("new.txt").exists() && !dir.join("moved.txt").exists());
    }

    #[test]
    fn a_partial_commit_records_the_given_text_and_keeps_the_file_and_other_staging() {
        let dir = repository("partial", &[("a.txt", "1\n2\n3\n"), ("s.txt", "s\n")]);
        std::fs::write(dir.join("a.txt"), "ONE\n2\nTHREE\n").unwrap();
        std::fs::write(dir.join("s.txt"), "staged\n").unwrap();
        run(&dir, &["add", "s.txt"]).unwrap();
        let before = status(&dir).unwrap();
        let change = before
            .changes()
            .iter()
            .find(|change| change.path == dir.join("a.txt"))
            .unwrap();
        let file = CommitFile {
            change,
            partial: Some("ONE\n2\n3\n".to_string()),
        };
        commit(&dir, "Only the first line", &[file], false).unwrap();

        assert_eq!(committed_text(&dir, "a.txt"), "ONE\n2\n3\n");
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "ONE\n2\nTHREE\n",
            "the file on disk is untouched"
        );
        let after = status(&dir).unwrap();
        assert_eq!(after.of(&dir.join("a.txt")), Some(FileStatus::Modified));
        assert_eq!(
            committed_text(&dir, "s.txt"),
            "s\n",
            "not ticked, not committed"
        );
        let staged = run(&dir, &["diff", "--cached", "--name-only"]).unwrap();
        assert_eq!(String::from_utf8_lossy(&staged), "s.txt\n", "still staged");
    }

    #[test]
    fn commit_takes_only_the_chosen_files_and_adds_untracked_ones() {
        let dir = repository("commit", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        commit_of(
            &dir,
            &["a.txt", "new.txt"],
            "Change a\n\nand add new",
            false,
        );

        let status = status(&dir).unwrap();
        assert_eq!(status.of(&dir.join("a.txt")), None);
        assert_eq!(status.of(&dir.join("new.txt")), None);
        assert_eq!(status.of(&dir.join("b.txt")), Some(FileStatus::Modified));
        assert_eq!(
            last_message(&dir).as_deref(),
            Some("Change a\n\nand add new")
        );

        // amending with nothing chosen only rewrites the message
        commit_of(&dir, &[], "Change a, add new", true);
        assert_eq!(last_message(&dir).as_deref(), Some("Change a, add new"));
        let count = run(&dir, &["rev-list", "--count", "HEAD"]).unwrap();
        assert_eq!(String::from_utf8_lossy(&count).trim(), "2");
    }

    #[test]
    fn a_merge_is_committed_with_everything_it_brought() {
        let dir = repository("merge-commit", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
        let git_in = |args: &[&str]| {
            let mut all = vec![
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ];
            all.extend(args);
            run(&dir, &all).unwrap();
        };
        git_in(&["checkout", "-q", "-b", "other"]);
        std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
        std::fs::write(dir.join("b.txt"), "theirs b\n").unwrap();
        git_in(&["commit", "-qam", "theirs"]);
        git_in(&["checkout", "-q", "main"]);
        std::fs::write(dir.join("a.txt"), "ours\n").unwrap();
        git_in(&["commit", "-qam", "ours"]);
        assert!(branch::merge(&dir, "other").is_err());
        merge::resolve(&dir, &dir.join("a.txt"), "ours and theirs\n").unwrap();

        commit_of(&dir, &["a.txt"], "Merge other", false);
        let parents = run(&dir, &["rev-list", "--parents", "-n1", "HEAD"]).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&parents).split_whitespace().count(),
            3,
            "a merge commit"
        );
        assert_eq!(
            committed_text(&dir, "b.txt"),
            "theirs b\n",
            "with the merge's own change"
        );
        assert_eq!(committed_text(&dir, "a.txt"), "ours and theirs\n");
    }

    #[test]
    fn folders_outside_a_repository_have_no_watch() {
        assert!(GitWatch::open(Path::new("/")).is_none());
    }

    #[test]
    fn a_commit_in_another_terminal_is_noticed_in_a_worktree() {
        let dir = repository("worktree-watch", &[("a.txt", "a\n")]);
        // git keeps a worktree's index and HEAD in the main repository
        let place = crate::testing::TempDir::new("worktree-watch-tree");
        let tree = place.join("tree");
        let args = [
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            tree.to_str().unwrap(),
        ];
        run(&dir, &args).unwrap();
        std::fs::write(tree.join("a.txt"), "b\n").unwrap();
        let (mut watch, error) = GitWatch::open(&tree).unwrap();
        assert_eq!(error, None);
        watch.wait();
        assert_eq!(watch.status().unwrap().changes().len(), 1);

        crate::testing::commit_all(&tree, "from a terminal");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !watch.status().unwrap().changes().is_empty() {
            assert!(std::time::Instant::now() < deadline, "the status is stale");
            std::thread::sleep(Duration::from_millis(20));
            watch.poll();
        }
    }

    #[test]
    fn a_commit_hook_can_still_use_patterns() {
        use std::os::unix::fs::PermissionsExt;
        let dir = repository("hook-patterns", &[("a.txt", "a\n")]);
        let hook = dir.join(".git/hooks/pre-commit");
        std::fs::create_dir_all(dir.join(".git/hooks")).unwrap();
        // fails unless the pattern finds the file
        let script = "#!/bin/sh\ntest -n \"$(git ls-files -- '*.txt')\"\n";
        std::fs::write(&hook, script).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("a.txt"), "b\n").unwrap();
        let status = status(&dir).unwrap();
        let file = CommitFile {
            change: &status.changes()[0],
            partial: None,
        };
        commit(&dir, "with a hook", &[file], false).unwrap();
    }

    #[test]
    fn a_file_name_with_brackets_is_no_pattern() {
        let dir = repository("literal", &[("[id].tsx", "a\n"), ("i.tsx", "a\n")]);
        for name in ["[id].tsx", "i.tsx"] {
            std::fs::write(dir.join(name), "edited\n").unwrap();
        }
        let status = status(&dir).unwrap();
        let named = |change: &&Change| change.path.ends_with("[id].tsx");
        let change = status.changes().iter().find(named).unwrap();
        let file = CommitFile {
            change,
            partial: None,
        };
        commit(&dir, "one file", &[file], false).unwrap();
        let committed = run(&dir, &["show", "--name-only", "--format=", "HEAD"]).unwrap();
        assert_eq!(String::from_utf8_lossy(&committed).trim(), "[id].tsx");

        std::fs::write(dir.join("[id].tsx"), "again\n").unwrap();
        roll_back(&dir, std::slice::from_ref(change)).unwrap();
        let text = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(text("[id].tsx"), "edited\n");
        assert_eq!(text("i.tsx"), "edited\n", "the other file keeps its edits");
    }

    #[test]
    fn a_partial_commit_of_a_renamed_file_takes_the_old_one_away() {
        use std::os::unix::fs::PermissionsExt;
        let text: String = (1..40).map(|n| format!("line {n}\n")).collect();
        let dir = crate::testing::git_repository("partial-rename", &[("old.sh", &text)]);
        std::fs::set_permissions(dir.join("old.sh"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        run(&dir, &["add", "old.sh"]).unwrap();
        crate::testing::commit_all(&dir, "executable");
        run(&dir, &["mv", "old.sh", "new.sh"]).unwrap();
        std::fs::write(dir.join("new.sh"), format!("first\n{text}last\n")).unwrap();
        let change = Change {
            path: dir.join("new.sh"),
            old_path: Some(dir.join("old.sh")),
            status: FileStatus::Renamed,
        };
        let partial = Some(format!("first\n{text}"));
        let files = [CommitFile {
            change: &change,
            partial,
        }];
        commit(&dir, "partly", &files, false).unwrap();
        let listed = run(&dir, &["ls-tree", "-r", "HEAD"]).unwrap();
        let listed = String::from_utf8(listed).unwrap();
        assert!(!listed.contains("old.sh"), "{listed}");
        assert!(listed.starts_with("100755"), "{listed}");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_name_that_is_not_text_is_refused_rather_than_mistaken_for_another() {
        use std::os::unix::ffi::OsStrExt;
        let dir = crate::testing::git_repository("bad-name", &[("bad\u{fffd}", "a\n")]);
        std::fs::write(dir.join("bad\u{fffd}"), "mine\n").unwrap();
        let change = Change {
            path: dir.join(std::ffi::OsStr::from_bytes(b"bad\xff")),
            old_path: None,
            status: FileStatus::Modified,
        };
        assert!(roll_back(&dir, std::slice::from_ref(&change)).is_err());
        let text = std::fs::read_to_string(dir.join("bad\u{fffd}")).unwrap();
        assert_eq!(text, "mine\n");
    }

    #[test]
    fn a_rename_is_committed_without_what_is_at_the_old_name_now() {
        let text: String = (0..40).map(|line| format!("line {line}\n")).collect();
        for partial in [false, true] {
            let name = format!("rename-again-{partial}");
            let dir = repository(&name, &[("old.txt", &text)]);
            run(&dir, &["mv", "old.txt", "new.txt"]).unwrap();
            let edited = text.replace("line 1\n", "ONE\n");
            std::fs::write(dir.join("new.txt"), &edited).unwrap();
            std::fs::write(dir.join("old.txt"), "another\n").unwrap();
            let status = status(&dir).unwrap();
            let renamed = status.changes().iter().find(|it| it.old_path.is_some());
            let file = CommitFile {
                change: renamed.expect("git sees the rename"),
                partial: partial.then(|| edited.clone()),
            };
            commit(&dir, "Rename", &[file], false).unwrap();
            let files = run(&dir, &["ls-tree", "--name-only", "HEAD"]).unwrap();
            assert_eq!(String::from_utf8_lossy(&files), "new.txt\n");
            let old = std::fs::read_to_string(dir.join("old.txt")).unwrap();
            assert_eq!(old, "another\n");
        }
    }

    #[test]
    fn names_that_are_not_utf_8_stay_apart_in_conflicts() {
        use std::os::unix::ffi::OsStrExt;
        let odd = std::ffi::OsStr::from_bytes(b"a\xff.txt");
        let dir = repository("conflict-names", &[("b.txt", "b\n")]);
        if std::fs::write(dir.join(odd), "base\n").is_err() {
            return; // macOS has no such names
        }
        let side = |text: &str| {
            std::fs::write(dir.join(odd), text).unwrap();
            run(&dir, &["add", "-A"]).unwrap();
            crate::testing::commit_all(&dir, text);
        };
        side("base\n");
        branch::new_branch(&dir, "other", "main").unwrap();
        side("theirs\n");
        run(&dir, &["checkout", "-q", "main"]).unwrap();
        side("ours\n");
        assert!(branch::merge(&dir, "other").is_err());
        assert_eq!(conflicted_files(&dir), [dir.join(odd)]);
    }
}
