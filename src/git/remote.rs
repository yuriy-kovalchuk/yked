//! Talking to remotes: Update Project (fetch, put local changes away, merge
//! or rebase, bring them back), Push, Push Tags and Fetch. They run on a worker thread and
//! report git's progress lines as they come; git never gets the terminal to ask for a password.

use std::io::{self, Read};
use std::path::Path;
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, Sender};

use super::{git, merge, run};
use crate::text::counted;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Update,
    Push,
    /// Send the branch over what is on the remote: their new commits there go.
    ForcePush,
    /// Every tag, which Push deliberately does not send.
    PushTags,
    Fetch,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Operation::Update => "Update Project",
            Operation::Push => "Push",
            Operation::ForcePush => "Force Push",
            Operation::PushTags => "Push Tags",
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
            Operation::Push => push(&root, sender, false),
            Operation::ForcePush => push(&root, sender, true),
            Operation::PushTags => push_tags(&root, sender),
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
    let before = super::head(root).unwrap_or_default();
    let has_local_changes = run(root, &["status", "--porcelain", "--untracked-files=no"])
        .is_ok_and(|changes| !changes.is_empty());
    let mut is_stashed = false;
    if has_local_changes {
        match super::stash(root, "yked: local changes during Update Project") {
            Ok(stashed) => is_stashed = stashed,
            Err(error) => return Outcome::Failed(format!("Update Project: {error}")),
        }
    }
    let integrate: &[&str] = if is_rebase(root) {
        &["rebase", &upstream]
    } else {
        &["merge", "--no-edit", &upstream]
    };
    if let Err(error) = run(root, integrate) {
        let is_conflict = !super::conflicted_files(root).is_empty();
        // nothing was merged: the changes go back where they were, unless a rebase stopped
        // half way, where they do not belong
        let is_back = !is_conflict
            && merge::operation(root) == merge::Operation::Other
            && is_stashed
            && run(root, &["stash", "pop"]).is_ok();
        let kept = if is_stashed && !is_back {
            " (your local changes are kept in the stash)"
        } else {
            ""
        };
        if !is_conflict {
            return Outcome::Failed(format!("Update Project: {}{kept}", explain(&error)));
        }
        return Outcome::Conflicts(format!(
            "Update Project stopped at conflicts with {upstream}: resolve them{kept}"
        ));
    }
    if is_stashed && run(root, &["stash", "pop"]).is_err() {
        return Outcome::Conflicts(
            "Updated, but your local changes clash with it: resolve the conflicts".to_string(),
        );
    }
    let count = commits_between(root, &before, "HEAD");
    Outcome::Done(match count {
        0 => "Update Project: already up to date".to_string(),
        count => format!("Updated: {} from {upstream}", counted(count, "commit")),
    })
}

/// Push: the current branch to its upstream; a branch with none goes to `origin` (or the only
/// remote) and follows it from then on. `force` overwrites what is on the remote, but only if we
/// have seen it (`--force-with-lease`): a remote nobody fetched is not thrown away.
///
/// Git is told which branch goes where: by itself it sends every branch the remote has too, or
/// what the remote's `push` setting names.
fn push(root: &Path, progress: &Sender<Event>, force: bool) -> Outcome {
    let what = if force { "Force Push" } else { "Push" };
    let branch = current_branch(root);
    let followed = followed(root, &branch);
    let other = [&format!("branch.{branch}.pushRemote"), "remote.pushDefault"];
    let remote = match &followed {
        Some((remote, _)) => other
            .iter()
            .find_map(|key| config(root, key))
            .or(Some(remote.clone())),
        None => super::remotes::default_remote(root),
    };
    let Some(remote) = remote else {
        return Outcome::Failed("Push: the repository has no remote".to_string());
    };
    let (refspec, name) = match refspec(root, &branch, &remote) {
        Ok(found) => found,
        Err(error) => return Outcome::Failed(format!("{what}: {error}")),
    };
    let target = format!("{remote}/{name}");
    let mut args = vec!["push", "--progress"];
    args.extend(force.then_some("--force-with-lease"));
    args.extend(followed.is_none().then_some("-u"));
    args.extend([remote.as_str(), &refspec]);
    let is_new = !target_exists(root, &target);
    let count = commits_between(root, &target, "HEAD");
    match streaming(root, &args, progress) {
        Err(error) if is_rejected(&error) => Outcome::Failed(format!(
            "{what} rejected: {target} has commits you don't have; Update Project first"
        )),
        Err(error) => Outcome::Failed(format!("{what}: {}", explain(&error))),
        Ok(_) if is_new => Outcome::Done(format!("Pushed '{branch}' to {target}")),
        Ok(_) if count == 0 => Outcome::Done(format!("{what}: everything is up to date")),
        Ok(_) => Outcome::Done(format!("Pushed {} to {target}", counted(count, "commit"))),
    }
}

/// What sends `branch` to `remote`, and the name it gets there: its own, as a branch that
/// follows one of another name (`topic`, made from `origin/main`) is seldom meant to go over
/// that one. Git's `push.default` can say it is.
fn refspec(root: &Path, branch: &str, remote: &str) -> Result<(String, String), String> {
    let mut name = branch.to_string();
    let others = followed(root, branch).filter(|(from, other)| from == remote && other != branch);
    if let Some((_, other)) = others {
        match config(root, "push.default").as_deref() {
            Some("upstream" | "tracking") => name = other,
            Some("current") => {}
            _ => {
                return Err(format!(
                    "'{branch}' follows {remote}/{other}, a branch of another name; \
                     `git config push.default` says where such a one goes"
                ));
            }
        }
    }
    Ok((format!("refs/heads/{branch}:refs/heads/{name}"), name))
}

/// The remote and the branch on it that `branch` follows.
fn followed(root: &Path, branch: &str) -> Option<(String, String)> {
    let remote = config(root, &format!("branch.{branch}.remote"))?;
    let merge = config(root, &format!("branch.{branch}.merge"))?;
    Some((remote, merge.strip_prefix("refs/heads/")?.to_string()))
}

/// A setting of git's, when it is set.
fn config(root: &Path, key: &str) -> Option<String> {
    let value = run(root, &["config", key]).ok()?;
    let value = String::from_utf8_lossy(&value).trim().to_string();
    (!value.is_empty()).then_some(value)
}

/// Push every tag to the remote the branches go to; a separate operation, because Push sends
/// the branch only.
fn push_tags(root: &Path, progress: &Sender<Event>) -> Outcome {
    let Some(remote) = super::remotes::default_remote(root) else {
        return Outcome::Failed("Push Tags: the repository has no remote".to_string());
    };
    if super::revision(&remote).is_err() {
        return Outcome::Failed(format!("Push Tags: '{remote}' is not a name git accepts"));
    }
    let args = ["push", "--progress", remote.as_str(), "--tags"];
    pushed("Tags", &remote, streaming(root, &args, progress))
}

/// Fetch one remote in the background, as the Branches popup's Remotes ask.
pub fn fetch_remote(root: &Path, remote: &str) -> Task {
    let (root, remote) = (root.to_path_buf(), remote.to_string());
    Task::spawn("Fetch", move |progress| {
        let Some(remote) = super::revision(&remote).ok() else {
            return Outcome::Failed(format!("Fetch: '{remote}' is not a name git accepts"));
        };
        let args = ["fetch", "--progress", remote];
        match streaming(&root, &args, progress) {
            Ok(_) => Outcome::Done(format!("Fetched from '{remote}'")),
            Err(error) => Outcome::Failed(format!("Fetch '{remote}': {}", explain(&error))),
        }
    })
}

/// Push the current branch to one remote.
pub fn push_remote(root: &Path, remote: &str) -> Task {
    let (root, remote) = (root.to_path_buf(), remote.to_string());
    Task::spawn("Push", move |progress| {
        let Some(remote) = super::revision(&remote).ok() else {
            return Outcome::Failed(format!("Push: '{remote}' is not a name git accepts"));
        };
        let refspec = match refspec(&root, &current_branch(&root), remote) {
            Ok((refspec, _)) => refspec,
            Err(error) => return Outcome::Failed(format!("Push: {error}")),
        };
        let args = ["push", "--progress", remote, &refspec];
        pushed(
            "The current branch",
            remote,
            streaming(&root, &args, progress),
        )
    })
}

/// Send one tag to the remote the branch follows, or to the repository's remote.
pub fn push_tag(root: &Path, tag: &str) -> Task {
    let (root, tag) = (root.to_path_buf(), tag.to_string());
    Task::spawn("Push Tag", move |progress| {
        let Some(tag) = super::revision(&tag).ok() else {
            return Outcome::Failed(format!("Push Tag: '{tag}' is not a name git accepts"));
        };
        let reference = format!("refs/tags/{tag}");
        let args = ["push", "--progress", reference.as_str()];
        match send(&root, &args, progress) {
            Some((remote, result)) => pushed("Tag", &remote, result),
            None => Outcome::Failed("Push Tag: the repository has no remote".to_string()),
        }
    })
}

/// Take a branch off a remote; local branches that follow it stay.
pub fn delete_remote_branch(root: &Path, remote: &str, branch: &str) -> Task {
    let (root, remote, branch) = (root.to_path_buf(), remote.to_string(), branch.to_string());
    Task::spawn("Delete Branch", move |progress| {
        let (Ok(remote), Ok(branch)) = (super::revision(&remote), super::revision(&branch)) else {
            return Outcome::Failed(format!(
                "Delete Branch: '{branch}' is not a name git accepts"
            ));
        };
        let args = ["push", "--progress", remote, "--delete", branch];
        match streaming(&root, &args, progress) {
            Ok(_) => Outcome::Done(format!("'{branch}' taken off '{remote}'")),
            Err(error) => Outcome::Failed(format!(
                "Delete Branch '{branch}' on '{remote}': {}",
                explain(&error)
            )),
        }
    })
}

/// Forget a remote's branches that no longer exist there (asks the remote, so it runs in the
/// background like the others).
pub fn prune_remote(root: &Path, remote: &str) -> Task {
    let (root, remote) = (root.to_path_buf(), remote.to_string());
    Task::spawn("Prune", move |_| {
        match super::remotes::prune(&root, &remote) {
            Ok(()) => Outcome::Done(format!("Pruned '{remote}': gone branches forgotten")),
            Err(reason) => Outcome::Failed(format!("Prune '{remote}': {reason}")),
        }
    })
}

/// Push to the default remote, if there is one: its name with git's result, or None.
fn send(
    root: &Path,
    args: &[&str],
    progress: &Sender<Event>,
) -> Option<(String, io::Result<String>)> {
    let remote = super::remotes::default_remote(root)?;
    // a name read from the repository must not read to git as an option
    if super::revision(&remote).is_err() {
        return None;
    }
    let mut with_remote = args.to_vec();
    with_remote.insert(2, remote.as_str());
    let result = streaming(root, &with_remote, progress);
    Some((remote, result))
}

/// How a push to `remote` ended, in words for the message line.
fn pushed(what: &str, remote: &str, result: io::Result<String>) -> Outcome {
    match result {
        Ok(_) => Outcome::Done(format!("{what} sent to '{remote}'")),
        Err(error) => Outcome::Failed(format!("{what} to '{remote}': {}", explain(&error))),
    }
}

/// Fetch: every remote's branches, gone ones pruned.
fn fetch(root: &Path, progress: &Sender<Event>) -> Outcome {
    match streaming(root, &["fetch", "--all", "--prune", "--progress"], progress) {
        Err(error) => Outcome::Failed(format!("Fetch: {}", explain(&error))),
        Ok(_) => Outcome::Done(match upstream(root) {
            Some(upstream) => match commits_between(root, "HEAD", &upstream) {
                0 => "Fetched: up to date".to_string(),
                count => format!("Fetched: {} on {upstream}", counted(count, "new commit")),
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
fn is_rebase(root: &Path) -> bool {
    run(root, &["config", "--bool", "pull.rebase"])
        .is_ok_and(|value| String::from_utf8_lossy(&value).trim() == "true")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git_repository, git_repository_with_remote as with_remote};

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
    fn push_sends_the_branch_only_and_push_tags_sends_the_tags() {
        let (mine, _theirs) = with_remote("push-tags");
        let bare = mine.with_extension("remote.git");
        git_in(&mine, &["tag", "v1"]);
        std::fs::write(mine.join("a.txt"), "mine\n2\n3\n").unwrap();
        git_in(&mine, &["commit", "-qam", "mine"]);

        assert_eq!(
            task(&mine, Operation::Push),
            Outcome::Done("Pushed 1 commit to origin/main".into())
        );
        assert_eq!(
            git_in(&bare, &["tag", "-l"]).trim(),
            "",
            "Push leaves tags for Push Tags"
        );

        assert_eq!(
            task(&mine, Operation::PushTags),
            Outcome::Done("Tags sent to 'origin'".into())
        );
        assert_eq!(git_in(&bare, &["tag", "-l"]).trim(), "v1");
    }

    #[test]
    fn a_tag_is_sent_and_a_branch_taken_off_a_named_remote() {
        let (mine, _theirs) = with_remote("named-remote");
        let bare = mine.with_extension("remote.git");

        git_in(&mine, &["tag", "v1"]);
        assert_eq!(
            push_tag(&mine, "v1").wait(),
            Outcome::Done("Tag sent to 'origin'".into())
        );
        assert_eq!(git_in(&bare, &["tag", "-l"]).trim(), "v1");

        // a branch everyone can see, taken off again
        git_in(&mine, &["branch", "topic"]);
        git_in(&mine, &["push", "-q", "origin", "topic"]);
        assert_eq!(
            delete_remote_branch(&mine, "origin", "topic").wait(),
            Outcome::Done("'topic' taken off 'origin'".into())
        );
        assert_eq!(git_in(&bare, &["branch", "--list", "topic"]).trim(), "");

        // one named remote: fetch and push go there and only there
        assert_eq!(
            fetch_remote(&mine, "origin").wait(),
            Outcome::Done("Fetched from 'origin'".into())
        );
        std::fs::write(mine.join("a.txt"), "mine\n2\n3\n").unwrap();
        git_in(&mine, &["commit", "-qam", "mine"]);
        assert_eq!(
            push_remote(&mine, "origin").wait(),
            Outcome::Done("The current branch sent to 'origin'".into())
        );
        assert_eq!(
            prune_remote(&mine, "origin").wait(),
            Outcome::Done("Pruned 'origin': gone branches forgotten".into())
        );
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
    }

    #[test]
    fn an_update_that_fails_brings_the_local_changes_back() {
        let (mine, theirs) = with_remote("update-fails");
        std::fs::write(theirs.join("new.txt"), "theirs\n").unwrap();
        git_in(&theirs, &["add", "new.txt"]);
        git_in(&theirs, &["commit", "-qm", "theirs"]);
        git_in(&theirs, &["push", "-q"]);
        std::fs::write(mine.join("a.txt"), "mine\n2\n3\n").unwrap();
        // untracked, so it is not put away and stops the merge
        std::fs::write(mine.join("new.txt"), "mine\n").unwrap();
        for rebase in ["false", "true"] {
            git_in(&mine, &["config", "pull.rebase", rebase]);
            let outcome = task(&mine, Operation::Update);
            assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
            let text = std::fs::read_to_string(mine.join("a.txt")).unwrap();
            assert_eq!(text, "mine\n2\n3\n", "pull.rebase={rebase}");
            assert_eq!(git_in(&mine, &["stash", "list"]), "");
        }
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
    }

    #[test]
    fn a_force_push_overwrites_the_remote_once_its_new_commits_are_seen() {
        let (mine, theirs) = with_remote("force-push");
        let bare = mine.with_extension("remote.git");
        std::fs::write(theirs.join("b.txt"), "b\n").unwrap();
        git_in(&theirs, &["add", "b.txt"]);
        git_in(&theirs, &["commit", "-qm", "theirs"]);
        git_in(&theirs, &["push", "-q"]);
        std::fs::write(mine.join("a.txt"), "mine\n2\n3\n").unwrap();
        git_in(&mine, &["commit", "-qam", "mine"]);

        let Outcome::Failed(reason) = task(&mine, Operation::Push) else {
            panic!("a plain push is refused");
        };
        assert!(reason.starts_with("Push rejected"), "{reason}");

        // without having looked at the remote, git's lease protects their work
        let Outcome::Failed(reason) = task(&mine, Operation::ForcePush) else {
            panic!("a remote nobody fetched is not overwritten");
        };
        assert!(reason.starts_with("Force Push rejected"), "{reason}");

        // having seen it, forcing sends ours and their commit goes
        git_in(&mine, &["fetch", "-q"]);
        assert_eq!(
            task(&mine, Operation::ForcePush),
            Outcome::Done("Pushed 1 commit to origin/main".into())
        );
        let subjects = git_in(&bare, &["log", "--format=%s"]);
        assert!(subjects.contains("mine"), "{subjects}");
        assert!(!subjects.contains("theirs"), "{subjects}");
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
    }

    #[test]
    fn push_sends_the_current_branch_whatever_git_is_told_to_match() {
        let (mine, _theirs) = with_remote("push-matching");
        git_in(&mine, &["branch", "side"]);
        git_in(&mine, &["push", "-q", "origin", "side"]);
        git_in(&mine, &["config", "push.default", "matching"]);
        let commit = |name: &str| {
            std::fs::write(mine.join("a.txt"), name).unwrap();
            git_in(&mine, &["commit", "-qam", name]);
        };
        git_in(&mine, &["checkout", "-q", "side"]);
        commit("side");
        git_in(&mine, &["checkout", "-q", "main"]);
        commit("main");
        let before = git_in(&mine, &["ls-remote", "origin", "refs/heads/side"]);
        for push in [Operation::Push, Operation::ForcePush] {
            assert!(matches!(task(&mine, push), Outcome::Done(_)));
            commit(push.label());
        }
        push_remote(&mine, "origin").wait();
        assert_eq!(
            git_in(&mine, &["ls-remote", "origin", "refs/heads/side"]),
            before
        );
        assert_eq!(
            git_in(&mine, &["rev-parse", "origin/main"]),
            git_in(&mine, &["rev-parse", "HEAD"])
        );
    }

    #[test]
    fn push_sends_the_current_branch_whatever_the_remote_is_set_to_take() {
        let (mine, _theirs) = with_remote("push-refspec");
        git_in(&mine, &["branch", "side"]);
        git_in(&mine, &["push", "-q", "origin", "side"]);
        let refspec = "refs/heads/*:refs/heads/*";
        git_in(&mine, &["config", "--add", "remote.origin.push", refspec]);
        let commit = |name: &str| {
            std::fs::write(mine.join("a.txt"), name).unwrap();
            git_in(&mine, &["commit", "-qam", name]);
        };
        git_in(&mine, &["checkout", "-q", "side"]);
        commit("side");
        git_in(&mine, &["checkout", "-q", "main"]);
        commit("main");
        let side = || git_in(&mine, &["ls-remote", "origin", "refs/heads/side"]);
        let before = side();
        for push in [Operation::Push, Operation::ForcePush] {
            assert!(matches!(task(&mine, push), Outcome::Done(_)));
            commit(push.label());
        }
        push_remote(&mine, "origin").wait();
        // and a branch nobody pushed before
        git_in(&mine, &["checkout", "-q", "-b", "topic"]);
        assert!(matches!(task(&mine, Operation::Push), Outcome::Done(_)));
        assert_eq!(side(), before);
        for branch in ["main", "topic"] {
            assert_eq!(
                git_in(&mine, &["rev-parse", &format!("origin/{branch}")]),
                git_in(&mine, &["rev-parse", "HEAD"])
            );
        }
    }

    #[test]
    fn a_branch_that_follows_one_of_another_name_is_not_pushed_over_it() {
        let (mine, _theirs) = with_remote("push-other-name");
        git_in(
            &mine,
            &["checkout", "-q", "-b", "topic", "--track", "origin/main"],
        );
        std::fs::write(mine.join("a.txt"), "topic\n").unwrap();
        git_in(&mine, &["commit", "-qam", "topic"]);
        let Outcome::Failed(reason) = task(&mine, Operation::Push) else {
            panic!("main is not topic's");
        };
        assert!(reason.contains("follows origin/main"), "{reason}");
        // unless git is told that is what is wanted
        git_in(&mine, &["config", "push.default", "upstream"]);
        assert_eq!(
            task(&mine, Operation::Push),
            Outcome::Done("Pushed 1 commit to origin/main".into())
        );
    }
}
