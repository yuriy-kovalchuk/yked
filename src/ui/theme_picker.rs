//! `<Space>us` → the theme's row: every theme with a look at its colours, the typed filter
//! above them.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::conflicts::Drawn;
use super::search::{
    NOTHING, ROOMY_HEIGHT, SELECTED_BAR, accent_style, found_of, render_clickable_keys,
    render_nothing, render_query, render_rule, tab_style,
};
use super::text_line::selection_style;
use crate::input::Key;
use crate::popup::QueryInput;
use crate::theme_picker::ThemePicker;
use crate::ui::palettes::{self, Palette};

const WIDTH: u16 = 52;
/// The column a theme's name takes before its colour chips.
const NAME_COLUMN: usize = 24;

/// Draws the popup over `screen`; returns where its rows and its keys are.
pub fn render(frame: &mut Frame, picker: &ThemePicker, screen: Rect) -> Drawn {
    let height = (screen.height / 2).clamp(10, 22);
    let area = super::popup_frame::popup_area(screen, WIDTH, height, |room| room / 3);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, input, rule, rows, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    let tab = Span::styled(" Themes ", tab_style());
    frame.render_widget(Paragraph::new(Line::from(vec![Span::raw(" "), tab])), title);
    let (shown, all) = (picker.shown_count(), palettes::all().len());
    let status = found_of(shown, all, "theme", !picker.typed().is_empty());
    render_query(frame, picker, "Type a theme's name", status, input);
    render_rule(frame, rule);
    let hints = [
        ("Enter", "take", Key::plain(KeyCode::Enter)),
        ("↓", "next", Key::plain(KeyCode::Down)),
        ("↑", "previous", Key::plain(KeyCode::Up)),
        ("Esc", "back", Key::plain(KeyCode::Esc)),
    ];
    let keys = render_clickable_keys(frame, &hints, keys);
    if shown == 0 {
        render_nothing(frame, NOTHING, "No theme has that in its name", rows);
        return ((rows, 0), keys);
    }
    let height = usize::from(rows.height);
    let top = super::text_line::scrolled_to(0, picker.selected(), height);
    let lines: Vec<Line> = picker
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, theme)| theme_line(index == picker.selected(), theme, rows.width.into()))
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    ((rows, top), keys)
}

/// A theme's row: its name, then a chip of its keyword, string and number colours — the
/// selected row's highlight goes under them, their own colours stay on top.
fn theme_line(selected: bool, theme: &Palette, width: usize) -> Line<'static> {
    let mut line = Line::from(vec![
        Span::styled(if selected { SELECTED_BAR } else { " " }, accent_style()),
        Span::raw(format!(" {:<NAME_COLUMN$}", theme.name)),
        Span::styled("██ ", Style::new().fg(theme.keyword)),
        Span::styled("██ ", Style::new().fg(theme.string)),
        Span::styled("██", Style::new().fg(theme.number)),
    ]);
    line.push_span(" ".repeat(width.saturating_sub(line.width())));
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
