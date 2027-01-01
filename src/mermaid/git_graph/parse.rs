//! Reading a git graph's text, one command after another.

use std::collections::HashMap;

use super::{Commit, Flow, GitGraph, Look};
use crate::mermaid::Error;
use crate::mermaid::source::{Cursor, Source, unquoted};

pub fn read(source: &Source) -> Result<GitGraph, Error> {
    let option = |name: &str, default| source.config.is(&format!("gitGraph.{name}"), default);
    let main = source.config.get("gitGraph.mainBranchName");
    let mut reader = Reader {
        cursor: source.cursor(),
        flow: Flow::default(),
        branches: vec![Branch {
            name: main.unwrap_or("main").to_string(),
            order: source.config.number("gitGraph.mainBranchOrder"),
            head: None,
        }],
        branch_named: HashMap::new(),
        commits: Vec::new(),
        commit_named: HashMap::new(),
        current: 0,
    };
    let name = reader.branches[0].name.clone();
    reader.branch_named.insert(name, 0);
    reader.flow();
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.command()?;
    }
    let mut graph = reader.finish();
    graph.shows_branches = option("showBranches", true);
    graph.shows_labels = option("showCommitLabel", true);
    graph.turns_labels = option("rotateCommitLabel", true);
    graph.is_parallel = option("parallelCommits", false);
    Ok(graph)
}

struct Branch {
    name: String,
    order: Option<f32>,
    /// Its last commit.
    head: Option<usize>,
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    flow: Flow,
    branches: Vec<Branch>,
    branch_named: HashMap<String, usize>,
    commits: Vec<Commit>,
    commit_named: HashMap<String, usize>,
    current: usize,
}

/// What a command says after its name: `id: "x" tag: "y"`.
#[derive(Default)]
struct Options {
    id: Option<String>,
    tags: Vec<String>,
    look: Option<Look>,
    parent: Option<String>,
    order: Option<f32>,
}

impl Reader<'_> {
    /// `LR:` after `gitGraph`.
    fn flow(&mut self) {
        self.cursor.skip_spaces();
        for (name, flow) in [("LR", Flow::Right), ("TB", Flow::Down), ("BT", Flow::Up)] {
            if self.cursor.eat(name) {
                self.flow = flow;
                self.cursor.skip_spaces();
                self.cursor.eat(":");
            }
        }
    }

    fn command(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let word = self.cursor.take_while(|c| !c.is_whitespace() && c != ';');
        self.cursor.skip_spaces();
        match word {
            "commit" => {
                let options = self.options()?;
                let look = options.look.unwrap_or_default();
                self.commit(options, look, None);
            }
            "branch" => self.branch()?,
            "checkout" | "switch" => self.current = self.known_branch()?,
            "merge" => self.merge()?,
            "cherry-pick" => self.cherry_pick()?,
            _ => {
                self.cursor = here.clone();
                if !self.cursor.skips_description() {
                    return Err(here.unexpected());
                }
            }
        }
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }

    /// A word, or a text in quotes.
    fn value(&mut self) -> Result<String, Error> {
        let value = match self.cursor.quoted() {
            Some(text) => text,
            None => unquoted(self.cursor.take_while(|c| !c.is_whitespace() && c != ';')),
        };
        if value.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok(value.to_string())
    }

    fn options(&mut self) -> Result<Options, Error> {
        let mut options = Options::default();
        loop {
            self.cursor.skip_spaces();
            if matches!(self.cursor.peek(), None | Some('\n' | ';')) {
                return Ok(options);
            }
            if self.cursor.peek() == Some('"') {
                // a message, which is not shown
                self.value()?;
                continue;
            }
            let here = self.cursor.clone();
            let name = self.cursor.take_while(|c| c.is_ascii_alphabetic());
            self.cursor.skip_spaces();
            if !self.cursor.eat(":") {
                return Err(here.unexpected());
            }
            self.cursor.skip_spaces();
            let value = self.value()?;
            match name {
                "id" => options.id = Some(value),
                "tag" => options.tags.push(value),
                "parent" => options.parent = Some(value),
                "msg" => {}
                "order" => {
                    let order = value.parse().ok().filter(|order: &f32| order.is_finite());
                    options.order = Some(order.ok_or_else(|| here.error("an order is a number"))?);
                }
                "type" => {
                    options.look = Some(match &*value {
                        "NORMAL" => Look::Normal,
                        "REVERSE" => Look::Reverse,
                        "HIGHLIGHT" => Look::Highlight,
                        _ => return Err(here.error(format!("there is no type '{value}'"))),
                    });
                }
                _ => return Err(here.unexpected()),
            }
        }
    }

    /// Makes a commit on the current branch.
    fn commit(&mut self, options: Options, look: Look, other: Option<usize>) {
        let id = options.id.unwrap_or_default();
        let index = self.commits.len();
        let branch = &mut self.branches[self.current];
        self.commits.push(Commit {
            id: id.clone(),
            tags: options.tags,
            look,
            branch: self.current,
            parent: branch.head.replace(index),
            other,
        });
        if !id.is_empty() {
            self.commit_named.insert(id, index);
        }
    }

    fn known_branch(&mut self) -> Result<usize, Error> {
        let here = self.cursor.clone();
        let name = self.value()?;
        let found = self.branch_named.get(&name).copied();
        found.ok_or_else(|| here.error(format!("there is no branch '{name}'")))
    }

    fn branch(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let name = self.value()?;
        let options = self.options()?;
        let index = self.branches.len();
        if self.branch_named.insert(name.clone(), index).is_some() {
            return Err(here.error(format!("there is a branch '{name}' already")));
        }
        self.branches.push(Branch {
            name,
            order: options.order,
            head: self.branches[self.current].head,
        });
        self.current = index;
        Ok(())
    }

    fn merge(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let from = self.known_branch()?;
        let options = self.options()?;
        if from == self.current {
            return Err(here.error("a branch can't be merged into itself"));
        }
        let head = self.branches[from].head;
        let head = head.ok_or_else(|| here.error("there is nothing to merge"))?;
        let look = options.look.unwrap_or(Look::Merge);
        self.commit(options, look, Some(head));
        Ok(())
    }

    fn cherry_pick(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let mut options = self.options()?;
        // the id names what is picked, and not the commit that is made
        let id = options.id.take();
        let id = id.ok_or_else(|| here.error("a cherry-pick needs the id of a commit"))?;
        let picked = self.commit_named.get(&id).copied();
        let picked = picked.ok_or_else(|| here.error(format!("there is no commit '{id}'")))?;
        let commit = &self.commits[picked];
        if commit.branch == self.current {
            return Err(here.error(format!("'{id}' is on this branch already")));
        }
        let is_merge = commit.other.is_some() && commit.look != Look::CherryPick;
        let mut parents = commit.parent.into_iter().chain(commit.other);
        match &options.parent {
            Some(name) if !parents.any(|parent| self.commits[parent].id == *name) => {
                return Err(here.error(format!("'{name}' is no parent of '{id}'")));
            }
            None if is_merge => {
                return Err(here.error(format!("'{id}' is a merge: name the parent to follow")));
            }
            _ => {}
        }
        if options.tags.is_empty() {
            let parent = options.parent.take();
            let parent = parent.map_or(String::new(), |parent| format!(" | parent: {parent}"));
            options.tags.push(format!("cherry-pick: {id}{parent}"));
        }
        // an empty tag is how the text asks for none
        options.tags.retain(|tag| !tag.is_empty());
        self.commit(options, Look::CherryPick, Some(picked));
        Ok(())
    }

    /// The graph with its branches in order: those that name none come first, after `main`.
    fn finish(mut self) -> GitGraph {
        let count = self.branches.len() as f32;
        let order_of = |index: usize| {
            let unnamed = index as f32 / count;
            self.branches[index].order.unwrap_or(unnamed)
        };
        let mut order: Vec<usize> = (0..self.branches.len()).collect();
        order.sort_by(|&a, &b| order_of(a).total_cmp(&order_of(b)));
        let mut lanes = vec![0; order.len()];
        for (lane, &branch) in order.iter().enumerate() {
            lanes[branch] = lane;
        }
        for commit in &mut self.commits {
            commit.branch = lanes[commit.branch];
        }
        let mut name = |&branch: &usize| std::mem::take(&mut self.branches[branch].name);
        GitGraph {
            flow: self.flow,
            branches: order.iter().map(&mut name).collect(),
            commits: self.commits,
            shows_branches: true,
            shows_labels: true,
            turns_labels: true,
            is_parallel: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(text: &str) -> GitGraph {
        read(&Source::read(text)).unwrap()
    }

    #[test]
    fn commits_know_where_they_come_from() {
        let graph = graph(
            "gitGraph\ncommit id:\"a\"\nbranch dev\ncommit id: \"b\" tag: \"v1\" type: REVERSE\n\
             checkout main\ncommit\nmerge dev tag:\"v2\"\nswitch dev\n\
             commit id:\"c\" msg: \"x\"\ncheckout main\ncherry-pick id:\"c\"",
        );
        let read: Vec<_> = graph
            .commits
            .iter()
            .map(|c| (&*c.id, c.branch, c.parent, c.other, c.look))
            .collect();
        assert_eq!(
            read,
            [
                ("a", 0, None, None, Look::Normal),
                ("b", 1, Some(0), None, Look::Reverse),
                ("", 0, Some(0), None, Look::Normal),
                ("", 0, Some(2), Some(1), Look::Merge),
                ("c", 1, Some(1), None, Look::Normal),
                ("", 0, Some(3), Some(4), Look::CherryPick),
            ]
        );
        assert_eq!(graph.commits[3].tags, ["v2"]);
        assert_eq!(graph.commits[5].tags, ["cherry-pick: c"]);
    }

    #[test]
    fn branches_with_an_order_come_after_the_others() {
        let text = "%%{init: {'gitGraph': {'mainBranchOrder': 2}}}%%\ngitGraph TB:\ncommit\n\
                    branch t1 order: 3\nbranch t2\nbranch t3\nbranch t4 order: 1";
        let graph = graph(text);
        assert_eq!(graph.branches, ["t2", "t3", "t4", "main", "t1"]);
        assert_eq!(graph.flow, Flow::Down);
    }

    #[test]
    fn what_git_would_refuse_is_an_error() {
        for command in [
            "checkout nope",
            "branch main",
            "merge main",
            "merge nope",
            "cherry-pick id:\"nope\"",
            "commit type: BLUE",
            "push",
        ] {
            let error = read(&Source::read(&format!("gitGraph\ncommit\n{command}"))).unwrap_err();
            assert!(
                matches!(error, Error::Invalid { line: 3, .. }),
                "{command}: {error:?}"
            );
        }
    }

    #[test]
    fn a_cherry_pick_is_of_another_branch_and_names_the_parent_of_a_merge() {
        let text = "gitGraph\ncommit id:\"a\"\nbranch dev\ncommit id:\"b\"\ncheckout main\n\
                    commit id:\"c\"\nmerge dev id:\"m\"\ncheckout dev\n";
        let pick = |options: &str| read(&Source::read(&format!("{text}cherry-pick {options}")));
        for options in ["id:\"b\"", "id:\"m\"", "id:\"m\" parent:\"a\""] {
            let error = pick(options).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 9, .. }), "{error:?}");
        }
        for options in ["id:\"c\"", "id:\"m\" parent:\"c\"", "id:\"m\" parent:\"b\""] {
            assert!(pick(options).is_ok(), "{options}");
        }
    }
}
