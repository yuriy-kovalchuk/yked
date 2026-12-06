//! The leader key's guide: a small window at the bottom right listing the keys that can
//! follow what was typed, each with what it does; a group (`+git`) opens more keys.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};

use super::theme;
use super::theme::{border_style, popup_style};
use crate::which_key::Guide;

fn title_style() -> Style {
    Style::new()
        .fg(theme::active().keyword)
        .add_modifier(Modifier::BOLD)
}
fn key_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
fn arrow_style() -> Style {
    Style::new().fg(theme::active().muted_dim)
}
fn label_style() -> Style {
    Style::new().fg(theme::active().foreground)
}
fn group_style() -> Style {
    Style::new().fg(theme::active().field)
}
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
                Span::styled(format!("+{}", item.label), group_style())
            } else {
                Span::styled(item.label, label_style())
            };
            Line::from(vec![
                Span::styled(format!(" {key:>key_width$}"), key_style()),
                Span::styled(ARROW, arrow_style()),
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
    super::clear(frame, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border_style())
        .title(Span::styled(title, title_style()))
        .style(popup_style());
    let rows = block.inner(popup);
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(lines), rows);
    rows
}
