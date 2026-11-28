//! The `:help` popup: section titles, short explanations, then keys and what they do.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::help::{Help, Row};

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x6f, 0x73, 0x7a));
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
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(
            " Help: keys and commands ",
            Style::new().add_modifier(Modifier::BOLD),
        ))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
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
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt.clone(), HINT_STYLE),
            Span::raw(help.query()),
        ])),
        input,
    );
    frame.render_widget(
        Paragraph::new(Line::styled(format!("{entries} entries "), HINT_STYLE).right_aligned()),
        input,
    );
    let typed = prompt.chars().count() + help.query().chars().count();
    frame.set_cursor_position((
        input.x + (typed as u16).min(input.width.saturating_sub(1)),
        input.y,
    ));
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
    let width = (screen.width * 9 / 10).clamp(60, 120).min(screen.width);
    let height = (screen.height * 9 / 10).clamp(12, 60).min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height - height) / 2;
    Rect::new(x, y, width, height)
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
