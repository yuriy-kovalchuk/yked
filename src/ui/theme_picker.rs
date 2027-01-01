//! `<Space>us` → the theme's row: every theme with a look at its colours, the typed filter
//! above them.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Span;

use super::conflicts::Drawn;
use super::name_picker::{self, Words};
use crate::theme_picker::ThemePicker;
use crate::ui::palettes::Palette;

/// The column a theme's name takes before its colour chips.
const NAME_COLUMN: usize = 24;

const WORDS: Words = Words {
    title: " Themes ",
    noun: "theme",
    hint: "Type a theme's name",
    nothing: "No theme has that in its name",
};

/// Draws the popup over `screen`; returns where its rows and its keys are.
pub fn render(frame: &mut Frame, picker: &ThemePicker, screen: Rect) -> Drawn {
    name_picker::render(frame, picker, &WORDS, theme_row, screen)
}

/// A theme's name, then a chip of its keyword, string and number colours.
fn theme_row(theme: &Palette) -> Vec<Span<'static>> {
    vec![
        Span::raw(format!("{:<NAME_COLUMN$}", theme.name)),
        Span::styled("██ ", Style::new().fg(theme.keyword)),
        Span::styled("██ ", Style::new().fg(theme.string)),
        Span::styled("██", Style::new().fg(theme.number)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::QueryInput;
    use crate::ui::text_line::selection_style;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn the_picker_draws_every_theme_with_its_colours() {
        let picker = ThemePicker::new("graphite");
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &picker, frame.area());
            })
            .unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        let text = rows.join("\n");
        assert!(text.contains("Themes"), "{text}");
        assert!(text.contains("graphite"), "{text}");
        // the first row is selected: it carries the selection's background (the popup is 52
        // wide in the 60-column terminal, so its rows start at column 5)
        let buffer = terminal.backend().buffer();
        let selected_y = rows
            .iter()
            .position(|row| row.contains("graphite"))
            .unwrap();
        assert_eq!(
            buffer[(7, selected_y as u16)].bg,
            selection_style().bg.unwrap()
        );
    }

    #[test]
    fn typing_narrows_what_the_picker_draws() {
        let mut picker = ThemePicker::new("graphite");
        for c in "cat".chars() {
            picker.type_char(c);
        }
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &picker, frame.area());
            })
            .unwrap();
        let text = crate::testing::screen_rows(terminal.backend().buffer()).join("\n");
        assert!(text.contains("catppuccin-mocha"), "{text}");
        assert!(text.contains("catppuccin-latte"), "{text}");
        assert!(!text.contains("graphite"), "{text}");
    }
}
