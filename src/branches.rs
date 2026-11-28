//! The Git Branches popup: New Branch, then the local and remote branches
//! (typing filters them); a branch opens its actions; new names are typed in place; risky
//! actions are confirmed. It only chooses: the session carries out the request it hands back.

use crate::git::branch::Branch;
use crate::git::remote::Operation;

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
    /// Merge this branch into the current one.
    Merge(String),
    /// Rebase the current branch onto this one.
    Rebase(String),
    /// Update Project, Push or Fetch, from the top of the popup.
    Remote(Operation),
}

/// What a branch's actions list offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Checkout,
    NewBranchFrom,
    Merge,
    Rebase,
    Rename,
    Delete,
}

/// What a typed name is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Naming {
    NewBranch { from: String },
    Rename { from: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    List,
    /// A branch's actions, one selected.
    Commands {
        branch: usize,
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
    Remote(Operation),
    NewBranch,
    Branch(usize),
}

#[derive(Debug)]
pub struct Branches {
    branches: Vec<Branch>,
    query: String,
    /// Index into the pickable rows of the list.
    selected: usize,
    stage: Stage,
}

impl Branches {
    pub fn new(branches: Vec<Branch>) -> Self {
        Self {
            branches,
            query: String::new(),
            selected: 0,
            stage: Stage::List,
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

    /// The current branch's name, or "HEAD" when none is checked out.
    pub fn current(&self) -> &str {
        self.branches
            .iter()
            .find(|branch| branch.is_current)
            .map_or("HEAD", |branch| &branch.name)
    }

    /// The list as shown: New Branch, then Local and Remote branches matching the query.
    pub fn rows(&self) -> Vec<Row> {
        let query = self.query.to_lowercase();
        let matching = |remote: bool| -> Vec<Row> {
            self.branches
                .iter()
                .enumerate()
                .filter(|(_, branch)| branch.is_remote == remote)
                .filter(|(_, branch)| branch.name.to_lowercase().contains(&query))
                .map(|(index, _)| Row::Branch(index))
                .collect()
        };
        let mut rows = Vec::new();
        if query.is_empty() {
            // the popup's top
            rows.extend([Operation::Update, Operation::Push, Operation::Fetch].map(Row::Remote));
            rows.push(Row::NewBranch);
        }
        for (title, remote) in [("Local", false), ("Remote", true)] {
            let branches = matching(remote);
            if !branches.is_empty() {
                rows.push(Row::Title(title));
                rows.extend(branches);
            }
        }
        rows
    }

    /// The selected row of the list (titles can't be selected).
    pub fn selected_row(&self) -> Option<Row> {
        self.pickable().get(self.selected).copied()
    }

    /// A branch's actions, as labels.
    pub fn command_labels(&self, branch: usize) -> Vec<String> {
        let current = self.current();
        let name = &self.branches[branch].name;
        self.commands(branch)
            .into_iter()
            .map(|command| match command {
                Command::Checkout => "Checkout".to_string(),
                Command::NewBranchFrom => format!("New Branch from '{name}'…"),
                Command::Merge => format!("Merge '{name}' into '{current}'"),
                Command::Rebase => format!("Rebase '{current}' onto '{name}'"),
                Command::Rename => "Rename…".to_string(),
                Command::Delete => "Delete".to_string(),
            })
            .collect()
    }

    pub fn type_char(&mut self, c: char) {
        match &mut self.stage {
            Stage::List => {
                self.query.push(c);
                self.selected = 0;
            }
            Stage::Name { text, .. } => text.push(c),
            Stage::Commands { .. } | Stage::Confirm { .. } => {}
        }
    }

    pub fn backspace(&mut self) {
        match &mut self.stage {
            Stage::List => {
                self.query.pop();
                self.selected = 0;
            }
            Stage::Name { text, .. } => {
                text.pop();
            }
            Stage::Commands { .. } | Stage::Confirm { .. } => {}
        }
    }

    pub fn clear(&mut self) {
        match &mut self.stage {
            Stage::List => {
                self.query.clear();
                self.selected = 0;
            }
            Stage::Name { text, .. } => text.clear(),
            Stage::Commands { .. } | Stage::Confirm { .. } => {}
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        let move_in = |selected: usize, count: usize| {
            selected
                .saturating_add_signed(rows)
                .min(count.saturating_sub(1))
        };
        let commands = match &self.stage {
            Stage::Commands { branch, .. } => self.commands(*branch).len(),
            _ => 0,
        };
        match &mut self.stage {
            Stage::List => self.selected = move_in(self.selected, self.pickable().len()),
            Stage::Commands { selected, .. } => *selected = move_in(*selected, commands),
            Stage::Name { .. } | Stage::Confirm { .. } => {}
        }
    }

    /// A click on row `row` of what is shown.
    pub fn select(&mut self, row: usize) {
        match &mut self.stage {
            Stage::List => {
                let rows = self.rows();
                let Some(&clicked) = rows.get(row) else {
                    return;
                };
                if let Some(index) = self.pickable().iter().position(|&pick| pick == clicked) {
                    self.selected = index;
                }
            }
            Stage::Commands { selected, .. } => *selected = row,
            Stage::Name { .. } | Stage::Confirm { .. } => {}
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
                    Row::Branch(branch) => Stage::Commands {
                        branch,
                        selected: 0,
                    },
                    Row::Remote(operation) => return Some(Request::Remote(operation)),
                    Row::Title(_) => Stage::List,
                };
                None
            }
            Stage::Commands { branch, selected } => {
                let command = *self.commands(branch).get(selected)?;
                self.command(branch, command)
            }
            Stage::Name { naming, text } if text.trim().is_empty() => {
                self.stage = Stage::Name { naming, text };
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
            }),
            Stage::Confirm { request, .. } => Some(request),
        }
    }

    /// Esc: back to the list; true when already there, so the popup closes.
    pub fn back(&mut self) -> bool {
        let is_list = self.stage == Stage::List;
        self.stage = Stage::List;
        is_list
    }

    /// Asks `question` before `request` (after git refused it once).
    pub fn confirm(&mut self, question: String, request: Request) {
        self.stage = Stage::Confirm { question, request };
    }

    fn command(&mut self, branch: usize, command: Command) -> Option<Request> {
        let name = self.branches[branch].name.clone();
        let request = match command {
            Command::Checkout => Request::Checkout(self.branches[branch].clone()),
            Command::Merge => Request::Merge(name),
            Command::Rebase => Request::Rebase(name),
            Command::Delete => Request::Delete { name, force: false },
            Command::NewBranchFrom => {
                self.stage = Stage::Name {
                    naming: Naming::NewBranch { from: name },
                    text: String::new(),
                };
                return None;
            }
            Command::Rename => {
                let text = name.clone();
                self.stage = Stage::Name {
                    naming: Naming::Rename { from: name },
                    text,
                };
                return None;
            }
        };
        Some(request)
    }

    /// What can be done with a branch: less with the current one, no rename or delete for a
    /// remote one.
    fn commands(&self, branch: usize) -> Vec<Command> {
        let branch = &self.branches[branch];
        if branch.is_current {
            return vec![Command::NewBranchFrom, Command::Rename];
        }
        let mut commands = vec![
            Command::Checkout,
            Command::NewBranchFrom,
            Command::Merge,
            Command::Rebase,
        ];
        if !branch.is_remote {
            commands.extend([Command::Rename, Command::Delete]);
        }
        commands
    }

    fn pickable(&self) -> Vec<Row> {
        self.rows()
            .into_iter()
            .filter(|row| !matches!(row, Row::Title(_)))
            .collect()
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
        }
    }

    fn popup() -> Branches {
        Branches::new(vec![
            branch("main", false, true),
            branch("feature", false, false),
            branch("origin/main", true, false),
        ])
    }

    #[test]
    fn the_list_groups_branches_and_typing_filters_them() {
        let mut popup = popup();
        assert_eq!(
            popup.rows(),
            [
                Row::Remote(Operation::Update),
                Row::Remote(Operation::Push),
                Row::Remote(Operation::Fetch),
                Row::NewBranch,
                Row::Title("Local"),
                Row::Branch(0),
                Row::Branch(1),
                Row::Title("Remote"),
                Row::Branch(2),
            ]
        );
        popup.move_by(6);
        assert_eq!(
            popup.selected_row(),
            Some(Row::Branch(2)),
            "titles are skipped"
        );
        let mut top = self::popup();
        assert_eq!(top.open(), Some(Request::Remote(Operation::Update)));
        "feat".chars().for_each(|c| popup.type_char(c));
        assert_eq!(popup.rows(), [Row::Title("Local"), Row::Branch(1)]);
        assert_eq!(popup.selected_row(), Some(Row::Branch(1)));
    }

    #[test]
    fn a_branch_opens_its_actions_which_ask_for_requests() {
        let mut popup = popup();
        popup.move_by(5);
        assert_eq!(popup.open(), None);
        assert_eq!(
            popup.command_labels(1),
            [
                "Checkout",
                "New Branch from 'feature'…",
                "Merge 'feature' into 'main'",
                "Rebase 'main' onto 'feature'",
                "Rename…",
                "Delete"
            ]
        );
        popup.move_by(2);
        assert_eq!(popup.open(), Some(Request::Merge("feature".into())));

        // the current branch can only be branched from or renamed; remote ones not renamed
        assert_eq!(popup.command_labels(0).len(), 2);
        assert_eq!(popup.command_labels(2).len(), 4);
    }

    #[test]
    fn names_are_typed_in_place_and_esc_goes_back() {
        let mut popup = popup();
        popup.move_by(3);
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
        let mut popup = self::popup();
        popup.move_by(5);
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

        let mut popup = self::popup();
        popup.move_by(3);
        popup.open();
        assert!(!popup.back(), "back to the list");
        assert!(popup.back(), "then the popup closes");
    }
}
