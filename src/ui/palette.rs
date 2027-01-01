//! The command palette: each command's group and name, a toggle's switch and the usual keys
//! at the right; drawn as Search Everywhere is. A question takes the place of the keys.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::conflicts::Drawn;
use super::search::{
    NOTHING, ROOMY_HEIGHT, SELECTED_BAR, accent_style, found_of, marked, render_clickable_keys,
    render_nothing, render_query, render_question, render_rule, tab_style,
};
use super::settings::switch;
use super::text_line::{scrolled_to, selection_style};
use super::theme::dim_hint_style;
use crate::input::Key;
use crate::palette::{Item, Palette};
use crate::popup::QueryInput;

/// The column of the groups' names.
const GROUP_WIDTH: usize = 8;

/// Draws the popup over `screen`; returns where its rows and its keys are.
pub fn render(frame: &mut Frame, palette: &Palette, screen: Rect) -> Drawn {
    let width = (screen.width * 3 / 5).clamp(64, 90);
    let height = (screen.height * 3 / 5).clamp(10, 24);
    let area =
        super::popup_frame::popup_area(screen, width, height, |free| (screen.height / 8).min(free));
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, input, rule, rows, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let name = Span::styled(" Command Palette ", tab_style());
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::raw(" "), name])),
        title,
    );
    let is_narrowed = !palette.typed().is_empty();
    let status = found_of(
        palette.shown_count(),
        palette.count(),
        "command",
        is_narrowed,
    );
    render_query(frame, palette, "Type what you want to do", status, input);
    render_rule(frame, rule);
    let chosen = palette.chosen();
    let question = chosen
        .and_then(|entry| entry.asks)
        .filter(|_| palette.is_asking);
    let (enter, escape) = (Key::plain(KeyCode::Enter), Key::plain(KeyCode::Esc));
    let keys = match question {
        Some(question) => {
            let answers = [("Enter", "yes", enter), ("Esc", "no", escape)];
            render_question(frame, question, &answers, keys)
        }
        None => {
            let is_toggle = palette
                .shown()
                .nth(palette.selected())
                .is_some_and(|(item, _)| item.is_on.is_some());
            let hints = [
                ("Enter", if is_toggle { "toggle" } else { "run" }, enter),
                ("Esc", "close", escape),
                ("↓", "next", Key::plain(KeyCode::Down)),
                ("↑", "previous", Key::plain(KeyCode::Up)),
            ];
            render_clickable_keys(frame, &hints, keys)
        }
    };
    if palette.shown_count() == 0 {
        render_nothing(frame, NOTHING, "Ctrl+U clears what you typed", rows);
        return ((rows, 0), keys);
    }
    let height = usize::from(rows.height);
    let top = scrolled_to(palette.scroll.get(), palette.selected(), height);
    palette.scroll.set(top);
    let lines: Vec<Line> = palette
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, (item, matched))| {
            let is_selected = index == palette.selected();
            let line = item_line(item, matched, is_selected, rows.width.into());
            if is_selected {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    ((rows, top), keys)
}

/// `Git     Push           <Space>gp`, padded to `width`; the keys go first when it is narrow.
fn item_line(item: &Item, matched: &[usize], is_selected: bool, width: usize) -> Line<'static> {
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut line = Line::from(vec![
        Span::styled(bar, accent_style()),
        Span::raw(" "),
        Span::styled(
            format!("{:GROUP_WIDTH$}", item.entry.group),
            dim_hint_style(),
        ),
    ]);
    let name: Vec<char> = item.entry.name.chars().collect();
    line.spans
        .extend(marked(&name, 0..name.len(), matched, Style::new()));
    let state = item.is_on.map(|is_on| {
        let (text, style) = switch(if is_on { "on" } else { "off" });
        Span::styled(text, style)
    });
    let state_width = state.as_ref().map_or(0, Span::width);
    let mut keys = item.keys.clone();
    let used = line.width() + state_width;
    if used + keys.width() + 3 > width {
        keys.clear();
    }
    let padding = width.saturating_sub(used + keys.width() + 3);
    line.push_span(" ".repeat(padding));
    line.spans.extend(state);
    line.push_span("  ");
    line.push_span(Span::styled(keys, dim_hint_style()));
    line.push_span(" ");
    line
}
