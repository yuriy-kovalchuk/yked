//! A popup's list of things to pick by name (the themes, the languages): typing narrows it, and
//! what was selected stays so while it is shown.

use crate::popup::QueryInput;
use crate::text::moved_within;

/// Something picked by its name.
pub trait Named {
    fn name(&self) -> &str;

    /// Whether what was typed (in lowercase) finds it.
    fn fits(&self, query: &str) -> bool {
        self.name().to_lowercase().contains(query)
    }
}

pub struct NamePicker<T> {
    /// All of them, in the order listed.
    items: Vec<T>,
    query: String,
    cursor: usize,
    /// Indexes into `items` of those that fit the query.
    shown: Vec<usize>,
    selected: usize,
}

impl<T: Named + Copy> NamePicker<T> {
    /// The list of `items` with the one called `current` selected.
    pub fn of(items: Vec<T>, current: &str) -> Self {
        let mut picker = Self {
            shown: (0..items.len()).collect(),
            items,
            query: String::new(),
            cursor: 0,
            selected: 0,
        };
        picker.select_named(current);
        picker
    }

    /// Those that fit the query.
    pub fn shown(&self) -> impl Iterator<Item = &T> {
        self.shown.iter().map(|&index| &self.items[index])
    }

    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The one `<CR>` takes.
    pub fn chosen(&self) -> Option<T> {
        let index = *self.shown.get(self.selected)?;
        Some(self.items[index])
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.shown.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.shown.len() {
            self.selected = row;
        }
    }

    /// Selects the one called `name`, or the first when it isn't shown.
    fn select_named(&mut self, name: &str) {
        let index = self.shown().position(|item| item.name() == name);
        self.selected = index.unwrap_or(0);
    }

    fn narrow(&mut self) {
        let chosen = self.chosen();
        let query = self.query.to_lowercase();
        self.shown = (0..self.items.len())
            .filter(|&index| self.items[index].fits(&query))
            .collect();
        self.select_named(chosen.as_ref().map_or("", Named::name));
    }
}

impl<T: Named + Copy> QueryInput for NamePicker<T> {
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
