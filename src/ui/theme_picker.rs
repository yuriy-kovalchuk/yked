//! `<Space>us` → the theme's row: every theme with a look at its colours, the typed filter
//! above them.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::selection_style;
use super::theme::{border_style, hint_style};
use crate::popup::QueryInput;
use crate::theme_picker::ThemePicker;
use crate::ui::palettes::Palette;

const WIDTH: u16 = 52;
const SEARCH_ICON: &str = "\u{f002}";
/// The column a theme's name takes before its colour chips.
const NAME_COLUMN: usize = 24;

/// Draws the popup over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, picker: &ThemePicker, screen: Rect) -> (Rect, usize) {
    let height = (screen.height / 2).clamp(8, 20);
    let area = super::popup_area(screen, WIDTH, height, |room| room / 3);
    let inner = super::popup_frame(frame, area, " Themes ");
    let [header, rule, rows, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    super::input(
        frame,
        header,
        &format!(" {SEARCH_ICON} "),
        picker.typed(),
        picker.cursor(),
    );
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(border_style()),
        rule,
    );
    let hint = if picker.shown_count() == 0 {
        " No theme matches   Esc back"
    } else {
        " Enter take   Esc back"
    };
    frame.render_widget(Paragraph::new(Span::styled(hint, hint_style())), keys);
    let height = usize::from(rows.height);
    let top = picker.selected().saturating_sub(height.saturating_sub(1));
    let lines: Vec<Line> = picker
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, theme)| theme_line(index == picker.selected(), theme))
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}

/// A theme's row: its name, then a chip of its keyword, string and number colours — the
/// selected row's highlight goes under them, their own colours stay on top.
fn theme_line(selected: bool, theme: &Palette) -> Line<'static> {
    let mut line = Line::from(vec![
        Span::raw(format!("  {:<NAME_COLUMN$}", theme.name)),
        Span::styled("██ ", Style::new().fg(theme.keyword)),
        Span::styled("██ ", Style::new().fg(theme.string)),
        Span::styled("██", Style::new().fg(theme.number)),
    ]);
    if selected {
        line = line.patch_style(selection_style());
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn the_picker_draws_every_theme_with_its_colours() {
        let picker = ThemePicker::new();
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &picker, frame.area());
            })
            .unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        let text = rows.join("\n");
        assert!(text.contains("Themes"), "{text}");
        assert!(text.contains("darcula"), "{text}");
        // the first row is selected: it carries the selection's background (the popup is 52
        // wide in the 60-column terminal, so its rows start at column 5)
        let buffer = terminal.backend().buffer();
        let selected_y = rows.iter().position(|row| row.contains("darcula")).unwrap();
        assert_eq!(
            buffer[(7, selected_y as u16)].bg,
            selection_style().bg.unwrap()
        );
    }

    #[test]
    fn typing_narrows_what_the_picker_draws() {
        let mut picker = ThemePicker::new();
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
        assert!(!text.contains("darcula"), "{text}");
    }
}
