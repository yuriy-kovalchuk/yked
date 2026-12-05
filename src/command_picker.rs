//! `<Space>sc`: the `:` commands run before, newest first; typing narrows them, `<CR>` runs
//! the chosen one again.

use crate::popup::QueryInput;
use crate::text::moved_within;

pub struct CommandPicker {
    /// Newest first.
    commands: Vec<String>,
    query: String,
    cursor: usize,
    /// Indexes into `commands` of those containing the query.
    shown: Vec<usize>,
    selected: usize,
}

impl CommandPicker {
    /// `commands` oldest first, as the history keeps them.
    pub fn new(commands: &[String]) -> Self {
        let mut picker = Self {
            commands: commands.iter().rev().cloned().collect(),
            query: String::new(),
            cursor: 0,
            shown: Vec::new(),
            selected: 0,
        };
        picker.narrow();
        picker
    }

    /// The commands containing the query (ignoring case), newest first.
    pub fn shown(&self) -> impl Iterator<Item = &str> {
        self.shown
            .iter()
            .map(|&index| self.commands[index].as_str())
    }

    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The command `<CR>` runs.
    pub fn chosen(&self) -> Option<&str> {
        let index = *self.shown.get(self.selected)?;
        Some(&self.commands[index])
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.shown.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.shown.len() {
            self.selected = row;
        }
    }

    fn narrow(&mut self) {
        let query = self.query.to_lowercase();
        self.shown = (0..self.commands.len())
            .filter(|&index| self.commands[index].to_lowercase().contains(&query))
            .collect();
        self.selected = 0;
    }
}

impl QueryInput for CommandPicker {
    fn typed(&self) -> &str {
        &self.query
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.narrow();
    }

    fn cursor(&self) -> usize {
        self.cursor
    }

    fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.query.chars().count());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_and_typing_narrows_the_list() {
        let history = ["w", "s/a/b/", "noh", "S/c/d/"].map(str::to_string);
        let mut picker = CommandPicker::new(&history);
        assert_eq!(
            picker.shown().collect::<Vec<_>>(),
            ["S/c/d/", "noh", "s/a/b/", "w"]
        );
        picker.move_by(1);
        assert_eq!(picker.chosen(), Some("noh"));
        for c in "s/".chars() {
            picker.type_char(c);
        }
        assert_eq!(picker.shown().collect::<Vec<_>>(), ["S/c/d/", "s/a/b/"]);
        assert_eq!(picker.chosen(), Some("S/c/d/"));
        picker.type_char('x');
        assert_eq!(picker.chosen(), None);
    }
}
