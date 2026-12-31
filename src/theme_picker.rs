//! `<Space>us` → the theme's row: every theme as a list, typing narrows it, `<CR>` takes it.
//! The session draws the whole screen with the selected one meanwhile.

use crate::popup::QueryInput;
use crate::text::moved_within;
use crate::ui::palettes::{self, Palette};

pub struct ThemePicker {
    /// Every theme, in the order the settings panel lists them.
    themes: Vec<Palette>,
    query: String,
    cursor: usize,
    /// Indexes into `themes` of those whose name contains the query.
    shown: Vec<usize>,
    selected: usize,
    /// Whether closing it goes back to the settings panel, where it was opened from.
    pub is_from_settings: bool,
}

impl ThemePicker {
    /// The list with the theme called `current` selected.
    pub fn new(current: &str) -> Self {
        let mut picker = Self {
            themes: palettes::all().to_vec(),
            query: String::new(),
            cursor: 0,
            shown: Vec::new(),
            selected: 0,
            is_from_settings: true,
        };
        picker.narrow();
        picker.select_named(current);
        picker
    }

    /// The themes whose name contains the query (ignoring case).
    pub fn shown(&self) -> impl Iterator<Item = &Palette> {
        self.shown.iter().map(|&index| &self.themes[index])
    }

    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The theme `<CR>` takes.
    pub fn chosen(&self) -> Option<Palette> {
        let index = *self.shown.get(self.selected)?;
        Some(self.themes[index])
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.shown.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.shown.len() {
            self.selected = row;
        }
    }

    /// Selects the theme called `name`, or the first one when it isn't shown.
    fn select_named(&mut self, name: &str) {
        let index = self.shown().position(|theme| theme.name == name);
        self.selected = index.unwrap_or(0);
    }

    fn narrow(&mut self) {
        let chosen = self.chosen().map_or("", |theme| theme.name);
        let query = self.query.to_lowercase();
        self.shown = (0..self.themes.len())
            .filter(|&index| self.themes[index].name.to_lowercase().contains(&query))
            .collect();
        self.select_named(chosen);
    }
}

impl QueryInput for ThemePicker {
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
    fn typing_narrows_the_list_and_the_chosen_theme_follows() {
        let mut picker = ThemePicker::new("graphite");
        assert_eq!(picker.shown_count(), palettes::all().len());
        assert_eq!(picker.chosen().unwrap().name, "graphite");
        picker.move_by(1);
        assert_eq!(picker.chosen().unwrap().name, "catppuccin-latte");
        // the movement stops at the ends of the list
        picker.move_by(-100);
        assert_eq!(picker.chosen().unwrap().name, "graphite");
        picker.move_by(100);
        assert_eq!(picker.chosen().unwrap().name, "tokyo-night");
        picker.move_by(-100);
        for c in "CAT".chars() {
            picker.type_char(c);
        }
        // the query ignores case: both catppuccins remain, the first one chosen
        assert_eq!(picker.shown_count(), 2);
        assert_eq!(picker.chosen().unwrap().name, "catppuccin-latte");
        // nothing matches: nothing is chosen
        picker.type_char('z');
        assert!(picker.chosen().is_none());
        // the theme in force is selected at first, and stays so while it is shown
        let mut picker = ThemePicker::new("nord");
        assert_eq!(picker.chosen().unwrap().name, "nord");
        picker.type_char('o');
        assert_eq!(picker.chosen().unwrap().name, "nord");
    }
}
