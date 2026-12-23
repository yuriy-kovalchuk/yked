//! The Conflicts dialog: the files with conflicts, each to accept from one side or to merge.
//! Resolved ones stay listed, saying how; when none are left, how to finish (continue the
//! rebase) or abort.

use std::path::{Path, PathBuf};

use crate::git::merge::{self, Operation, Sides};
use crate::text::moved_within;

/// Files past this many aren't looked into, so a huge merge opens at once.
const MAX_DESCRIBED: usize = 40;

pub struct ConflictFile {
    pub path: PathBuf,
    /// `2 conflicts`, or which side deleted it.
    pub detail: String,
    /// How it was resolved: `yours`, `theirs`, `merged`.
    pub resolved: Option<&'static str>,
}

pub struct Conflicts {
    root: PathBuf,
    rows: Vec<ConflictFile>,
    selected: usize,
    /// What stopped at the conflicts, which says how to finish.
    pub operation: Operation,
    pub sides: Sides,
    /// `a` waits for a second one before it aborts.
    pub is_aborting: bool,
}

impl Conflicts {
    pub fn new(root: &Path, files: Vec<PathBuf>, operation: Operation) -> Self {
        let mut conflicts = Self {
            root: root.to_path_buf(),
            rows: Vec::new(),
            selected: 0,
            operation,
            sides: Sides::default(),
            is_aborting: false,
        };
        conflicts.refresh(files, operation, "");
        conflicts
    }

    /// The same, with what git tells of each file and of the two sides.
    pub fn read(root: &Path, files: Vec<PathBuf>, operation: Operation) -> Self {
        let mut conflicts = Self::new(root, files, operation);
        conflicts.sides = merge::sides(root);
        for row in conflicts.rows.iter_mut().take(MAX_DESCRIBED) {
            row.detail = merge::describe(root, &row.path);
        }
        conflicts
    }

    pub fn rows(&self) -> &[ConflictFile] {
        &self.rows
    }

    /// The files still in conflict.
    pub fn files(&self) -> Vec<&Path> {
        let left = self.rows.iter().filter(|row| row.resolved.is_none());
        left.map(|row| row.path.as_path()).collect()
    }

    /// A file as shown: from the repository's top folder.
    pub fn name(&self, file: &Path) -> String {
        file.strip_prefix(&self.root)
            .unwrap_or(file)
            .display()
            .to_string()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The selected file, while it is in conflict.
    pub fn selected_file(&self) -> Option<&Path> {
        let row = self.rows.get(self.selected)?;
        row.resolved.is_none().then_some(&row.path)
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.rows.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.rows.len() {
            self.selected = row;
        }
    }

    /// The files still in conflict, after some were resolved, `how` they were; the selection
    /// moves off a resolved one to the next that isn't.
    pub fn refresh(&mut self, files: Vec<PathBuf>, operation: Operation, how: &'static str) {
        self.operation = operation;
        for row in &mut self.rows {
            if files.contains(&row.path) {
                row.resolved = None;
            } else if row.resolved.is_none() {
                row.resolved = Some(how);
            }
        }
        for path in files {
            if !self.rows.iter().any(|row| row.path == path) {
                self.rows.push(ConflictFile {
                    path,
                    detail: String::new(),
                    resolved: None,
                });
            }
        }
        let count = self.rows.len();
        let next = (0..count)
            .map(|step| (self.selected + step) % count)
            .find(|&index| self.rows[index].resolved.is_none());
        self.selected = next.unwrap_or(self.selected);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_stays_on_a_file_as_others_are_resolved() {
        let root = Path::new("/repo");
        let files = ["a.txt", "b.txt", "c.txt"]
            .map(|name| root.join(name))
            .to_vec();
        let mut conflicts = Conflicts::new(root, files, Operation::Merge);
        conflicts.move_by(5);
        assert_eq!(
            conflicts.selected_file(),
            Some(root.join("c.txt").as_path())
        );
        assert_eq!(conflicts.name(&root.join("c.txt")), "c.txt");
        conflicts.refresh(vec![root.join("a.txt")], Operation::Merge, "yours");
        assert_eq!(
            conflicts.selected_file(),
            Some(root.join("a.txt").as_path())
        );
        conflicts.refresh(Vec::new(), Operation::Rebase, "merged");
        assert_eq!(conflicts.selected_file(), None);
        // the resolved ones stay, saying how
        let how: Vec<_> = conflicts.rows().iter().map(|row| row.resolved).collect();
        assert_eq!(how, [Some("merged"), Some("yours"), Some("yours")]);
    }
}
