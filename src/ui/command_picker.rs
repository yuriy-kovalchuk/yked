//! `<Space>sc`: the commands run before, with the typed filter above them, drawn as Search
//! Everywhere is.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::search::{
    CLOSE, KeyHint, NOTHING, ROOMY_HEIGHT, SELECT, SELECTED_BAR, accent_style, found_of, marked,
    render_keys, render_nothing, render_query, render_rule, tab_style,
};
use super::text_line::{scrolled_to, selection_style};
use super::theme::dim_hint_style;
use crate::command_picker::CommandPicker;
use crate::popup::QueryInput;

const KEYS: [KeyHint; 4] = [("Enter", "run"), ("Tab", "edit"), CLOSE, SELECT];

/// Draws the popup over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, picker: &CommandPicker, screen: Rect) -> (Rect, usize) {
    let width = (screen.width * 3 / 5).clamp(50, 100);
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
    let name = Span::styled(" Command History ", tab_style());
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::raw(" "), name])),
        title,
    );
    let is_narrowed = !picker.typed().is_empty();
    let status = found_of(picker.shown_count(), picker.count(), "command", is_narrowed);
    render_query(frame, picker, "Type part of a command", status, input);
    render_rule(frame, rule);
    render_keys(frame, &KEYS, keys);
    if picker.count() == 0 {
        let hint = "The : commands you run are kept here";
        render_nothing(frame, "No commands yet", hint, rows);
        return (rows, 0);
    }
    if picker.shown_count() == 0 {
        render_nothing(frame, NOTHING, "Ctrl+U clears what you typed", rows);
        return (rows, 0);
    }
    let height = usize::from(rows.height);
    let top = scrolled_to(picker.scroll.get(), picker.selected(), height);
    picker.scroll.set(top);
    let lines: Vec<Line> = picker
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, (command, matched))| {
            let is_selected = index == picker.selected();
            let line = command_line(command, matched, is_selected, rows.width.into());
            if is_selected {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}

/// ` :command`, the matched letters picked out, padded to `width`; a long one ends in `…`.
fn command_line(
    command: &str,
    matched: &[usize],
    is_selected: bool,
    width: usize,
) -> Line<'static> {
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut line = Line::from(vec![
        Span::styled(bar, accent_style()),
        Span::raw(" "),
        Span::styled(":", dim_hint_style()),
    ]);
    let chars: Vec<char> = command.chars().collect();
    for (index, span) in marked(&chars, 0..chars.len(), matched, Default::default())
        .into_iter()
        .enumerate()
    {
        // the last cell is for what is left out, the one before the edge stays free
        let is_last = index + 1 == chars.len();
        if line.width() + span.width() + 1 + usize::from(!is_last) > width {
            line.push_span(Span::styled("…", dim_hint_style()));
            break;
        }
        line.push_span(span);
    }
    let padding = width.saturating_sub(line.width());
    line.push_span(" ".repeat(padding));
    line
}
