//! The merge window: yours | result | theirs, lined up, conflicts in red,
//! one-sided changes in blue, what the result took in green; `»` `«` mark the current change.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::diff::{added_style, code_line, gap_style, line_number_style, modified_style};
use super::theme;
use super::theme::{TITLE_STYLE, border_style, hint_style};
use crate::git::merge::RegionKind;
use crate::merge_view::{MergeRow, MergeView, Resolution};

fn conflict_style() -> Style {
    Style::new().bg(theme::active().conflict_background)
}
fn arrow_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}

#[derive(Clone, Copy)]
enum Pane {
    Ours,
    Result,
    Theirs,
}

/// Draws the window over `screen` (all of it but the status and message lines).
pub fn render(frame: &mut Frame, view: &MergeView, screen: Rect) {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    let inner = super::popup_frame(frame, area, &format!(" Merge: {} ", view.title));
    let [header, body, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let columns = [
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ];
    let [ours, left_arrow, result, right_arrow, theirs] = Layout::horizontal(columns).areas(body);
    let [ours_title, _, result_title, _, theirs_title] = Layout::horizontal(columns).areas(header);
    let left = view.unresolved_count();
    let left = match left {
        0 => "all resolved".to_string(),
        1 => "1 conflict left".to_string(),
        count => format!("{count} conflicts left"),
    };
    for (area, title) in [
        (ours_title, " Yours".to_string()),
        (result_title, format!(" Result: {left}")),
        (theirs_title, " Theirs".to_string()),
    ] {
        frame.render_widget(Paragraph::new(Span::styled(title, TITLE_STYLE)), area);
    }
    let hint = " ]c [c change   >> take yours   << take theirs (both: press both)   x neither   Ctrl+S save   q close";
    frame.render_widget(Paragraph::new(Span::styled(hint, hint_style())), keys);

    let rows = view.rows();
    let height = usize::from(body.height);
    let top = view.top.get().min(rows.len().saturating_sub(height));
    view.top.set(top);
    let digits = rows.len().max(1).to_string().len();
    let shown = || rows.iter().skip(top).take(height);
    let pane = |pane: Pane, width: u16| -> Vec<Line> {
        shown()
            .map(|row| pane_line(view, row, pane, digits, usize::from(width)))
            .collect()
    };
    frame.render_widget(Paragraph::new(pane(Pane::Ours, ours.width)), ours);
    frame.render_widget(Paragraph::new(pane(Pane::Result, result.width)), result);
    frame.render_widget(Paragraph::new(pane(Pane::Theirs, theirs.width)), theirs);
    let arrows = |mark: &'static str| -> Vec<Line> {
        shown()
            .map(|row| {
                if view.current() == Some(row.region) {
                    Line::styled(mark, arrow_style())
                } else {
                    Line::styled("│", border_style())
                }
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(arrows("»")), left_arrow);
    frame.render_widget(Paragraph::new(arrows("«")), right_arrow);
}

/// One pane's line of `row`: its number and code on the colour of what happened there.
fn pane_line(
    view: &MergeView,
    row: &MergeRow,
    pane: Pane,
    digits: usize,
    width: usize,
) -> Line<'static> {
    let region = view.region(row.region);
    let resolution = view.resolution(row.region);
    let is_changed = region.kind != RegionKind::Same;
    let changed_here = match pane {
        Pane::Ours => matches!(
            region.kind,
            RegionKind::Ours | RegionKind::Both | RegionKind::Conflict
        ),
        Pane::Theirs => matches!(
            region.kind,
            RegionKind::Theirs | RegionKind::Both | RegionKind::Conflict
        ),
        Pane::Result => is_changed,
    };
    let background = match pane {
        _ if !changed_here => Style::new(),
        _ if resolution == Resolution::Unresolved => conflict_style(),
        Pane::Result if resolution == Resolution::Ignored => Style::new(),
        Pane::Result => added_style(),
        Pane::Ours | Pane::Theirs => modified_style(),
    };
    let line = match pane {
        Pane::Ours => row.ours,
        Pane::Result => row.result,
        Pane::Theirs => row.theirs,
    };
    let Some(line) = line else {
        let style = if is_changed {
            gap_style()
        } else {
            Style::new()
        };
        return Line::styled(" ".repeat(width), style);
    };
    let (text, highlights) = match pane {
        Pane::Ours => view.ours_line(line),
        Pane::Result => view.result_line(line),
        Pane::Theirs => view.theirs_line(line),
    };
    let number = format!(" {:>digits$} ", line + 1);
    let mut code = code_line(
        text,
        highlights,
        background,
        &[],
        width.saturating_sub(number.chars().count()),
    );
    code.spans.insert(
        0,
        Span::styled(number, line_number_style().patch(background)),
    );
    code
}
