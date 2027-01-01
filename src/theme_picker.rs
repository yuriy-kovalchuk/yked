//! `<Space>us` → the theme's row: every theme as a list, typing narrows it, `<CR>` takes it.
//! The session draws the whole screen with the selected one meanwhile.

use crate::name_picker::{NamePicker, Named};
use crate::ui::palettes::{self, Palette};

pub type ThemePicker = NamePicker<Palette>;

impl ThemePicker {
    /// The list with the theme called `current` selected, in the settings panel's order.
    pub fn new(current: &str) -> Self {
        Self::of(palettes::all().to_vec(), current)
    }
}

impl Named for Palette {
    fn name(&self) -> &str {
        self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::QueryInput;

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
