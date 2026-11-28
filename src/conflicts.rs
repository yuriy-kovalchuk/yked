//! The Conflicts dialog: the files with conflicts, each to accept from one
//! side or to merge; when none are left, how to finish (continue the rebase) or abort.

use std::path::{Path, PathBuf};

use crate::git::merge::Operation;

pub struct Conflicts {
    root: PathBuf,
    files: Vec<PathBuf>,
    selected: usize,
    /// What stopped at the conflicts, which says how to finish.
    pub operation: Operation,
}

impl Conflicts {
    pub fn new(root: &Path, files: Vec<PathBuf>, operation: Operation) -> Self {
        Self {
            root: root.to_path_buf(),
            files,
            selected: 0,
            operation,
        }
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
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

    pub fn selected_file(&self) -> Option<&Path> {
        self.files.get(self.selected).map(PathBuf::as_path)
    }

    pub fn move_by(&mut self, rows: isize) {
        let last = self.files.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(rows).min(last);
    }

    pub fn select(&mut self, row: usize) {
        if row < self.files.len() {
            self.selected = row;
        }
    }

    /// The files still in conflict, after one was resolved; the selection stays in place.
    pub fn refresh(&mut self, files: Vec<PathBuf>, operation: Operation) {
        self.files = files;
        self.operation = operation;
        self.move_by(0);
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
        conflicts.refresh(vec![root.join("a.txt")], Operation::Merge);
        assert_eq!(
            conflicts.selected_file(),
            Some(root.join("a.txt").as_path())
        );
        conflicts.refresh(Vec::new(), Operation::Rebase);
        assert_eq!(conflicts.selected_file(), None);
    }
}
