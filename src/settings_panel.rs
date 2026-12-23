//! `<Space>us` / `:settings`: the settings panel's state — the project's toggles and the theme
//! as a list, which row is selected, and the values as drawn. The session's settings stay the
//! source of truth; the panel takes them again when it opens and after each change.

use crate::settings::{Setting, Settings};
use crate::text::moved_within;

/// A drawn line of the panel: a group's heading, a gap between groups, or a row to select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Heading(&'static str),
    Gap,
    Setting(Setting),
    Theme,
}

/// The panel's lines, top to bottom; its rows (the toggles, then the theme) keep
/// `Setting::ALL`'s order.
pub const LINES: [Line; 11] = [
    Line::Heading("Editor"),
    Line::Setting(Setting::RelativeNumbers),
    Line::Setting(Setting::Whitespace),
    Line::Setting(Setting::AutoPairs),
    Line::Gap,
    Line::Heading("Project tree"),
    Line::Setting(Setting::ShowsHidden),
    Line::Setting(Setting::ShowsIgnored),
    Line::Gap,
    Line::Heading("Appearance"),
    Line::Theme,
];

#[derive(Debug)]
pub struct SettingsPanel {
    selected: usize,
    /// The values as drawn: `Setting::ALL`'s order, indexed by the setting.
    values: [bool; Setting::ALL.len()],
    /// The theme's name as drawn, on the row after the toggles.
    theme: String,
}

impl SettingsPanel {
    /// The rows: the toggles, then the theme.
    const ROWS: usize = Setting::ALL.len() + 1;

    /// The list as it is in `settings`, the first row selected.
    pub fn new(settings: &Settings) -> Self {
        Self {
            selected: 0,
            values: Setting::ALL.map(|setting| settings.get(setting)),
            theme: settings.theme().to_string(),
        }
    }

    /// Move the selection by `rows` (`j` / `k`), staying inside the list.
    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, Self::ROWS);
    }

    /// Select what the drawn line `line` shows (a click on the list); a heading or a gap
    /// selects nothing.
    pub fn select(&mut self, line: usize) {
        match LINES.get(line) {
            Some(Line::Setting(setting)) => self.selected = *setting as usize,
            Some(Line::Theme) => self.selected = Setting::ALL.len(),
            _ => {}
        }
    }

    /// Whether the drawn line `line` is the selected row.
    pub fn is_selected(&self, line: Line) -> bool {
        match line {
            Line::Setting(setting) => self.selected == setting as usize,
            Line::Theme => self.selected == Setting::ALL.len(),
            Line::Heading(_) | Line::Gap => false,
        }
    }

    /// The setting `<CR>` toggles; None on the theme's row, which opens the theme picker.
    pub fn selected(&self) -> Option<Setting> {
        Setting::ALL.get(self.selected).copied()
    }

    /// The theme's name as drawn.
    pub fn theme(&self) -> &str {
        &self.theme
    }

    /// Whether `setting` is on, as drawn.
    pub fn is_on(&self, setting: Setting) -> bool {
        self.values[setting as usize]
    }

    /// Take the values again after a change, so the panel draws what the project keeps.
    pub fn refresh(&mut self, settings: &Settings) {
        self.values = Setting::ALL.map(|setting| settings.get(setting));
        self.theme = settings.theme().to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_moves_inside_the_list() {
        let mut panel = SettingsPanel::new(&Settings::new(None));
        assert_eq!(panel.selected(), Some(Setting::RelativeNumbers));
        // past the toggles the theme's row is selected, and it toggles nothing
        panel.move_by(5);
        assert_eq!(panel.selected(), None);
        assert!(panel.is_selected(Line::Theme));
        panel.move_by(-1);
        assert_eq!(panel.selected(), Some(Setting::ShowsIgnored));
        // a click selects the drawn line's row; a heading, a gap or a line past the list
        // selects nothing
        panel.select(99);
        panel.select(0);
        panel.select(4);
        assert_eq!(panel.selected(), Some(Setting::ShowsIgnored));
        panel.select(2);
        assert_eq!(panel.selected(), Some(Setting::Whitespace));
        panel.select(10);
        assert_eq!(panel.selected(), None);
        assert!(panel.is_selected(Line::Theme));
        assert!(!panel.is_selected(Line::Setting(Setting::Whitespace)));
    }

    #[test]
    fn every_row_is_drawn_once_in_order() {
        let rows: Vec<_> = LINES
            .iter()
            .filter(|line| matches!(line, Line::Setting(_) | Line::Theme))
            .copied()
            .collect();
        let mut expected: Vec<_> = Setting::ALL.map(Line::Setting).to_vec();
        expected.push(Line::Theme);
        assert_eq!(rows, expected);
    }

    #[test]
    fn the_panel_draws_what_the_project_keeps() {
        let mut settings = Settings::new(None);
        let mut panel = SettingsPanel::new(&settings);
        assert!(!panel.is_on(Setting::Whitespace));
        settings.set(Setting::Whitespace, true);
        panel.refresh(&settings);
        assert!(panel.is_on(Setting::Whitespace));
    }

    #[test]
    fn the_panel_draws_the_theme_it_keeps() {
        let mut settings = Settings::new(None);
        let mut panel = SettingsPanel::new(&settings);
        assert_eq!(panel.theme(), "graphite");
        settings.set_theme("nord");
        panel.refresh(&settings);
        assert_eq!(panel.theme(), "nord");
    }
}
