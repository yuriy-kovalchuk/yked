//! The Git Branches popup: Update Project, Push and Fetch, then New Branch, New Tag and Add
//! Remote, followed by the local and remote branches, the tags and the remotes (typing filters
//! them). A branch, tag or remote opens its actions; new names are typed in place; what destroys
//! work elsewhere is confirmed first. It only chooses: the session carries out the request it
//! hands back.

use crate::git::branch::Branch;
use crate::git::remote::Operation;
use crate::git::remotes::Remote;
use crate::git::tag::Tag;
use crate::popup::QueryInput;
use crate::text::moved_within;

/// What the popup asks the session to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Checkout(Branch),
    /// Stash, checkout, unstash: for when local changes are in the way.
    SmartCheckout(Branch),
    NewBranch {
        name: String,
        from: String,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete {
        name: String,
        force: bool,
    },
    /// Take a branch off a remote, where everyone else sees it too.
    DeleteRemoteBranch {
        remote: String,
        branch: String,
    },
    /// Merge this branch into the current one.
    Merge(String),
    /// Rebase the current branch onto this one.
    Rebase(String),
    /// Update Project, Push or Fetch, from the top of the popup.
    Remote(Operation),
    /// Mark `at` (the last commit, or one picked in the Log) with a new name.
    NewTag {
        name: String,
        at: String,
    },
    DeleteTag {
        name: String,
    },
    /// Look at a tag without a branch: HEAD detached.
    CheckoutTag {
        name: String,
    },
    /// Send a tag to the remote it follows.
    PushTag {
        name: String,
    },
    AddRemote {
        name: String,
        url: String,
    },
    RemoveRemote {
        name: String,
    },
    SetRemoteUrl {
        name: String,
        url: String,
    },
    /// Take the last commit off the branch, keeping its changes as uncommitted ones.
    UndoCommit {
        hash: String,
    },
    /// A new commit doing the opposite of this one.
    RevertCommit {
        hash: String,
    },
    FetchRemote {
        name: String,
    },
    PushRemote {
        name: String,
    },
    PruneRemote {
        name: String,
    },
}

/// What one line of the list can have done with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Checkout,
    /// Take the last commit off the branch; its changes come back.
    Undo,
    /// A new commit doing the opposite of this one.
    Revert,
    NewBranchFrom,
    Merge,
    Rebase,
    Rename,
    Delete,
    DeleteRemoteBranch,
    CheckoutDetached,
    PushTag,
    DeleteTag,
    Fetch,
    Push,
    Prune,
    SetUrl,
    RemoveRemote,
}

/// What the actions belong to: a branch, a tag or a remote by index into the popup's lists, or
/// the commit picked in the Git panel's Log (not one of those lists, so it is kept apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Branch(usize),
    Tag(usize),
    Remote(usize),
    Commit,
}

/// The commit the Git panel's Log picked, with what its line said.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Commit {
    hash: String,
    subject: String,
    /// Whether it is the current branch's last commit: only that one can be undone.
    is_head: bool,
}

/// What a typed name is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Naming {
    NewBranch {
        from: String,
    },
    Rename {
        from: String,
    },
    NewTag {
        at: String,
    },
    /// A new remote: its name first, then where it is.
    AddRemote,
    RemoteUrl {
        name: String,
    },
    SetUrl {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    List,
    /// A branch, tag or remote's actions, one selected.
    Commands {
        target: Target,
        selected: usize,
    },
    Name {
        naming: Naming,
        text: String,
    },
    /// A yes / no question; yes asks for `request`.
    Confirm {
        question: String,
        request: Request,
    },
}

/// One line of the list: a group title, or something to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Title(&'static str),
    /// A group cut short: `left` more match what is typed; typing narrows them.
    More(usize),
    Operation(Operation),
    NewBranch,
    NewTag,
    AddRemote,
    Branch(usize),
    Tag(usize),
    Remote(usize),
}

#[derive(Debug)]
pub struct Branches {
    branches: Vec<Branch>,
    tags: Vec<Tag>,
    remotes: Vec<Remote>,
    query: String,
    /// The cursor's char offset into the text being typed: the query, or a name in the
    /// `Name` stage.
    cursor: usize,
    /// Index into the pickable rows of the list.
    selected: usize,
    stage: Stage,
    /// Whether a list of the same refs is on screen behind this popup.
    over_a_list: bool,
    /// The commit picked in the Git panel's Log, while its actions are shown.
    commit: Option<Commit>,
}

/// How many lines one group shows at most, so a repository with thousands of branches or tags
/// stays readable; typing narrows what is listed.
const GROUP_LIMIT: usize = 40;

impl Branches {
    pub fn new(branches: Vec<Branch>, tags: Vec<Tag>, remotes: Vec<Remote>) -> Self {
        Self {
            branches,
            tags,
            remotes,
            query: String::new(),
            cursor: 0,
            selected: 0,
            stage: Stage::List,
            over_a_list: false,
            commit: None,
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn branch(&self, index: usize) -> &Branch {
        &self.branches[index]
    }

    pub fn tag(&self, index: usize) -> &Tag {
        &self.tags[index]
    }

    pub fn remote(&self, index: usize) -> &Remote {
        &self.remotes[index]
    }

    /// The current branch's name, or "HEAD" when none is checked out.
    pub fn current(&self) -> &str {
        self.branches
            .iter()
            .find(|branch| branch.is_current)
            .map_or("HEAD", |branch| &branch.name)
    }

    /// What a branch, tag or remote is called.
    pub fn name(&self, target: Target) -> &str {
        match target {
            Target::Branch(index) => &self.branches[index].name,
            Target::Tag(index) => &self.tags[index].name,
            Target::Remote(index) => &self.remotes[index].name,
            Target::Commit => match &self.commit {
                Some(commit) => &commit.hash[..commit.hash.len().min(8)],
                None => "",
            },
        }
    }

    /// A grey line under a branch, tag or remote's actions: what a branch follows and how far
    /// apart they are, the commit a tag marks, a remote's address. Empty for nothing to say.
    pub fn detail(&self, target: Target) -> String {
        match target {
            Target::Tag(index) => format!("marks {}", self.tag(index).commit),
            Target::Remote(index) => self.remote(index).url.clone(),
            Target::Commit => self
                .commit
                .as_ref()
                .map_or(String::new(), |commit| commit.subject.clone()),
            Target::Branch(index) => {
                let branch = self.branch(index);
                if branch.is_remote {
                    return String::new();
                }
                if branch.upstream.is_empty() {
                    return "follows no remote branch".to_string();
                }
                format!("follows {}", branch.upstream_label())
            }
        }
    }

    /// The list as shown: the operations, New Branch, New Tag and Add Remote, then Local,
    /// Remote, Tags and Remotes matching what is typed.
    pub fn rows(&self) -> Vec<Row> {
        let query = self.query.to_lowercase();
        let keeps = |name: &str| name.to_lowercase().contains(&query);
        let mut rows = Vec::new();
        if query.is_empty() {
            // the popup's top
            rows.extend(
                [
                    Operation::Update,
                    Operation::Push,
                    Operation::PushTags,
                    Operation::Fetch,
                ]
                .map(Row::Operation),
            );
            rows.extend([Row::NewBranch, Row::NewTag, Row::AddRemote]);
        }
        let groups: [(&str, Vec<Row>); 4] = [
            (
                "Local",
                self.branches
                    .iter()
                    .enumerate()
                    .filter(|(_, branch)| !branch.is_remote && keeps(&branch.name))
                    .map(|(index, _)| Row::Branch(index))
                    .collect(),
            ),
            (
                "Remote",
                self.branches
                    .iter()
                    .enumerate()
                    .filter(|(_, branch)| branch.is_remote && keeps(&branch.name))
                    .map(|(index, _)| Row::Branch(index))
                    .collect(),
            ),
            (
                "Tags",
                self.tags
                    .iter()
                    .enumerate()
                    .filter(|(_, tag)| keeps(&tag.name))
                    .map(|(index, _)| Row::Tag(index))
                    .collect(),
            ),
            (
                "Remotes",
                self.remotes
                    .iter()
                    .enumerate()
                    .filter(|(_, remote)| keeps(&remote.name))
                    .map(|(index, _)| Row::Remote(index))
                    .collect(),
            ),
        ];
        for (title, group) in groups {
            if group.is_empty() {
                continue;
            }
            rows.push(Row::Title(title));
            let left = group.len().saturating_sub(GROUP_LIMIT);
            rows.extend(group.into_iter().take(GROUP_LIMIT));
            if left > 0 {
                rows.push(Row::More(left));
            }
        }
        rows
    }

    /// `query` typed in the filter line, so the Git panel can keep its filter while it reads
    /// the lists again.
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.cursor = self.query.chars().count();
        self.selected = 0;
    }

    /// The selected row of the list (titles can't be selected).
    pub fn selected_row(&self) -> Option<Row> {
        self.pickable().get(self.selected).cloned()
    }

    /// `t` in the Git panel: straight to typing a tag's name for commit `at`.
    pub fn name_tag(&mut self, at: &str) {
        self.stage = Stage::Name {
            naming: Naming::NewTag { at: at.to_string() },
            text: String::new(),
        };
    }

    /// A commit's actions, picked in the Git panel's Log: its list is the Branches pane, on
    /// screen behind this popup.
    pub fn open_commit(&mut self, hash: &str, subject: &str, is_head: bool) {
        self.over_a_list = true;
        self.commit = Some(Commit {
            hash: hash.to_string(),
            subject: subject.to_string(),
            is_head,
        });
        self.stage = Stage::Commands {
            target: Target::Commit,
            selected: 0,
        };
    }

    /// A branch, tag or remote's actions, as labels.
    pub fn command_labels(&self, target: Target) -> Vec<String> {
        let current = self.current();
        let name = self.name(target);
        self.commands(target)
            .into_iter()
            .map(|command| match command {
                Command::Checkout => format!("Checkout '{name}'"),
                Command::CheckoutDetached => format!("Look at '{name}' (no branch)"),
                Command::NewBranchFrom => format!("New Branch from '{name}'…"),
                Command::Merge => format!("Merge '{name}' into '{current}'"),
                Command::Rebase => format!("Rebase '{current}' onto '{name}'"),
                Command::Rename => "Rename…".to_string(),
                Command::Delete => "Delete".to_string(),
                Command::DeleteRemoteBranch => format!("Take '{name}' off the remote"),
                Command::PushTag => format!("Send '{name}' to the remote"),
                Command::DeleteTag => "Delete the tag".to_string(),
                Command::Fetch => format!("Fetch '{name}'"),
                Command::Push => "Push the current branch here".to_string(),
                Command::Prune => format!("Forget '{name}' branches that are gone"),
                Command::SetUrl => "Change its address…".to_string(),
                Command::RemoveRemote => "Remove this remote".to_string(),
                Command::Undo => "Undo it: the commit goes, its changes come back".to_string(),
                Command::Revert => {
                    "Revert it: its opposite comes back, for you to commit".to_string()
                }
            })
            .collect()
    }

    pub fn move_by(&mut self, rows: isize) {
        let commands = match &self.stage {
            Stage::Commands { target, .. } => self.commands(*target).len(),
            _ => 0,
        };
        match &mut self.stage {
            Stage::List => self.selected = moved_within(self.selected, rows, self.pickable().len()),
            Stage::Commands { selected, .. } => *selected = moved_within(*selected, rows, commands),
            Stage::Name { .. } | Stage::Confirm { .. } => {}
        }
    }

    /// A click on row `row` of what is shown.
    pub fn select(&mut self, row: usize) {
        // the grey line above a branch, tag or remote's actions is a row of the list, but not one
        // of the actions
        let above_actions = match &self.stage {
            Stage::Commands { target, .. } => self.first_command(*target),
            _ => 0,
        };
        match &mut self.stage {
            Stage::List => {
                let rows = self.rows();
                let Some(clicked) = rows.get(row) else {
                    return;
                };
                if let Some(index) = self.pickable().iter().position(|pick| pick == clicked) {
                    self.selected = index;
                }
            }
            Stage::Commands { selected, .. } => *selected = row.saturating_sub(above_actions),
            Stage::Name { .. } | Stage::Confirm { .. } => {}
        }
    }

    /// Where a target's actions begin in the drawn list: one row below the grey line that says
    /// what the branch follows, what the tag marks, or where the remote is.
    pub fn first_command(&self, target: Target) -> usize {
        usize::from(!self.detail(target).is_empty())
    }

    /// Moves the selection to `row`, found by what it is and not by its place in a list: the
    /// Git panel's Branches pane can be filtered, so its row numbers mean nothing here.
    pub fn select_row(&mut self, row: Row) -> bool {
        match self.rows().iter().position(|candidate| *candidate == row) {
            Some(at) => {
                self.select(at);
                self.selected_row() == Some(row)
            }
            None => false,
        }
    }

    /// Enter: one step further; the request when there is one to carry out.
    pub fn open(&mut self) -> Option<Request> {
        match std::mem::replace(&mut self.stage, Stage::List) {
            Stage::List => {
                self.stage = match self.selected_row()? {
                    Row::NewBranch => Stage::Name {
                        naming: Naming::NewBranch {
                            from: self.current().to_string(),
                        },
                        text: String::new(),
                    },
                    Row::NewTag => Stage::Name {
                        naming: Naming::NewTag {
                            at: "HEAD".to_string(),
                        },
                        text: String::new(),
                    },
                    Row::AddRemote => Stage::Name {
                        naming: Naming::AddRemote,
                        text: String::new(),
                    },
                    Row::Branch(branch) => Stage::Commands {
                        target: Target::Branch(branch),
                        selected: 0,
                    },
                    Row::Tag(tag) => Stage::Commands {
                        target: Target::Tag(tag),
                        selected: 0,
                    },
                    Row::Remote(remote) => Stage::Commands {
                        target: Target::Remote(remote),
                        selected: 0,
                    },
                    Row::Operation(operation) => return Some(Request::Remote(operation)),
                    Row::Title(_) | Row::More(_) => Stage::List,
                };
                None
            }
            Stage::Commands { target, selected } => {
                let command = *self.commands(target).get(selected)?;
                self.command(target, command)
            }
            Stage::Name { naming, text } if text.trim().is_empty() => {
                self.stage = Stage::Name { naming, text };
                None
            }
            Stage::Name {
                naming: Naming::AddRemote,
                text,
            } => {
                // the name is only half of it: the address comes next
                self.stage = Stage::Name {
                    naming: Naming::RemoteUrl {
                        name: text.trim().to_string(),
                    },
                    text: String::new(),
                };
                None
            }
            Stage::Name { naming, text } => Some(match naming {
                Naming::NewBranch { from } => Request::NewBranch {
                    name: text.trim().to_string(),
                    from,
                },
                Naming::Rename { from } => Request::Rename {
                    from,
                    to: text.trim().to_string(),
                },
                Naming::NewTag { at } => Request::NewTag {
                    name: text.trim().to_string(),
                    at,
                },
                Naming::RemoteUrl { name } => Request::AddRemote {
                    name,
                    url: text.trim().to_string(),
                },
                Naming::SetUrl { name } => Request::SetRemoteUrl {
                    name,
                    url: text.trim().to_string(),
                },
                Naming::AddRemote => unreachable!("asked for the address above"),
            }),
            Stage::Confirm { request, .. } => Some(request),
        }
    }

    /// The Git panel's Branches pane is this popup's list, still on screen behind it.
    pub fn opened_over_a_list(&mut self) {
        self.over_a_list = true;
    }

    /// Whether this popup opened over such a list.
    pub fn is_over_a_list(&self) -> bool {
        self.over_a_list
    }

    /// `<Esc>`: one step back, and `true` when the popup should close. A branch, tag or remote's
    /// actions, a name being typed and a question close at once over a list: that list is the Git
    /// panel behind the popup.
    pub fn back(&mut self) -> bool {
        let is_list = match self.stage {
            Stage::List => true,
            Stage::Commands { .. } | Stage::Name { .. } | Stage::Confirm { .. } => self.over_a_list,
        };
        self.stage = Stage::List;
        is_list
    }

    /// Asks `question` before `request` (after git refused it once, or for what cannot be
    /// undone elsewhere); Enter says yes, Esc no.
    pub fn confirm(&mut self, question: String, request: Request) {
        self.stage = Stage::Confirm { question, request };
    }

    fn command(&mut self, target: Target, command: Command) -> Option<Request> {
        let name = self.name(target).to_string();
        let request = match command {
            Command::Checkout => match target {
                Target::Branch(index) => Request::Checkout(self.branches[index].clone()),
                _ => return None,
            },
            Command::Undo | Command::Revert => {
                let hash = self.commit.as_ref().map(|commit| commit.hash.clone())?;
                match command {
                    Command::Undo => Request::UndoCommit { hash },
                    _ => Request::RevertCommit { hash },
                }
            }
            Command::CheckoutDetached => Request::CheckoutTag { name },
            Command::Merge => Request::Merge(name),
            Command::Rebase => Request::Rebase(name),
            Command::Delete => Request::Delete { name, force: false },
            Command::PushTag => Request::PushTag { name },
            Command::Fetch => Request::FetchRemote { name },
            Command::Push => Request::PushRemote { name },
            Command::Prune => Request::PruneRemote { name },
            Command::DeleteRemoteBranch => {
                let (remote, branch) = split_remote(&name);
                self.confirm(
                    format!("Take '{branch}' off '{remote}'? Everyone else loses it too."),
                    Request::DeleteRemoteBranch { remote, branch },
                );
                return None;
            }
            Command::DeleteTag => {
                self.confirm(
                    format!("Delete the tag '{name}' from this repository?"),
                    Request::DeleteTag { name },
                );
                return None;
            }
            Command::RemoveRemote => {
                self.confirm(
                    format!("Remove the remote '{name}'? Its '{name}/…' branches go with it."),
                    Request::RemoveRemote { name },
                );
                return None;
            }
            Command::NewBranchFrom => {
                self.stage = Stage::Name {
                    naming: Naming::NewBranch { from: name },
                    text: String::new(),
                };
                return None;
            }
            Command::Rename => {
                // the name starts in the box, the cursor behind it
                self.cursor = name.chars().count();
                self.stage = Stage::Name {
                    naming: Naming::Rename { from: name.clone() },
                    text: name,
                };
                return None;
            }
            Command::SetUrl => {
                self.stage = Stage::Name {
                    naming: Naming::SetUrl { name },
                    text: String::new(),
                };
                return None;
            }
        };
        Some(request)
    }

    /// What can be done with a branch, tag or remote: less with the current branch, no rename
    /// or local delete for a remote one, and nothing local about a remote.
    fn commands(&self, target: Target) -> Vec<Command> {
        match target {
            Target::Branch(index) => {
                let branch = &self.branches[index];
                if branch.is_current {
                    return vec![Command::NewBranchFrom, Command::Rename];
                }
                if branch.is_remote {
                    return vec![
                        Command::Checkout,
                        Command::NewBranchFrom,
                        Command::Merge,
                        Command::Rebase,
                        Command::DeleteRemoteBranch,
                    ];
                }
                vec![
                    Command::Checkout,
                    Command::NewBranchFrom,
                    Command::Merge,
                    Command::Rebase,
                    Command::Rename,
                    Command::Delete,
                ]
            }
            Target::Tag(_) => vec![
                Command::CheckoutDetached,
                Command::NewBranchFrom,
                Command::PushTag,
                Command::DeleteTag,
            ],
            Target::Remote(_) => vec![
                Command::Fetch,
                Command::Push,
                Command::Prune,
                Command::SetUrl,
                Command::RemoveRemote,
            ],
            // only the branch's last commit can be taken off it
            Target::Commit if self.commit.as_ref().is_some_and(|commit| commit.is_head) => {
                vec![Command::Undo, Command::Revert]
            }
            Target::Commit => vec![Command::Revert],
        }
    }

    fn pickable(&self) -> Vec<Row> {
        self.rows()
            .into_iter()
            .filter(|row| !matches!(row, Row::Title(_) | Row::More(_)))
            .collect()
    }
}

/// `origin/topic` into its remote and its branch.
fn split_remote(name: &str) -> (String, String) {
    match name.split_once('/') {
        Some((remote, branch)) => (remote.to_string(), branch.to_string()),
        None => (String::new(), name.to_string()),
    }
}

/// Typing filters the list, or names a new branch or tag.
impl QueryInput for Branches {
    fn typed(&self) -> &str {
        match &self.stage {
            Stage::List => &self.query,
            Stage::Name { text, .. } => text,
            Stage::Commands { .. } | Stage::Confirm { .. } => "",
        }
    }

    fn cursor(&self) -> usize {
        self.cursor.min(self.typed().chars().count())
    }

    fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.typed().chars().count());
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        match &mut self.stage {
            Stage::List => {
                edit(&mut self.query);
                self.selected = 0;
            }
            Stage::Name { text, .. } => edit(text),
            Stage::Commands { .. } | Stage::Confirm { .. } => {}
        }
    }

    /// `Ctrl+W` takes the whole query: names have no words.
    fn delete_word(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str, is_remote: bool, is_current: bool) -> Branch {
        Branch {
            name: name.into(),
            is_remote,
            is_current,
            upstream: String::new(),
            ahead: 0,
            behind: 0,
        }
    }

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.into(),
            commit: "1a2b3c4".into(),
        }
    }

    fn remote(name: &str) -> Remote {
        Remote {
            name: name.into(),
            url: format!("https://example.org/{name}"),
        }
    }

    fn example() -> Branches {
        Branches::new(
            vec![
                branch("main", false, true),
                branch("feature", false, false),
                branch("origin/main", true, false),
            ],
            vec![tag("v1.0")],
            vec![remote("origin"), remote("upstream")],
        )
    }

    /// Move to the line that shows `row`, so the tests don't count rows.
    fn goto(popup: &mut Branches, row: &Row) {
        let at = popup.rows().iter().position(|r| r == row).unwrap();
        popup.select(at);
    }

    #[test]
    fn one_esc_closes_the_actions_when_its_list_is_already_behind_the_popup() {
        let mut popup = example();
        goto(&mut popup, &Row::Branch(0));
        popup.open();
        assert!(matches!(popup.stage(), Stage::Commands { .. }));
        // the Git Branches popup opened on its own: <Esc> goes back to its own list
        assert!(!popup.back(), "<Esc> keeps the popup");
        assert!(matches!(popup.stage(), Stage::List));

        // the Git panel's Branches pane is the list, on screen behind the popup
        let mut popup = example();
        popup.opened_over_a_list();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        assert!(matches!(popup.stage(), Stage::Commands { .. }));
        assert!(popup.back(), "one <Esc> closes the popup");

        // a question over the Log too: saying no is back at the Log
        let mut popup = example();
        popup.opened_over_a_list();
        popup.confirm(
            "Delete the tag 'v1.0' from this repository?".to_string(),
            Request::DeleteTag {
                name: "v1.0".to_string(),
            },
        );
        assert!(matches!(popup.stage(), Stage::Confirm { .. }));
        assert!(popup.back(), "<Esc> says no and is back at the Log");

        // typing a name: the same over a list, and a step back in the popup on its own
        let mut popup = example();
        popup.opened_over_a_list();
        goto(&mut popup, &Row::NewBranch);
        popup.open();
        assert!(matches!(popup.stage(), Stage::Name { .. }));
        assert!(
            popup.back(),
            "<Esc> closes it: the list is the panel behind"
        );
        let mut popup = example();
        goto(&mut popup, &Row::NewTag);
        popup.open();
        assert!(matches!(popup.stage(), Stage::Name { .. }));
        assert!(!popup.back(), "<Esc> keeps the popup and its list");
    }

    #[test]
    fn clicking_an_action_counts_the_grey_line_above_them() {
        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        // the grey "marks …" line is the first row, so the first action is the second one
        popup.select(1);
        assert_eq!(
            popup.open(),
            Some(Request::CheckoutTag {
                name: "v1.0".to_string()
            })
        );

        // a remote branch has no grey line: its first action is the first row
        let mut popup = example();
        goto(&mut popup, &Row::Branch(2));
        popup.open();
        popup.select(0);
        let request = popup.open();
        assert!(matches!(request, Some(Request::Checkout(_))), "{request:?}");
    }

    #[test]
    fn a_commit_offers_undo_only_when_it_is_the_branchs_last_one() {
        let mut popup = example();
        popup.open_commit("1a2b3c4d5e6f", "added a line", true);
        assert_eq!(popup.name(Target::Commit), "1a2b3c4d");
        assert_eq!(popup.detail(Target::Commit), "added a line");
        assert_eq!(
            popup.command_labels(Target::Commit),
            [
                "Undo it: the commit goes, its changes come back",
                "Revert it: its opposite comes back, for you to commit"
            ]
        );
        assert_eq!(
            popup.open(),
            Some(Request::UndoCommit {
                hash: "1a2b3c4d5e6f".into()
            })
        );

        let mut popup = example();
        popup.open_commit("1a2b3c4d5e6f", "older work", false);
        assert_eq!(
            popup.command_labels(Target::Commit),
            ["Revert it: its opposite comes back, for you to commit"]
        );
        assert_eq!(
            popup.open(),
            Some(Request::RevertCommit {
                hash: "1a2b3c4d5e6f".into()
            })
        );

        // the Git panel's Log is the list behind these actions: one <Esc> closes them
        let mut popup = example();
        popup.open_commit("1a2b3c4d5e6f", "added a line", true);
        assert!(popup.back(), "<Esc> is back at the Log");
    }

    #[test]
    fn the_list_groups_branches_tags_and_remotes_and_typing_filters_them() {
        let mut popup = example();
        assert_eq!(
            popup.rows(),
            [
                Row::Operation(Operation::Update),
                Row::Operation(Operation::Push),
                Row::Operation(Operation::PushTags),
                Row::Operation(Operation::Fetch),
                Row::NewBranch,
                Row::NewTag,
                Row::AddRemote,
                Row::Title("Local"),
                Row::Branch(0),
                Row::Branch(1),
                Row::Title("Remote"),
                Row::Branch(2),
                Row::Title("Tags"),
                Row::Tag(0),
                Row::Title("Remotes"),
                Row::Remote(0),
                Row::Remote(1),
            ]
        );
        goto(&mut popup, &Row::Remote(1));
        assert_eq!(popup.selected_row(), Some(Row::Remote(1)));
        let mut top = example();
        assert_eq!(top.open(), Some(Request::Remote(Operation::Update)));
        "feat".chars().for_each(|c| popup.type_char(c));
        assert_eq!(popup.rows(), [Row::Title("Local"), Row::Branch(1)]);
        assert_eq!(popup.selected_row(), Some(Row::Branch(1)));
    }

    #[test]
    fn a_huge_group_shows_a_line_saying_to_keep_typing() {
        let many: Vec<Branch> = (0..45)
            .map(|n| branch(&format!("branch-{n:02}"), false, n == 0))
            .collect();
        let mut popup = Branches::new(many, Vec::new(), Vec::new());
        let rows = popup.rows();
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row, Row::Branch(_)))
                .count(),
            GROUP_LIMIT
        );
        assert!(rows.contains(&Row::More(45 - GROUP_LIMIT)), "{rows:?}");
        assert!(
            !popup
                .pickable()
                .iter()
                .any(|row| matches!(row, Row::More(_))),
            "the hint can't be picked"
        );

        // typing narrows the list instead of cutting it short
        "branch-4".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup
                .rows()
                .iter()
                .filter(|row| matches!(row, Row::Branch(_)))
                .count(),
            5,
            "branch-40 to branch-44"
        );
        assert!(
            !popup.rows().iter().any(|row| matches!(row, Row::More(_))),
            "nothing is left hidden"
        );
    }

    #[test]
    fn a_branch_opens_its_actions_which_ask_for_requests() {
        let mut popup = example();
        goto(&mut popup, &Row::Branch(1));
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(Target::Branch(1)),
            [
                "Checkout 'feature'",
                "New Branch from 'feature'…",
                "Merge 'feature' into 'main'",
                "Rebase 'main' onto 'feature'",
                "Rename…",
                "Delete"
            ]
        );
        popup.move_by(2);
        assert_eq!(popup.open(), Some(Request::Merge("feature".into())));

        // the current branch can only be branched from or renamed
        assert_eq!(popup.command_labels(Target::Branch(0)).len(), 2);
    }

    #[test]
    fn a_remote_branch_can_be_taken_off_the_remote_once_confirmed() {
        let mut popup = example();
        goto(&mut popup, &Row::Branch(2));
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(Target::Branch(2)),
            [
                "Checkout 'origin/main'",
                "New Branch from 'origin/main'…",
                "Merge 'origin/main' into 'main'",
                "Rebase 'main' onto 'origin/main'",
                "Take 'origin/main' off the remote"
            ]
        );
        popup.move_by(4);
        assert_eq!(popup.open(), None, "it asks first");
        assert_eq!(
            popup.open(),
            Some(Request::DeleteRemoteBranch {
                remote: "origin".into(),
                branch: "main".into(),
            })
        );
    }

    #[test]
    fn a_tag_is_looked_at_branched_from_sent_and_forgotten() {
        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(Target::Tag(0)),
            [
                "Look at 'v1.0' (no branch)",
                "New Branch from 'v1.0'…",
                "Send 'v1.0' to the remote",
                "Delete the tag"
            ]
        );
        popup.move_by(0);
        assert_eq!(
            popup.open(),
            Some(Request::CheckoutTag {
                name: "v1.0".into()
            })
        );

        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        popup.move_by(2);
        assert_eq!(
            popup.open(),
            Some(Request::PushTag {
                name: "v1.0".into()
            })
        );

        // a new branch from a tag starts at it
        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        popup.move_by(1);
        assert_eq!(popup.open(), None, "it asks for the name");
        "fix".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::NewBranch {
                name: "fix".into(),
                from: "v1.0".into(),
            })
        );

        // and forgetting one is asked about, so a mistaken Enter does not do it
        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        popup.move_by(3);
        assert_eq!(popup.open(), None, "the question is shown");
        assert_eq!(
            popup.open(),
            Some(Request::DeleteTag {
                name: "v1.0".into()
            })
        );
    }

    #[test]
    fn a_tag_name_is_typed_for_the_last_commit_or_for_one_asked_for() {
        let mut popup = example();
        goto(&mut popup, &Row::NewTag);
        assert_eq!(popup.open(), None, "New Tag asks for a name");
        "v2.0".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::NewTag {
                name: "v2.0".into(),
                at: "HEAD".into(),
            })
        );

        // `t` in the Git panel starts at the commit under its cursor
        let mut popup = example();
        popup.name_tag("1a2b3c4");
        "v3".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::NewTag {
                name: "v3".into(),
                at: "1a2b3c4".into(),
            })
        );
    }

    #[test]
    fn a_remote_is_fetched_pushed_pruned_readdressed_and_removed() {
        let mut popup = example();
        goto(&mut popup, &Row::Remote(1));
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(Target::Remote(1)),
            [
                "Fetch 'upstream'",
                "Push the current branch here",
                "Forget 'upstream' branches that are gone",
                "Change its address…",
                "Remove this remote"
            ]
        );
        popup.move_by(0);
        assert_eq!(
            popup.open(),
            Some(Request::FetchRemote {
                name: "upstream".into()
            })
        );

        let mut popup = example();
        goto(&mut popup, &Row::Remote(0));
        popup.open();
        popup.move_by(2);
        assert_eq!(
            popup.open(),
            Some(Request::PruneRemote {
                name: "origin".into()
            })
        );

        // a new address is typed in place
        let mut popup = example();
        goto(&mut popup, &Row::Remote(0));
        popup.open();
        popup.move_by(3);
        assert_eq!(popup.open(), None, "it asks for the address");
        "https://example.org/fork"
            .chars()
            .for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::SetRemoteUrl {
                name: "origin".into(),
                url: "https://example.org/fork".into(),
            })
        );

        // removing one is asked about
        let mut popup = example();
        goto(&mut popup, &Row::Remote(0));
        popup.open();
        popup.move_by(4);
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.open(),
            Some(Request::RemoveRemote {
                name: "origin".into()
            })
        );
    }

    #[test]
    fn a_new_remote_is_named_and_then_given_its_address() {
        let mut popup = example();
        goto(&mut popup, &Row::AddRemote);
        assert_eq!(popup.open(), None, "it asks for the name");
        "fork".chars().for_each(|c| popup.type_char(c));
        assert_eq!(popup.open(), None, "now for the address");
        "https://example.org/fork"
            .chars()
            .for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::AddRemote {
                name: "fork".into(),
                url: "https://example.org/fork".into(),
            })
        );
    }

    #[test]
    fn names_are_typed_in_place_and_esc_goes_back() {
        let mut popup = example();
        goto(&mut popup, &Row::NewBranch);
        assert_eq!(popup.open(), None, "New Branch asks for a name");
        assert_eq!(popup.open(), None, "not without one");
        "topic".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::NewBranch {
                name: "topic".into(),
                from: "main".into()
            })
        );

        // Rename starts from the old name
        let mut popup = example();
        goto(&mut popup, &Row::Branch(1));
        popup.open();
        popup.move_by(4);
        assert_eq!(popup.open(), None);
        popup.backspace();
        assert_eq!(
            popup.open(),
            Some(Request::Rename {
                from: "feature".into(),
                to: "featur".into()
            })
        );

        let mut popup = example();
        goto(&mut popup, &Row::NewBranch);
        popup.open();
        assert!(!popup.back(), "back to the list");
        assert!(popup.back(), "then the popup closes");
    }
}
