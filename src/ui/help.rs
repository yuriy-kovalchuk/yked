//! The `:help` popup: section titles, short explanations, then keys and what they do.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme::{BORDER_STYLE, DIM_HINT_STYLE as HINT_STYLE};
use crate::help::{Help, Row};
use crate::popup::QueryInput;

const TITLE_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xcc, 0x78, 0x32))
    .add_modifier(Modifier::BOLD);
const TEXT_STYLE: Style = Style::new().fg(Color::Rgb(0x9a, 0x9e, 0xa6));
const KEYS_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
/// Columns the keys take before their description.
const KEYS_WIDTH: usize = 30;
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its rows and the first shown.
pub fn render(frame: &mut Frame, help: &Help, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame(frame, area, " Help: keys and commands ");
    let [header, input, rule, rows] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);

    let hint = " type to filter (a key like Ctrl+R or a word like delete)   ↑↓ scroll   esc close";
    frame.render_widget(Paragraph::new(Span::styled(hint, HINT_STYLE)), header);
    let prompt = format!(" {SEARCH_ICON} ");
    let entries = help
        .rows()
        .iter()
        .filter(|row| matches!(row, Row::Entry { .. }))
        .count();
    // the query, with the window keeping its cursor in sight
    let (shown_prompt, shown_text, column) = super::input_window(
        usize::from(input.width),
        &prompt,
        help.query(),
        help.cursor(),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(shown_prompt, HINT_STYLE),
            Span::raw(shown_text),
        ])),
        input,
    );
    frame.render_widget(
        Paragraph::new(Line::styled(format!("{entries} entries "), HINT_STYLE).right_aligned()),
        input,
    );
    frame.set_cursor_position((input.x + column, input.y));
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(BORDER_STYLE),
        rule,
    );

    let lines: Vec<Line> = help
        .rows()
        .iter()
        .skip(help.top())
        .take(rows.height.into())
        .map(row_line)
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, help.top())
}

/// Nearly the whole screen: there is a lot to read.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 9 / 10).clamp(60, 120);
    let height = (screen.height * 9 / 10).clamp(12, 60);
    super::popup_area(screen, width, height, |free| free / 2)
}

fn row_line(row: &Row) -> Line<'static> {
    match row {
        Row::Title(title) => Line::styled(format!(" {title}"), TITLE_STYLE),
        Row::Text(text) => Line::styled(format!("   {text}"), TEXT_STYLE),
        Row::Entry { keys, what } => Line::from(vec![
            Span::styled(format!("   {keys:<KEYS_WIDTH$}"), KEYS_STYLE),
            Span::raw(" "),
            Span::raw(*what),
        ]),
        Row::Blank => Line::raw(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_line_up_their_descriptions() {
        let short = row_line(&Row::Entry {
            keys: "u".to_string(),
            what: "undo",
        });
        let long = row_line(&Row::Entry {
            keys: "<Space>e  <M-1>".to_string(),
            what: "tree",
        });
        let start = |line: &Line| line.spans[0].content.chars().count();
        assert_eq!(start(&short), start(&long));
        assert_eq!(short.spans[0].style, KEYS_STYLE);
    }
}
