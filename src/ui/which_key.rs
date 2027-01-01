//! The leader key's guide: a small window at the bottom right listing the keys that can
//! follow what was typed, each with what it does; a group (`+git`) opens more keys.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::search::{accent_style, tab_style};
use super::theme;
use crate::which_key::Guide;

fn group_style() -> Style {
    Style::new().fg(theme::active().field)
}
/// A longer list goes on in another column.
const MOST_ROWS: usize = 12;

/// Draws the guide in the bottom right corner of `area`; returns where each key went (nowhere
/// for one there was no room for), for clicks.
pub fn render(frame: &mut Frame, guide: &Guide, area: Rect) -> Vec<Rect> {
    let count = guide.items.len();
    let keys: Vec<String> = guide.items.iter().map(|item| item.key.notation()).collect();
    let widths = keys.iter().map(|key| key.chars().count());
    let key_width = widths.max().unwrap_or(0);
    let lines: Vec<Line> = guide
        .items
        .iter()
        .zip(&keys)
        .map(|(item, key)| {
            let label = if item.is_group {
                Span::styled(format!("+{}", item.label), group_style())
            } else {
                Span::raw(item.label)
            };
            Line::from(vec![
                Span::styled(format!("  {key:>key_width$}  "), accent_style()),
                label,
                Span::raw("  "),
            ])
        })
        .collect();
    let width = lines.iter().map(Line::width).max().unwrap_or(0).max(1);
    // the frame, the title and an empty row under it
    let most_rows = usize::from(area.height)
        .saturating_sub(4)
        .clamp(1, MOST_ROWS);
    let room = usize::from(area.width).saturating_sub(2);
    let columns = count.div_ceil(most_rows).min(room / width).max(1);
    let rows = count.div_ceil(columns);
    let gap = usize::from(usize::from(area.height) >= rows + 4);

    let title = Span::styled(format!(" {} ", guide.typed), tab_style());
    let popup_width = (columns * width).max(title.width() + 2) as u16 + 2;
    let popup_width = popup_width.min(area.width);
    let popup_height = ((rows + gap + 3) as u16).min(area.height);
    let popup = Rect::new(
        area.right() - popup_width,
        area.bottom() - popup_height,
        popup_width,
        popup_height,
    );
    let inner = super::popup_frame::popup_frame(frame, popup, "");
    let title = Line::from(vec![Span::raw(" "), title]);
    frame.render_widget(
        Paragraph::new(title),
        Rect {
            height: inner.height.min(1),
            ..inner
        },
    );
    let top = 1 + gap;
    lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let (x, y) = (index / rows * width, top + index % rows);
            let place = Rect::new(inner.x + x as u16, inner.y + y as u16, width as u16, 1)
                .intersection(inner);
            frame.render_widget(Paragraph::new(line), place);
            place
        })
        .collect()
}
