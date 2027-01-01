//! The merge window: yours | result | theirs, lined up, conflicts in red,
//! one-sided changes in blue, what the result took in green; a bar marks the current change.

use std::ops::Range;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::diff::{
    added_style, code_line, file_title, gap_style, line_number_style, modified_style, text_width,
    window_rows,
};
use super::project::separator_style;
use super::search::{
    ClickableKey, SELECTED_BAR, accent_style, render_clickable_keys, render_question, title_style,
};
use super::theme::{self, dim_hint_style};
use crate::git::FileStatus;
use crate::git::merge::RegionKind;
use crate::input::Key;
use crate::merge_view::{MergeRow, MergeView, Resolution};

fn conflict_style() -> Style {
    Style::new().bg(theme::active().conflict_background)
}
fn done_style() -> Style {
    Style::new().fg(theme::git_color(FileStatus::Added))
}

#[derive(Clone, Copy)]
enum Pane {
    Ours,
    Result,
    Theirs,
}

/// Narrower than this the result goes below the two sides, so that lines stay readable.
const ROOMY_WIDTH: u16 = 110;

/// Draws the window over `screen` (all of it but the status and message lines); returns its
/// keys.
pub fn render(frame: &mut Frame, view: &MergeView, screen: Rect) -> Vec<(Rect, Key)> {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let [title, heads, body, keys] = window_rows(inner);
    let mut right = Vec::new();
    if let Some((number, count)) = view.conflict_number() {
        let number = format!("conflict {number} of {count}   ");
        right.push(Span::styled(number, accent_style()));
    }
    let left = view.unresolved_count();
    right.push(if left == 0 {
        Span::styled("all resolved", done_style())
    } else {
        Span::raw(format!("{left} left"))
    });
    let line = file_title(&view.title, right, title.width.into());
    frame.render_widget(Paragraph::new(line), title);

    // yours, result and theirs side by side, or the result below the other two
    let columns = |count: usize| {
        let mut columns = vec![Constraint::Length(1), Constraint::Fill(1)];
        for _ in 1..count {
            columns.extend([Constraint::Length(1), Constraint::Fill(1)]);
        }
        Layout::horizontal(columns)
    };
    let (mut bars, mut dividers) = (Vec::new(), Vec::new());
    let panes: Vec<(Pane, Rect, Rect)> = if inner.width >= ROOMY_WIDTH {
        let [_, ours_head, _, result_head, _, theirs_head] = columns(3).areas(heads);
        let [bar, ours, first, result, second, theirs] = columns(3).areas(body);
        bars.push(bar);
        dividers.extend([first, second]);
        vec![
            (Pane::Ours, ours_head, ours),
            (Pane::Result, result_head, result),
            (Pane::Theirs, theirs_head, theirs),
        ]
    } else {
        let [top, result_head, below] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(body);
        let [_, ours_head, _, theirs_head] = columns(2).areas(heads);
        let [bar, ours, divider, theirs] = columns(2).areas(top);
        let [_, result_head] = columns(1).areas(result_head);
        let [result_bar, result] = columns(1).areas(below);
        bars.extend([bar, result_bar]);
        dividers.push(divider);
        vec![
            (Pane::Ours, ours_head, ours),
            (Pane::Theirs, theirs_head, theirs),
            (Pane::Result, result_head, result),
        ]
    };

    let rows = view.rows();
    // the shorter pane says how far there is to scroll
    let heights = panes.iter().map(|(_, _, area)| usize::from(area.height));
    let height = heights.min().unwrap_or(0);
    let top = view.top.get().min(rows.len().saturating_sub(height));
    view.top.set(top);
    let digits = rows.len().max(1).to_string().len();
    let shown = |area: Rect| rows.iter().skip(top).take(area.height.into());

    let mut most = 0;
    for &(pane, _, area) in &panes {
        let texts = shown(area).filter_map(|row| pane_text(view, row, pane));
        let widest = texts
            .map(|(_, text, _)| text_width(text))
            .max()
            .unwrap_or(0);
        let room = usize::from(area.width).saturating_sub(digits + 2);
        most = most.max(widest.saturating_sub(room));
    }
    view.sideways.most.set(most);

    for &(pane, head, area) in &panes {
        let (name, side) = match pane {
            Pane::Ours => (" Yours", view.sides.yours.as_str()),
            Pane::Result => (" Result", ""),
            Pane::Theirs => (" Theirs", view.sides.theirs.as_str()),
        };
        let head_line = Line::from(vec![
            Span::styled(name, title_style()),
            Span::styled(format!("  {side}"), dim_hint_style()),
        ]);
        frame.render_widget(Paragraph::new(head_line), head);
        let lines: Vec<Line> = shown(area)
            .map(|row| pane_line(view, row, pane, digits, usize::from(area.width)))
            .collect();
        frame.render_widget(Paragraph::new(lines), area);
    }
    for area in bars {
        let marks: Vec<Line> = shown(area)
            .map(|row| {
                if view.current() == Some(row.region) {
                    Line::styled(SELECTED_BAR, accent_style())
                } else {
                    Line::raw(" ")
                }
            })
            .collect();
        frame.render_widget(Paragraph::new(marks), area);
    }
    for area in dividers {
        let rule = vec![Line::raw("│"); area.height.into()];
        frame.render_widget(Paragraph::new(rule).style(separator_style()), area);
    }
    render_bottom(frame, view, most > 0, keys)
}

/// The keys, or the question whether to leave.
fn render_bottom(
    frame: &mut Frame,
    view: &MergeView,
    has_long_lines: bool,
    area: Rect,
) -> Vec<(Rect, Key)> {
    let (enter, esc) = (Key::plain(KeyCode::Enter), Key::plain(KeyCode::Esc));
    if view.is_leaving {
        let answers = [("Enter", "leave", enter), ("Esc", "stay", esc)];
        return render_question(frame, "Leave? Your choices are lost.", &answers, area);
    }
    let mut hints: Vec<ClickableKey> = vec![
        ("y", "yours", Key::char('y')),
        ("t", "theirs", Key::char('t')),
        ("b", "both", Key::char('b')),
        ("x", "neither", Key::char('x')),
    ];
    if view.has_choices() {
        hints.push(("u", "undo", Key::char('u')));
    }
    if view.unresolved_count() == 0 {
        // what is left to do comes first
        hints.insert(0, ("Enter", "save", enter));
    }
    hints.extend([
        ("j", "next", Key::char('j')),
        ("k", "previous", Key::char('k')),
        ("Esc", "close", esc),
    ]);
    if has_long_lines || view.sideways.left.get() > 0 {
        hints.push(("h", "left", Key::char('h')));
        hints.push(("l", "right", Key::char('l')));
    }
    render_clickable_keys(frame, &hints, area)
}

/// A line's index, text and colours.
type PaneText<'a> = (usize, &'a str, &'a [(Range<usize>, String)]);

/// A pane's line of `row`.
fn pane_text<'a>(view: &'a MergeView, row: &MergeRow, pane: Pane) -> Option<PaneText<'a>> {
    let (line, (text, highlights)) = match pane {
        Pane::Ours => row.ours.map(|line| (line, view.ours_line(line))),
        Pane::Result => row.result.map(|line| (line, view.result_line(line))),
        Pane::Theirs => row.theirs.map(|line| (line, view.theirs_line(line))),
    }?;
    Some((line, text, highlights))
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
    let Some((line, text, highlights)) = pane_text(view, row, pane) else {
        let style = if is_changed {
            gap_style()
        } else {
            Style::new()
        };
        return Line::styled(" ".repeat(width), style);
    };
    let number = format!(" {:>digits$} ", line + 1);
    let mut code = code_line(
        text,
        highlights,
        background,
        &[],
        view.sideways.left.get(),
        width.saturating_sub(number.chars().count()),
    );
    code.spans.insert(
        0,
        Span::styled(number, line_number_style().patch(background)),
    );
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::merge::{Sides, Versions};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::Path;

    #[test]
    fn the_result_is_between_the_sides_or_below_them() {
        let versions = Versions {
            base: "a\nold\nc\n".into(),
            ours: "a\nmine\nc\n".into(),
            theirs: "a\nother\nc\n".into(),
            conflict: String::new(),
        };
        let sides = Sides {
            yours: "main".into(),
            theirs: "topic".into(),
            what: String::new(),
        };
        let mut view = MergeView::new(Path::new("x.txt"), "src/x.txt".into(), sides, &versions);
        let drawn = |view: &MergeView, width: u16, height: u16| -> Vec<String> {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, view, frame.area());
                })
                .unwrap();
            crate::testing::screen_rows(terminal.backend().buffer())
        };
        let row = |rows: &[String], text: &str| {
            let at = rows.iter().position(|row| row.contains(text));
            at.unwrap_or_else(|| panic!("{text} missing: {rows:#?}"))
        };
        let wide = drawn(&view, 140, 20);
        assert!(wide[1].contains(" x.txt   src"), "{}", wide[1]);
        assert!(wide[1].contains("conflict 1 of 1   1 left"), "{}", wide[1]);
        let heads = &wide[row(&wide, "Yours  main")];
        assert!(heads.contains("Result") && heads.contains("Theirs  topic"));
        let conflict = &wide[row(&wide, "2 mine")];
        assert!(conflict.contains("2 old") && conflict.contains("2 other"));
        assert!(conflict.contains(SELECTED_BAR), "{conflict}");
        row(&wide, "y yours  t theirs  b both  x neither");
        assert!(!wide.iter().any(|row| row.contains("Enter save")));

        let narrow = drawn(&view, 80, 20);
        assert!(row(&narrow, "2 mine") < row(&narrow, "Result"));
        assert!(row(&narrow, "Result") < row(&narrow, "2 old"));

        view.choose(Resolution::Theirs);
        let done = drawn(&view, 140, 20);
        assert!(done[1].contains("all resolved"), "{}", done[1]);
        row(&done, "Enter save");
        view.is_leaving = true;
        row(
            &drawn(&view, 80, 20),
            "Leave? Your choices are lost.   Enter leave",
        );
        for (width, height) in [(40, 8), (10, 4), (1, 1)] {
            drawn(&view, width, height);
        }
    }
}
