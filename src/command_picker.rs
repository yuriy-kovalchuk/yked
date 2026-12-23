//! `<Space>sc`: the `:` commands run before, newest first; typing parts of one narrows them,
//! `<CR>` runs the chosen one again and `<Tab>` puts it on the `:` line to change it first.

use std::cell::Cell;
use std::cmp::Reverse;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::popup::QueryInput;
use crate::text::moved_within;

pub struct CommandPicker {
    /// Newest first.
    commands: Vec<String>,
    query: String,
    cursor: usize,
    shown: Vec<Shown>,
    selected: usize,
    /// The first row shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    matcher: Matcher,
}

/// A command that fits the query.
struct Shown {
    /// Into `commands`.
    index: usize,
    /// The chars the query matched.
    matched: Vec<usize>,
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
            scroll: Cell::new(0),
            matcher: Matcher::new(Config::DEFAULT),
        };
        picker.narrow();
        picker
    }

    /// The commands that fit the query, the best first, the newest before older ones as good;
    /// each with the chars that matched.
    pub fn shown(&self) -> impl Iterator<Item = (&str, &[usize])> {
        self.shown
            .iter()
            .map(|shown| (self.commands[shown.index].as_str(), &shown.matched[..]))
    }

    /// How many commands there are, whatever is typed.
    pub fn count(&self) -> usize {
        self.commands.len()
    }

    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The command `<CR>` runs.
    pub fn chosen(&self) -> Option<&str> {
        let shown = self.shown.get(self.selected)?;
        Some(&self.commands[shown.index])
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
        // not `Pattern::parse`: `$`, `^` and `!` are common in commands, so they stay themselves
        let pattern = Pattern::new(
            &self.query,
            CaseMatching::Smart,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut chars = Vec::new();
        let mut found = Vec::new();
        for (index, command) in self.commands.iter().enumerate() {
            let mut matched = Vec::new();
            let text = Utf32Str::new(command, &mut chars);
            let Some(score) = pattern.indices(text, &mut self.matcher, &mut matched) else {
                continue;
            };
            let matched = matched.into_iter().map(|at| at as usize).collect();
            found.push((score, Shown { index, matched }));
        }
        // a stable sort: the newest first among equals
        found.sort_by_key(|(score, _)| Reverse(*score));
        self.shown = found.into_iter().map(|(_, shown)| shown).collect();
        self.selected = 0;
        self.scroll.set(0);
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

    impl CommandPicker {
        fn set_query(&mut self, query: &str) {
            self.edit_query(|typed| *typed = query.to_string());
        }
    }

    fn shown(picker: &CommandPicker) -> Vec<&str> {
        picker.shown().map(|(command, _)| command).collect()
    }

    #[test]
    fn parts_of_a_command_find_it_and_its_signs_are_only_signs() {
        let history = ["%s/foo/bar/g", "w", "g/todo/d", "$", "qa!"].map(str::to_string);
        let mut picker = CommandPicker::new(&history);
        picker.set_query("sbar");
        let found: Vec<_> = picker.shown().collect();
        assert_eq!(found, [("%s/foo/bar/g", &[1, 7, 8, 9][..])]);
        for (query, command) in [("$", "$"), ("!", "qa!"), ("todo d", "g/todo/d")] {
            picker.set_query(query);
            assert_eq!(shown(&picker), [command], "{query}");
        }
        assert_eq!(picker.count(), 5);
    }

    #[test]
    fn newest_first_and_typing_narrows_the_list() {
        let history = ["w", "s/a/b/", "noh", "S/c/d/"].map(str::to_string);
        let mut picker = CommandPicker::new(&history);
        assert_eq!(shown(&picker), ["S/c/d/", "noh", "s/a/b/", "w"]);
        picker.move_by(1);
        assert_eq!(picker.chosen(), Some("noh"));
        for c in "s/".chars() {
            picker.type_char(c);
        }
        assert_eq!(shown(&picker), ["S/c/d/", "s/a/b/"]);
        assert_eq!(picker.chosen(), Some("S/c/d/"));
        picker.type_char('x');
        assert_eq!(picker.chosen(), None);
    }
}
