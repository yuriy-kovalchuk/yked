//! Talking to remotes: Update Project (fetch, put local changes away, merge
//! or rebase, bring them back), Push and Fetch. They run on a worker thread and report git's
//! progress lines as they come; git never gets the terminal to ask for a password.

use std::io::{self, Read};
use std::path::Path;
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, Sender};

use super::{git, run};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Update,
    Push,
    Fetch,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Operation::Update => "Update Project",
            Operation::Push => "Push",
            Operation::Fetch => "Fetch",
        }
    }
}

/// How an operation ended, in words for the message line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(String),
    /// Stopped at conflicts, which are now to be resolved.
    Conflicts(String),
    Failed(String),
}

pub enum Event {
    Progress(String),
    Finished(Outcome),
}

/// An operation running in the background.
pub struct Task {
    /// What runs, for the message line: "Push", "Commit", ...
    pub label: &'static str,
    /// git's latest progress line.
    pub progress: String,
    events: Receiver<Event>,
}

impl Task {
    pub fn start(root: &Path, operation: Operation) -> Self {
        let root = root.to_path_buf();
        Self::spawn(operation.label(), move |sender| match operation {
            Operation::Update => update(&root, sender),
            Operation::Push => push(&root, sender),
            Operation::Fetch => fetch(&root, sender),
        })
    }

    /// Runs `work` on a worker thread; it may send progress lines on the way.
    pub fn spawn(
        label: &'static str,
        work: impl FnOnce(&Sender<Event>) -> Outcome + Send + 'static,
    ) -> Self {
        let (sender, events) = mpsc::channel();
        std::thread::spawn(move || {
            let outcome = work(&sender);
            // nobody listens once the session has gone
            let _ = sender.send(Event::Finished(outcome));
        });
        Self {
            label,
            progress: String::new(),
            events,
        }
    }

    /// Takes in what came; the outcome once it has ended.
    pub fn poll(&mut self) -> Option<Outcome> {
        for event in self.events.try_iter() {
            match event {
                Event::Progress(line) => self.progress = line,
                Event::Finished(outcome) => return Some(outcome),
            }
        }
        None
    }

    /// Waits for the end, for tests.
    #[cfg(test)]
    pub fn wait(mut self) -> Outcome {
        loop {
            match self.events.recv() {
                Ok(Event::Finished(outcome)) => return outcome,
                Ok(Event::Progress(line)) => self.progress = line,
                Err(_) => return Outcome::Failed("the task stopped".to_string()),
            }
        }
    }
}

/// Update Project: fetch, put local changes away, merge (or rebase, when git's `pull.rebase`
/// says so) the upstream branch, and bring the changes back.
fn update(root: &Path, progress: &Sender<Event>) -> Outcome {
    let Some(upstream) = upstream(root).filter(|name| super::revision(name).is_ok()) else {
        return Outcome::Failed(format!(
            "Update Project: '{}' follows no remote branch; push it first",
            current_branch(root)
        ));
    };
    if let Err(error) = streaming(root, &["fetch", "--progress"], progress) {
        return Outcome::Failed(format!("Update Project: {}", explain(&error)));
    }
    let before = head(root);
    let has_local_changes = run(root, &["status", "--porcelain", "--untracked-files=no"])
        .is_ok_and(|changes| !changes.is_empty());
    if has_local_changes {
        let message = "yked: local changes during Update Project";
        if let Err(error) = run(root, &["stash", "push", "-m", message]) {
            return Outcome::Failed(format!("Update Project: {error}"));
        }
    }
    let integrate: &[&str] = if is_rebase(root) {
        &["rebase", &upstream]
    } else {
        &["merge", "--no-edit", &upstream]
    };
    if let Err(error) = run(root, integrate) {
        if super::conflicted_files(root).is_empty() {
            return Outcome::Failed(format!("Update Project: {}", explain(&error)));
        }
        let kept = if has_local_changes {
            " (your local changes are kept in the stash)"
        } else {
            ""
        };
        return Outcome::Conflicts(format!(
            "Update Project stopped at conflicts with {upstream}: resolve them{kept}"
        ));
    }
    if has_local_changes && run(root, &["stash", "pop"]).is_err() {
        return Outcome::Conflicts(
            "Updated, but your local changes clash with it: resolve the conflicts".to_string(),
        );
    }
    let count = commits_between(root, &before, "HEAD");
    Outcome::Done(match count {
        0 => "Update Project: already up to date".to_string(),
        count => format!("Updated: {count} {} from {upstream}", commits(count)),
    })
}

/// Push: the current branch to its upstream; a branch with none goes to `origin` (or the only
/// remote) and follows it from then on.
fn push(root: &Path, progress: &Sender<Event>) -> Outcome {
    let branch = current_branch(root);
    let (args, target): (Vec<String>, String) = match upstream(root) {
        Some(upstream) => (vec!["push".into(), "--progress".into()], upstream),
        None => {
            let Some(remote) = default_remote(root) else {
                return Outcome::Failed("Push: the repository has no remote".to_string());
            };
            let target = format!("{remote}/{branch}");
            let args = ["push", "--progress", "-u", &remote, &branch].map(String::from);
            (args.to_vec(), target)
        }
    };
    let is_new = !target_exists(root, &target);
    let count = commits_between(root, &target, "HEAD");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match streaming(root, &args, progress) {
        Err(error) if is_rejected(&error) => Outcome::Failed(format!(
            "Push rejected: {target} has commits you don't have; Update Project first"
        )),
        Err(error) => Outcome::Failed(format!("Push: {}", explain(&error))),
        Ok(_) if is_new => Outcome::Done(format!("Pushed '{branch}' to {target}")),
        Ok(_) if count == 0 => Outcome::Done("Push: everything is up to date".to_string()),
        Ok(_) => Outcome::Done(format!("Pushed {count} {} to {target}", commits(count))),
    }
}

/// Fetch: every remote's branches, gone ones pruned.
fn fetch(root: &Path, progress: &Sender<Event>) -> Outcome {
    match streaming(root, &["fetch", "--all", "--prune", "--progress"], progress) {
        Err(error) => Outcome::Failed(format!("Fetch: {}", explain(&error))),
        Ok(_) => Outcome::Done(match upstream(root) {
            Some(upstream) => match commits_between(root, "HEAD", &upstream) {
                0 => "Fetched: up to date".to_string(),
                count => format!("Fetched: {count} new {} on {upstream}", commits(count)),
            },
            None => "Fetched".to_string(),
        }),
    }
}

/// Runs git, sending each progress line (git redraws them with `\r`) as it comes; its output,
/// or the error with all it said.
fn streaming(root: &Path, args: &[&str], progress: &Sender<Event>) -> io::Result<String> {
    let mut command = git(root, args);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // never prompt in the terminal yked draws on: ssh in batch mode, unless set up otherwise
    let has_own_ssh = std::env::var_os("GIT_SSH_COMMAND").is_some()
        || run(root, &["config", "core.sshCommand"]).is_ok_and(|value| !value.is_empty());
    if !has_own_ssh {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    let mut child = command.spawn()?;
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let mut said = String::new();
    let mut chunk = [0; 1024];
    loop {
        let read = stderr.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        said.push_str(&String::from_utf8_lossy(&chunk[..read]));
        let latest = said
            .split(['\r', '\n'])
            .rev()
            .find(|line| !line.trim().is_empty());
        if let Some(line) = latest {
            // nobody listens once the session has gone
            let _ = progress.send(Event::Progress(line.trim().to_string()));
        }
    }
    let output = child.wait_with_output()?;
    if output.status.success() {
        Ok(said)
    } else {
        Err(io::Error::other(said))
    }
}

/// The line of git's words that says what went wrong.
fn explain(error: &io::Error) -> String {
    let message = error.to_string();
    let lines: Vec<&str> = message
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines
        .iter()
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or(lines.last())
        .map_or(message.clone(), |line| {
            line.trim_start_matches("fatal: ")
                .trim_start_matches("error: ")
                .to_string()
        })
}

fn is_rejected(error: &io::Error) -> bool {
    let message = error.to_string();
    message.contains("[rejected]") || message.contains("non-fast-forward")
}

fn upstream(root: &Path) -> Option<String> {
    let output = run(
        root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .ok()?;
    Some(String::from_utf8_lossy(&output).trim().to_string())
}

fn current_branch(root: &Path) -> String {
    let output = run(root, &["branch", "--show-current"]).unwrap_or_default();
    String::from_utf8_lossy(&output).trim().to_string()
}

/// `origin`, or the only remote there is.
fn default_remote(root: &Path) -> Option<String> {
    let output = run(root, &["remote"]).ok()?;
    let output = String::from_utf8_lossy(&output);
    let remotes: Vec<&str> = output.lines().collect();
    remotes
        .iter()
        .find(|remote| **remote == "origin")
        .or(remotes.first())
        .map(|remote| remote.to_string())
}

fn is_rebase(root: &Path) -> bool {
    run(root, &["config", "--bool", "pull.rebase"])
        .is_ok_and(|value| String::from_utf8_lossy(&value).trim() == "true")
}

fn head(root: &Path) -> String {
    let output = run(root, &["rev-parse", "HEAD"]).unwrap_or_default();
    String::from_utf8_lossy(&output).trim().to_string()
}

fn target_exists(root: &Path, target: &str) -> bool {
    run(root, &["rev-parse", "--verify", "-q", target]).is_ok()
}

/// How many commits `to` has that `from` hasn't; 0 when either is unknown.
fn commits_between(root: &Path, from: &str, to: &str) -> usize {
    let range = format!("{from}..{to}");
    run(root, &["rev-list", "--count", &range])
        .ok()
        .and_then(|count| String::from_utf8_lossy(&count).trim().parse().ok())
        .unwrap_or(0)
}

fn commits(count: usize) -> &'static str {
    if count == 1 { "commit" } else { "commits" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{
        clean_up_remote as clean_up, git_repository, git_repository_with_remote as with_remote,
    };

    const IDENTITY: [&str; 6] = [
        "-c",
        "user.name=yked",
        "-c",
        "user.email=yked@example.com",
        "-c",
        "commit.gpgsign=false",
    ];

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let mut all = IDENTITY.to_vec();
        all.extend(args);
        String::from_utf8(run(dir, &all).unwrap()).unwrap()
    }

    fn task(root: &Path, operation: Operation) -> Outcome {
        Task::start(root, operation).wait()
    }

    #[test]
    fn update_brings_in_their_commits_and_keeps_local_changes() {
        let (mine, theirs) = with_remote("update");
        std::fs::write(theirs.join("a.txt"), "ONE\n2\n3\n").unwrap();
        git_in(&theirs, &["commit", "-qam", "theirs"]);
        git_in(&theirs, &["push", "-q"]);

        assert_eq!(
            task(&mine, Operation::Fetch),
            Outcome::Done("Fetched: 1 new commit on origin/main".into())
        );
        // a local edit elsewhere in the file survives the update
        std::fs::write(mine.join("a.txt"), "1\n2\nTHREE\n").unwrap();
        assert_eq!(
            task(&mine, Operation::Update),
            Outcome::Done("Updated: 1 commit from origin/main".into())
        );
        assert_eq!(
            std::fs::read_to_string(mine.join("a.txt")).unwrap(),
            "ONE\n2\nTHREE\n"
        );
        assert_eq!(
            task(&mine, Operation::Update),
            Outcome::Done("Update Project: already up to date".into())
        );
        clean_up(&mine);
    }

    #[test]
    fn local_changes_that_clash_stop_at_conflicts() {
        let (mine, theirs) = with_remote("update-clash");
        std::fs::write(theirs.join("a.txt"), "theirs\n2\n3\n").unwrap();
        git_in(&theirs, &["commit", "-qam", "theirs"]);
        git_in(&theirs, &["push", "-q"]);
        std::fs::write(mine.join("a.txt"), "mine\n2\n3\n").unwrap();
        assert!(matches!(
            task(&mine, Operation::Update),
            Outcome::Conflicts(_)
        ));
        clean_up(&mine);
    }

    #[test]
    fn push_sends_commits_sets_up_new_branches_and_is_rejected_when_behind() {
        let (mine, theirs) = with_remote("push");
        std::fs::write(mine.join("a.txt"), "mine\n").unwrap();
        git_in(&mine, &["commit", "-qam", "mine"]);
        assert_eq!(
            task(&mine, Operation::Push),
            Outcome::Done("Pushed 1 commit to origin/main".into())
        );
        assert_eq!(
            task(&mine, Operation::Push),
            Outcome::Done("Push: everything is up to date".into())
        );

        // a new branch gets an upstream on its first push
        git_in(&mine, &["checkout", "-q", "-b", "topic"]);
        assert_eq!(
            task(&mine, Operation::Push),
            Outcome::Done("Pushed 'topic' to origin/topic".into())
        );
        assert_eq!(upstream(&mine).as_deref(), Some("origin/topic"));

        // someone else pushed to main first
        git_in(&mine, &["checkout", "-q", "main"]);
        git_in(&theirs, &["pull", "-q"]);
        std::fs::write(theirs.join("b.txt"), "b\n").unwrap();
        git_in(&theirs, &["add", "b.txt"]);
        git_in(&theirs, &["commit", "-qm", "theirs"]);
        git_in(&theirs, &["push", "-q"]);
        std::fs::write(mine.join("c.txt"), "c\n").unwrap();
        git_in(&mine, &["add", "c.txt"]);
        git_in(&mine, &["commit", "-qm", "mine again"]);
        let Outcome::Failed(reason) = task(&mine, Operation::Push) else {
            panic!("rejected");
        };
        assert!(reason.starts_with("Push rejected"), "{reason}");
        clean_up(&mine);
    }

    #[test]
    fn a_branch_without_upstream_cannot_update() {
        let dir = git_repository("no-upstream", &[("a.txt", "a\n")]);
        assert_eq!(
            task(&dir, Operation::Update),
            Outcome::Failed(
                "Update Project: 'main' follows no remote branch; push it first".into()
            )
        );
        assert_eq!(
            task(&dir, Operation::Push),
            Outcome::Failed("Push: the repository has no remote".into())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
