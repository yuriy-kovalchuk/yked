//! The leader key's guide: a small window at the bottom right listing the keys that can
//! follow what was typed, each with what it does; a group (`+git`) opens more keys.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::which_key::Guide;

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const TITLE_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xcc, 0x78, 0x32))
    .add_modifier(Modifier::BOLD);
const KEY_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const ARROW_STYLE: Style = Style::new().fg(Color::Rgb(0x6f, 0x73, 0x7a));
const LABEL_STYLE: Style = Style::new().fg(Color::Rgb(0xa9, 0xb7, 0xc6));
const GROUP_STYLE: Style = Style::new().fg(Color::Rgb(0x98, 0x76, 0xaa));
const ARROW: &str = " → ";

/// Draws the guide in the bottom right corner of `area`; returns the rect of its rows, one
/// per key, for clicks.
pub fn render(frame: &mut Frame, guide: &Guide, area: Rect) -> Rect {
    let keys: Vec<String> = guide.items.iter().map(|item| item.key.notation()).collect();
    let key_width = keys
        .iter()
        .map(|key| key.chars().count())
        .max()
        .unwrap_or(0);
    let lines: Vec<Line> = guide
        .items
        .iter()
        .zip(&keys)
        .map(|(item, key)| {
            let label = if item.is_group {
                Span::styled(format!("+{}", item.label), GROUP_STYLE)
            } else {
                Span::styled(item.label, LABEL_STYLE)
            };
            Line::from(vec![
                Span::styled(format!(" {key:>key_width$}"), KEY_STYLE),
                Span::styled(ARROW, ARROW_STYLE),
                label,
                Span::raw(" "),
            ])
        })
        .collect();
    let title = format!(" {} ", guide.typed);
    let content_width = lines
        .iter()
        .map(Line::width)
        .chain([title.chars().count()])
        .max()
        .unwrap_or(0);
    // the border takes a column or a row on each side
    let width = (content_width as u16 + 2).min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let popup = Rect::new(area.right() - width, area.bottom() - height, width, height);
    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(title, TITLE_STYLE))
        .style(POPUP_STYLE);
    let rows = block.inner(popup);
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(lines), rows);
    rows
}
