//! The merge window: yours | result | theirs, lined up, conflicts in red,
//! one-sided changes in blue, what the result took in green; `»` `«` mark the current change.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::diff::{ADDED_STYLE, GAP_STYLE, LINE_NUMBER_STYLE, MODIFIED_STYLE, code_line};
use crate::git::merge::RegionKind;
use crate::merge_view::{MergeRow, MergeView, Resolution};

const CONFLICT_STYLE: Style = Style::new().bg(Color::Rgb(0x5c, 0x35, 0x35));
const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const ARROW_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);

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
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(
            format!(" Merge: {} ", view.title),
            TITLE_STYLE,
        ))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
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
    frame.render_widget(Paragraph::new(Span::styled(hint, HINT_STYLE)), keys);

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
                    Line::styled(mark, ARROW_STYLE)
                } else {
                    Line::styled("│", BORDER_STYLE)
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
        _ if resolution == Resolution::Unresolved => CONFLICT_STYLE,
        Pane::Result if resolution == Resolution::Ignored => Style::new(),
        Pane::Result => ADDED_STYLE,
        Pane::Ours | Pane::Theirs => MODIFIED_STYLE,
    };
    let line = match pane {
        Pane::Ours => row.ours,
        Pane::Result => row.result,
        Pane::Theirs => row.theirs,
    };
    let Some(line) = line else {
        let style = if is_changed { GAP_STYLE } else { Style::new() };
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
    code.spans
        .insert(0, Span::styled(number, LINE_NUMBER_STYLE.patch(background)));
    code
}
