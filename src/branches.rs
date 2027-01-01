//! The branches, tags and remotes of a repository, and what can be done with them. Two lists
//! show them: the Git panel's Branches pane, all of them in one list; and the Git Branches popup, a tab each, where a name nothing has yet is one to create. A
//! branch, tag or remote opens its actions, each with a key; what destroys work elsewhere is
//! confirmed first. It only chooses: the session carries out the request it hands back.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::git::branch::{self, Branch, Comparison};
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
    /// Update Project, Push, Fetch ...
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
    /// The commit made again on the current branch.
    CherryPickCommit {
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
    /// The commit made again on the current branch.
    CherryPick,
    /// A tag marking the commit.
    Tag,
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
    /// Update Project, Push or Fetch, of the current branch; Push Tags, of a tag.
    Operation(Operation),
}

impl Command {
    /// The key that does it while the actions show; `j` and `k` move among them.
    fn key(self) -> char {
        match self {
            Command::Checkout | Command::CheckoutDetached => 'c',
            Command::Undo | Command::Operation(Operation::Update) => 'u',
            Command::Revert | Command::Rebase => 'r',
            Command::NewBranchFrom => 'n',
            Command::Merge => 'm',
            Command::Rename => 'R',
            Command::Delete
            | Command::DeleteRemoteBranch
            | Command::DeleteTag
            | Command::RemoveRemote => 'd',
            Command::Tag => 't',
            Command::CherryPick
            | Command::PushTag
            | Command::Push
            | Command::Operation(Operation::Push) => 'p',
            Command::Operation(Operation::PushTags | Operation::ForcePush) => 'P',
            Command::Fetch | Command::Operation(Operation::Fetch) => 'f',
            Command::Prune => 'x',
            Command::SetUrl => 'a',
        }
    }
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
    /// The tab shown; none: all in one list, as the Git panel's pane has them.
    tab: Option<Tab>,
    /// What `<CR>` does with a branch instead of switching to it (merge, rebase).
    picking: Option<Command>,
    /// How far each branch is from the base, once git has told, and where it tells it.
    comparison: Option<Comparison>,
    comparing: Option<Receiver<Option<Comparison>>>,
    /// The row each screen line drawn belongs to, for clicks.
    pub drawn: RefCell<Vec<Option<usize>>>,
}

/// The Git Branches popup's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Branches,
    Tags,
    Remotes,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Branches, Tab::Tags, Tab::Remotes];

    /// The one `<Tab>` goes to.
    pub fn next(self) -> Self {
        match self {
            Tab::Branches => Tab::Tags,
            Tab::Tags => Tab::Remotes,
            Tab::Remotes => Tab::Branches,
        }
    }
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
            tab: None,
            picking: None,
            comparison: None,
            comparing: None,
            drawn: RefCell::default(),
        }
    }

    /// The popup's list: a tab each for branches, tags and remotes.
    pub fn with_tabs(mut self) -> Self {
        self.tab = Some(Tab::Branches);
        self
    }

    /// The list only to pick the branch to merge into the current one, or to rebase it onto.
    pub fn for_merge(mut self) -> Self {
        self.picking = Some(Command::Merge);
        self
    }

    pub fn for_rebase(mut self) -> Self {
        self.picking = Some(Command::Rebase);
        self
    }

    /// What a branch is being picked for.
    pub fn picking(&self) -> Option<&'static str> {
        self.picking.map(|command| match command {
            Command::Merge => "merge",
            _ => "rebase",
        })
    }

    pub fn tab(&self) -> Tab {
        self.tab.unwrap_or(Tab::Branches)
    }

    /// `<Tab>`: what is typed stays.
    pub fn next_tab(&mut self) {
        if let (Some(tab), Stage::List, None) = (self.tab, &self.stage, self.picking) {
            self.tab = Some(tab.next());
            self.selected = 0;
        }
    }

    /// Asks git how far each branch is from the base; `poll` takes the answer in.
    pub fn compare_in_background(&mut self, root: &Path) {
        let (sender, answer) = mpsc::channel();
        let root = root.to_path_buf();
        // nobody listens once the popup has closed
        std::thread::spawn(move || drop(sender.send(branch::compare(&root))));
        self.comparing = Some(answer);
    }

    pub fn is_comparing(&self) -> bool {
        self.comparing.is_some()
    }

    /// Takes in the comparison; true when there is something new to draw.
    pub fn poll(&mut self) -> bool {
        let Some(answer) = &self.comparing else {
            return false;
        };
        match answer.try_recv() {
            Ok(comparison) => self.comparison = comparison,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {}
        }
        self.comparing = None;
        true
    }

    /// The branch the others are compared with, without its `refs/heads/`.
    pub fn base(&self) -> Option<&str> {
        let base = &self.comparison.as_ref()?.base;
        base.splitn(3, '/').nth(2)
    }

    /// The commits only `branch` has and those only the base has; none for the base itself.
    pub fn distance(&self, branch: &Branch) -> Option<(usize, usize)> {
        let comparison = self.comparison.as_ref()?;
        let name = branch.reference();
        if name == comparison.base {
            return None;
        }
        comparison.counts.get(&name).copied()
    }

    /// Whether a remote has a branch called like this local one.
    pub fn is_on_a_remote(&self, name: &str) -> bool {
        let mut remote = self.branches.iter().filter(|branch| branch.is_remote);
        remote.any(|branch| branch::local_name(branch) == name)
    }

    /// Whether `name` is a remote's branch, like `origin/main`.
    pub fn is_remote_branch(&self, name: &str) -> bool {
        let mut branches = self.branches.iter();
        branches.any(|branch| branch.is_remote && branch.name == name)
    }

    pub fn has_remotes(&self) -> bool {
        !self.remotes.is_empty()
    }

    /// How many of the shown tab's names fit what is typed, and how many there are.
    pub fn counts(&self) -> (usize, usize) {
        let named = |rows: Vec<Row>| {
            let is_name = |row: &&Row| matches!(row, Row::Branch(_) | Row::Tag(_) | Row::Remote(_));
            rows.iter().filter(is_name).count()
        };
        let all = named(self.tab_rows(self.tab(), ""));
        (named(self.tab_rows(self.tab(), &self.query)), all)
    }

    /// The rows of `tab` for `query`: what it names, then the line that creates it when nothing
    /// is called so yet. A remote branch that is here too shows only once its remote is typed.
    pub fn tab_rows(&self, tab: Tab, query: &str) -> Vec<Row> {
        let query = query.trim();
        let lower = query.to_lowercase();
        let keeps = |name: &str| name.to_lowercase().contains(&lower);
        let mut remotes = self.remotes.iter();
        let is_of_a_remote =
            remotes.any(|remote| lower.starts_with(&format!("{}/", remote.name.to_lowercase())));
        let mut rows = Vec::new();
        let (is_taken, create) = match tab {
            Tab::Branches => {
                let local = || self.branches.iter().filter(|branch| !branch.is_remote);
                let here: HashSet<&str> = local()
                    .flat_map(|branch| [branch.name.as_str(), branch.upstream.as_str()])
                    .collect();
                let is_here = |branch: &Branch| {
                    here.contains(branch.name.as_str()) || here.contains(branch::local_name(branch))
                };
                for (title, is_remote) in [("Local", false), ("On the remote", true)] {
                    let group = self.branches.iter().enumerate().filter(|(_, branch)| {
                        branch.is_remote == is_remote
                            && keeps(&branch.name)
                            && (!is_remote || is_of_a_remote || !is_here(branch))
                    });
                    let group: Vec<Row> = group.map(|(index, _)| Row::Branch(index)).collect();
                    if !group.is_empty() {
                        rows.push(Row::Title(title));
                        rows.extend(group);
                    }
                }
                let is_taken = is_of_a_remote || local().any(|branch| branch.name == query);
                (is_taken, Row::NewBranch)
            }
            Tab::Tags => {
                let tags = self.tags.iter().enumerate();
                let kept = tags.filter(|(_, tag)| keeps(&tag.name));
                rows.extend(kept.map(|(index, _)| Row::Tag(index)));
                (self.tags.iter().any(|tag| tag.name == query), Row::NewTag)
            }
            Tab::Remotes => {
                let remotes = self.remotes.iter().enumerate();
                let kept = remotes.filter(|(_, remote)| keeps(&remote.name));
                rows.extend(kept.map(|(index, _)| Row::Remote(index)));
                (
                    self.remotes.iter().any(|it| it.name == query),
                    Row::AddRemote,
                )
            }
        };
        if !query.is_empty() && !query.ends_with('/') && !is_taken {
            rows.push(create);
        }
        rows
    }

    /// What is wrong with the name being typed, as far as the lists tell.
    pub fn name_problem(&self) -> Option<String> {
        let Stage::Name { naming, text } = &self.stage else {
            return None;
        };
        let name = text.trim();
        let (kind, is_taken) = match naming {
            Naming::Rename { from } if from == name => return None,
            Naming::NewBranch { .. } | Naming::Rename { .. } => {
                let mut local = self.branches.iter().filter(|branch| !branch.is_remote);
                ("branch", local.any(|branch| branch.name == name))
            }
            Naming::NewTag { .. } => ("tag", self.tags.iter().any(|tag| tag.name == name)),
            Naming::AddRemote => ("remote", self.remotes.iter().any(|it| it.name == name)),
            Naming::RemoteUrl { .. } | Naming::SetUrl { .. } => return None,
        };
        is_taken.then(|| format!("There is already a {kind} '{name}'"))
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
        self.current_branch().map_or("HEAD", |branch| &branch.name)
    }

    pub fn current_branch(&self) -> Option<&Branch> {
        self.branches.iter().find(|branch| branch.is_current)
    }

    #[cfg(test)]
    pub fn set_comparison(&mut self, base: &str, counts: &[(&str, (usize, usize))]) {
        self.comparison = Some(Comparison {
            base: base.to_string(),
            counts: counts
                .iter()
                .map(|&(name, counts)| (name.to_string(), counts))
                .collect(),
        });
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

    /// A grey line above a branch, tag or remote's actions: what a branch follows and how far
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
                if branch.is_gone {
                    return format!("followed {}, which is gone", branch.upstream);
                }
                format!("follows {}", branch.upstream_label())
            }
        }
    }

    /// The list as shown: the popup's tab, or the Git panel's one list: the
    /// branches, tags and remotes matching what is typed.
    pub fn rows(&self) -> Vec<Row> {
        if let Some(tab) = self.tab {
            let mut rows = self.tab_rows(tab, &self.query);
            if self.picking.is_some() {
                rows.retain(|row| match row {
                    Row::NewBranch => false,
                    Row::Branch(index) => !self.branches[*index].is_current,
                    _ => true,
                });
            }
            return rows;
        }
        let mut groups: Vec<(&str, Vec<Row>)> = Vec::new();
        for row in self.tab_rows(Tab::Branches, &self.query) {
            match (row, groups.last_mut()) {
                (Row::Title(title), _) => groups.push((title, Vec::new())),
                (Row::Branch(_), Some((_, group))) => group.push(row),
                _ => {}
            }
        }
        let is_whole = self.query.trim().is_empty();
        for (title, tab, create) in [
            ("Tags", Tab::Tags, Row::NewTag),
            ("Remotes", Tab::Remotes, Row::AddRemote),
        ] {
            let mut group = self.tab_rows(tab, &self.query);
            group.retain(|row| matches!(row, Row::Tag(_) | Row::Remote(_)));
            // with none yet, the group is where the first one is made
            if group.is_empty() && is_whole {
                group.push(create);
            }
            groups.push((title, group));
        }
        let mut rows = Vec::new();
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

    /// `n` in the Git panel: straight to typing the name of a branch starting at `from`.
    pub fn name_branch(&mut self, from: &str) {
        self.stage = Stage::Name {
            naming: Naming::NewBranch {
                from: from.to_string(),
            },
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

    /// A branch, tag or remote's actions, as labels: what they are about is named above or
    /// beside them.
    pub fn command_labels(&self, target: Target) -> Vec<String> {
        let current = self.current();
        let label = |command| match command {
            Command::Checkout => "Switch to it".to_string(),
            Command::CheckoutDetached => "Look at it (no branch)".to_string(),
            Command::NewBranchFrom => "New branch from it…".to_string(),
            Command::Merge => format!("Merge into {current}"),
            Command::Rebase => format!("Rebase {current} onto it"),
            Command::Rename => "Rename…".to_string(),
            Command::Delete | Command::DeleteTag => "Delete".to_string(),
            Command::DeleteRemoteBranch => "Take it off the remote".to_string(),
            Command::PushTag => "Send to the remote".to_string(),
            Command::Fetch => "Fetch".to_string(),
            Command::Push => format!("Push {current} here"),
            Command::Prune => "Forget its branches that are gone".to_string(),
            Command::SetUrl => "Change its address…".to_string(),
            Command::RemoveRemote => "Remove".to_string(),
            Command::Undo => "Undo it: the commit goes, its changes come back".to_string(),
            Command::Revert => "Revert it: its opposite comes back, for you to commit".to_string(),
            Command::CherryPick => format!("Cherry-pick it onto {current}"),
            Command::Tag => "Tag it…".to_string(),
            Command::Operation(Operation::PushTags) => "Send every tag".to_string(),
            Command::Operation(operation) => operation.label().to_string(),
        };
        self.commands(target).into_iter().map(label).collect()
    }

    /// The keys of a target's actions, in the same order.
    pub fn command_keys(&self, target: Target) -> Vec<char> {
        self.commands(target)
            .into_iter()
            .map(Command::key)
            .collect()
    }

    /// A char typed in the popup. In the list `<Space>`, which no name has, opens the selected
    /// line's actions; there `j` and `k` move and an action's key does it.
    pub fn key(&mut self, c: char) -> Option<Request> {
        match self.stage {
            Stage::List if c == ' ' => {
                let row = self.selected_row()?;
                let has_actions = matches!(row, Row::Branch(_) | Row::Tag(_) | Row::Remote(_));
                has_actions.then(|| self.open_row(row)).flatten()
            }
            Stage::Commands { target, .. } => {
                if let Some(at) = self.command_keys(target).iter().position(|&key| key == c) {
                    self.select(at);
                    return self.open();
                }
                match c {
                    'j' => self.move_by(1),
                    'k' => self.move_by(-1),
                    _ => {}
                }
                None
            }
            _ => {
                self.type_char(c);
                None
            }
        }
    }

    /// Whether action `index` of a target throws something away.
    pub fn is_destructive(&self, target: Target, index: usize) -> bool {
        matches!(
            self.commands(target).get(index),
            Some(
                Command::Undo
                    | Command::Delete
                    | Command::DeleteRemoteBranch
                    | Command::DeleteTag
                    | Command::RemoveRemote
            )
        )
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

    /// A click on screen line `line` of what is drawn.
    pub fn click(&mut self, line: usize) {
        let row = self.drawn.borrow().get(line).copied().flatten();
        if let Some(row) = row {
            self.select(row);
        }
    }

    /// Selects row `row` of the list, or action `row`.
    pub fn select(&mut self, row: usize) {
        let actions = match &self.stage {
            Stage::Commands { target, .. } => self.commands(*target).len(),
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
            Stage::Commands { selected, .. } if row < actions => *selected = row,
            Stage::Commands { .. } => {}
            Stage::Name { .. } | Stage::Confirm { .. } => {}
        }
    }

    /// The row here of what `row` is in `other`, a list read earlier: another program may have
    /// added or deleted some since. None for one that went.
    pub fn same_row(&self, other: &Self, row: Row) -> Option<Row> {
        match row {
            Row::Branch(index) => {
                let branch = other.branches.get(index)?;
                let is_same =
                    |it: &Branch| it.name == branch.name && it.is_remote == branch.is_remote;
                self.branches.iter().position(is_same).map(Row::Branch)
            }
            Row::Tag(index) => {
                let name = &other.tags.get(index)?.name;
                let at = self.tags.iter().position(|it| it.name == *name);
                at.map(Row::Tag)
            }
            Row::Remote(index) => {
                let name = &other.remotes.get(index)?.name;
                let at = self.remotes.iter().position(|it| it.name == *name);
                at.map(Row::Remote)
            }
            row => Some(row),
        }
    }

    /// Opens `row`: its actions, the name it needs, or the request it is. The Git panel has the
    /// list behind this popup, filtered or not, so a row is found by what it is.
    pub fn open_row(&mut self, row: Row) -> Option<Request> {
        let name = |naming| Stage::Name {
            naming,
            text: String::new(),
        };
        let actions = |target| Stage::Commands {
            target,
            selected: 0,
        };
        self.stage = match row {
            Row::NewBranch => name(Naming::NewBranch {
                from: self.current().to_string(),
            }),
            Row::NewTag => name(Naming::NewTag {
                at: "HEAD".to_string(),
            }),
            Row::AddRemote => name(Naming::AddRemote),
            Row::Branch(index) if index < self.branches.len() => actions(Target::Branch(index)),
            Row::Tag(index) if index < self.tags.len() => actions(Target::Tag(index)),
            Row::Remote(index) if index < self.remotes.len() => actions(Target::Remote(index)),
            _ => Stage::List,
        };
        None
    }

    /// Enter in the list. In the popup a branch is switched to at once, and what is typed is
    /// the new branch's, tag's or remote's name.
    fn open_selected(&mut self) -> Option<Request> {
        let row = self.selected_row()?;
        let name = self.query.trim().to_string();
        match row {
            Row::Branch(index) if let Some(command) = self.picking => {
                self.command(Target::Branch(index), command)
            }
            Row::Branch(index) if self.tab.is_some() && !self.branches[index].is_current => {
                Some(Request::Checkout(self.branches[index].clone()))
            }
            Row::NewBranch if !name.is_empty() => Some(Request::NewBranch {
                name,
                from: self.current().to_string(),
            }),
            Row::NewTag if !name.is_empty() => Some(Request::NewTag {
                name,
                at: "HEAD".to_string(),
            }),
            Row::AddRemote if !name.is_empty() => {
                self.stage = Stage::Name {
                    naming: Naming::RemoteUrl { name },
                    text: String::new(),
                };
                None
            }
            row => self.open_row(row),
        }
    }

    /// Enter: one step further; the request when there is one to carry out.
    pub fn open(&mut self) -> Option<Request> {
        match std::mem::replace(&mut self.stage, Stage::List) {
            Stage::List => self.open_selected(),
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
            Command::Undo | Command::Revert | Command::CherryPick => {
                let hash = self.commit.as_ref().map(|commit| commit.hash.clone())?;
                match command {
                    Command::Undo => Request::UndoCommit { hash },
                    Command::CherryPick => Request::CherryPickCommit { hash },
                    _ => Request::RevertCommit { hash },
                }
            }
            Command::CheckoutDetached => Request::CheckoutTag { name },
            Command::Merge => Request::Merge(name),
            Command::Rebase => Request::Rebase(name),
            Command::Delete => Request::Delete { name, force: false },
            Command::PushTag => Request::PushTag { name },
            Command::Operation(operation) => Request::Remote(operation),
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
            Command::Tag => {
                self.name_tag(&name);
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
                    let mut commands = Vec::new();
                    if !branch.upstream.is_empty() && !branch.is_gone {
                        commands.push(Command::Operation(Operation::Update));
                    }
                    if self.has_remotes() {
                        commands
                            .extend([Operation::Push, Operation::Fetch].map(Command::Operation));
                    }
                    commands.extend([Command::NewBranchFrom, Command::Rename]);
                    return commands;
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
                Command::Operation(Operation::PushTags),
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
            Target::Commit => {
                let is_head = self.commit.as_ref().is_some_and(|commit| commit.is_head);
                let mut commands = if is_head {
                    vec![Command::Undo, Command::Revert]
                } else {
                    vec![Command::Revert, Command::CherryPick]
                };
                commands.extend([
                    Command::NewBranchFrom,
                    Command::Tag,
                    Command::CheckoutDetached,
                ]);
                commands
            }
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
            is_gone: false,
            age: String::new(),
        }
    }

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.into(),
            commit: "1a2b3c4".into(),
            age: String::new(),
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
        popup.open_row(Row::NewBranch);
        assert!(matches!(popup.stage(), Stage::Name { .. }));
        assert!(
            popup.back(),
            "<Esc> closes it: the list is the panel behind"
        );
        let mut popup = example();
        popup.open_row(Row::NewTag);
        assert!(matches!(popup.stage(), Stage::Name { .. }));
        assert!(!popup.back(), "<Esc> keeps the popup and its list");
    }

    #[test]
    fn a_click_picks_the_action_drawn_there() {
        let mut popup = example();
        goto(&mut popup, &Row::Tag(0));
        popup.open();
        popup.drawn.replace(vec![Some(0), Some(1), None]);
        popup.click(1);
        // neither the empty line nor what is below it changes that
        popup.click(2);
        popup.click(9);
        popup.select(9);
        popup.open();
        assert_eq!(
            popup.stage(),
            &Stage::Name {
                naming: Naming::NewBranch {
                    from: "v1.0".to_string()
                },
                text: String::new()
            }
        );
    }

    #[test]
    fn a_name_already_taken_is_said_while_typing() {
        let mut popup = example();
        popup.open_row(Row::NewBranch);
        "featur".chars().for_each(|c| popup.type_char(c));
        assert_eq!(popup.name_problem(), None);
        popup.type_char('e');
        assert_eq!(
            popup.name_problem().as_deref(),
            Some("There is already a branch 'feature'")
        );
        // renaming starts with the name it has, which is no problem
        let mut popup = example();
        goto(&mut popup, &Row::Branch(1));
        popup.open();
        popup.move_by(4);
        popup.open();
        assert_eq!(popup.typed(), "feature");
        assert_eq!(popup.name_problem(), None);
    }

    fn tabbed() -> Branches {
        let mut gone = branch("gone", false, false);
        gone.upstream = "origin/gone".into();
        gone.is_gone = true;
        let mut branches = example().branches;
        branches.insert(2, gone);
        branches.push(branch("origin/api", true, false));
        Branches::new(branches, vec![tag("v1.0")], vec![remote("origin")]).with_tabs()
    }

    fn typing(text: &str) -> Branches {
        let mut popup = tabbed();
        text.chars().for_each(|c| popup.type_char(c));
        popup
    }

    #[test]
    fn enter_switches_to_the_branch_at_once_in_the_popup() {
        let mut popup = typing("feat");
        assert_eq!(
            popup.open(),
            Some(Request::Checkout(branch("feature", false, false)))
        );
        // there is nothing to switch to on the current one: its actions show
        let mut popup = typing("main");
        assert_eq!(popup.selected_row(), Some(Row::Branch(0)));
        assert_eq!(popup.open(), None);
        assert!(matches!(popup.stage(), Stage::Commands { .. }));
    }

    #[test]
    fn a_name_nothing_has_is_one_to_create() {
        let mut popup = typing("fix/typo");
        assert_eq!(popup.rows(), [Row::NewBranch]);
        assert_eq!(
            popup.open(),
            Some(Request::NewBranch {
                name: "fix/typo".into(),
                from: "main".into()
            })
        );
        // after what it finds, and not at all when that is its very name
        assert_eq!(typing("feat").rows().last(), Some(&Row::NewBranch));
        assert_eq!(
            typing("feature").rows(),
            [Row::Title("Local"), Row::Branch(1)]
        );
        assert!(typing("feature/").rows().is_empty(), "no branch ends so");

        let mut popup = typing("v2");
        popup.next_tab();
        assert_eq!(
            popup.open(),
            Some(Request::NewTag {
                name: "v2".into(),
                at: "HEAD".into()
            })
        );
        let mut popup = typing("fork");
        popup.next_tab();
        popup.next_tab();
        assert_eq!(popup.open(), None, "it needs an address");
        "url".chars().for_each(|c| popup.type_char(c));
        assert_eq!(
            popup.open(),
            Some(Request::AddRemote {
                name: "fork".into(),
                url: "url".into()
            })
        );
    }

    #[test]
    fn remote_branches_that_are_here_too_show_only_when_their_remote_is_typed() {
        let names = |popup: &Branches| -> Vec<String> {
            let rows = popup.rows().into_iter().filter_map(|row| match row {
                Row::Branch(index) => Some(popup.branch(index).name.clone()),
                _ => None,
            });
            rows.collect()
        };
        assert_eq!(names(&tabbed()), ["main", "feature", "gone", "origin/api"]);
        assert_eq!(names(&typing("main")), ["main"]);
        assert_eq!(names(&typing("origin/")), ["origin/main", "origin/api"]);
        assert_eq!(typing("main").counts(), (1, 4));
    }

    #[test]
    fn space_opens_the_actions_and_their_keys_do_them() {
        let mut popup = typing("feat");
        assert_eq!(popup.key(' '), None);
        assert_eq!(popup.query(), "feat", "not typed");
        assert_eq!(popup.key('z'), None, "no action has it");
        assert_eq!(popup.key('m'), Some(Request::Merge("feature".into())));

        let mut popup = typing("nothing-yet");
        popup.key(' ');
        assert_eq!(popup.stage(), &Stage::List, "nothing to act on");

        // a key means one thing in each menu, and never moves the selection
        let mut popup = example();
        popup.branches[0].upstream = "origin/main".into();
        popup.open_commit("1a2b3c4d5e6f", "added a line", true);
        for target in [
            Target::Branch(0),
            Target::Branch(1),
            Target::Branch(2),
            Target::Tag(0),
            Target::Remote(0),
            Target::Commit,
        ] {
            let keys = popup.command_keys(target);
            let unique: HashSet<char> = keys.iter().copied().collect();
            assert_eq!(unique.len(), keys.len(), "{target:?}: {keys:?}");
            assert!(!unique.contains(&'j') && !unique.contains(&'k'), "{keys:?}");
        }
    }

    #[test]
    fn the_current_branch_is_updated_and_pushed_from_its_actions() {
        let mut popup = tabbed();
        popup.branches[0].upstream = "origin/main".into();
        popup.open();
        assert_eq!(popup.key('p'), Some(Request::Remote(Operation::Push)));
        // without a remote there is nowhere to send it
        let alone = Branches::new(vec![branch("main", false, true)], Vec::new(), Vec::new());
        assert_eq!(alone.command_keys(Target::Branch(0)), ['n', 'R']);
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
                "Revert it: its opposite comes back, for you to commit",
                "New branch from it…",
                "Tag it…",
                "Look at it (no branch)",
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
            [
                "Revert it: its opposite comes back, for you to commit",
                "Cherry-pick it onto main",
                "New branch from it…",
                "Tag it…",
                "Look at it (no branch)",
            ]
        );
        let hash = "1a2b3c4d5e6f".to_string();
        assert_eq!(popup.key('p'), Some(Request::CherryPickCommit { hash }));
        popup.open_commit("1a2b3c4d5e6f", "older work", false);
        let name = "1a2b3c4d".to_string();
        assert_eq!(popup.key('c'), Some(Request::CheckoutTag { name }));
        popup.open_commit("1a2b3c4d5e6f", "older work", false);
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
                Row::Title("Local"),
                Row::Branch(0),
                Row::Branch(1),
                Row::Title("Tags"),
                Row::Tag(0),
                Row::Title("Remotes"),
                Row::Remote(0),
                Row::Remote(1),
            ]
        );
        goto(&mut popup, &Row::Remote(1));
        assert_eq!(popup.selected_row(), Some(Row::Remote(1)));
        "feat".chars().for_each(|c| popup.type_char(c));
        assert_eq!(popup.rows(), [Row::Title("Local"), Row::Branch(1)]);
        assert_eq!(popup.selected_row(), Some(Row::Branch(1)));
        // the remote's copy of a branch that is here shows once its remote is typed
        popup.set_query("origin/");
        assert_eq!(popup.rows(), [Row::Title("On the remote"), Row::Branch(2)]);
        // with no tags or remotes yet, their groups are where the first one is made
        let bare = Branches::new(vec![branch("main", false, true)], Vec::new(), Vec::new());
        assert_eq!(
            bare.rows(),
            [
                Row::Title("Local"),
                Row::Branch(0),
                Row::Title("Tags"),
                Row::NewTag,
                Row::Title("Remotes"),
                Row::AddRemote,
            ]
        );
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
                "Switch to it",
                "New branch from it…",
                "Merge into main",
                "Rebase main onto it",
                "Rename…",
                "Delete"
            ]
        );
        popup.move_by(2);
        assert_eq!(popup.open(), Some(Request::Merge("feature".into())));

        // the current branch is sent and fetched, branched from or renamed
        assert_eq!(
            popup.command_labels(Target::Branch(0)),
            ["Push", "Fetch", "New branch from it…", "Rename…"]
        );
    }

    #[test]
    fn a_remote_branch_can_be_taken_off_the_remote_once_confirmed() {
        let mut popup = example();
        popup.set_query("origin/");
        goto(&mut popup, &Row::Branch(2));
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(Target::Branch(2)),
            [
                "Switch to it",
                "New branch from it…",
                "Merge into main",
                "Rebase main onto it",
                "Take it off the remote"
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
                "Look at it (no branch)",
                "New branch from it…",
                "Send to the remote",
                "Send every tag",
                "Delete"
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
        popup.move_by(4);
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
        assert_eq!(popup.open_row(Row::NewTag), None, "New Tag asks for a name");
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
                "Fetch",
                "Push main here",
                "Forget its branches that are gone",
                "Change its address…",
                "Remove"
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
        assert_eq!(popup.open_row(Row::AddRemote), None, "it asks for the name");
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
        assert_eq!(
            popup.open_row(Row::NewBranch),
            None,
            "New Branch asks for a name"
        );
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
        popup.open_row(Row::NewBranch);
        assert!(!popup.back(), "back to the list");
        assert!(popup.back(), "then the popup closes");
    }
}
