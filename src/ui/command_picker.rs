//! `<Space>sc`: the commands run before, with the typed filter above them.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::selection_style;
use super::theme::{border_style, hint_style};
use crate::command_picker::CommandPicker;
use crate::popup::QueryInput;

const WIDTH: u16 = 64;
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, picker: &CommandPicker, screen: Rect) -> (Rect, usize) {
    let height = (screen.height / 2).clamp(8, 20);
    let area = super::popup_area(screen, WIDTH, height, |room| room / 3);
    let inner = super::popup_frame(frame, area, " Command History ");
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
        " No commands yet   Esc close"
    } else {
        " Enter run it   Esc close"
    };
    frame.render_widget(Paragraph::new(Span::styled(hint, hint_style())), keys);
    let height = usize::from(rows.height);
    let top = picker.selected().saturating_sub(height.saturating_sub(1));
    let width = usize::from(rows.width);
    let lines: Vec<Line> = picker
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, command)| {
            let text = format!(" :{command}");
            let padding = width.saturating_sub(text.chars().count());
            let line = Line::raw(format!("{text}{}", " ".repeat(padding)));
            if index == picker.selected() {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}
