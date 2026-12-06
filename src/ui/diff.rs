//! The side-by-side diff viewer: the last commit on the left, the current
//! text on the right, changed rows on their colours; plus the code drawing it shares with the
//! Commit dialog's diff.

use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ropey::Rope;

use super::theme::{TITLE_STYLE, border_style, hint_style};
use super::{theme, visible_line};
use crate::diff_view::{DiffView, Right, Side};
use crate::git::RowKind;
use crate::text::counted;

/// The diff colours: added lines on green, removed on grey, changed on blue, in the active
/// theme.
pub(super) fn added_style() -> Style {
    Style::new().bg(theme::active().add_ground)
}
pub(super) fn removed_style() -> Style {
    Style::new().bg(theme::active().removed_ground)
}
pub(super) fn modified_style() -> Style {
    Style::new().bg(theme::active().modified_ground)
}
/// Where one side has no line opposite the other's.
pub(super) fn gap_style() -> Style {
    Style::new().bg(theme::active().dim_row_background)
}
pub(super) fn line_number_style() -> Style {
    Style::new().fg(theme::active().text_faint)
}
fn arrow_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
/// The changed chars inside a changed row, brighter than the row.
fn changed_chars_style() -> Style {
    Style::new().bg(theme::active().changed_chars_background)
}

/// `text` in its syntax colours over `background` (brighter on the `changed` chars), fitted
/// to `width` columns and padded so the background fills them; later highlights go on top.
pub(super) fn code_line(
    text: &str,
    highlights: &[(Range<usize>, String)],
    background: Style,
    changed: &[Range<usize>],
    width: usize,
) -> Line<'static> {
    let text = Rope::from_str(text);
    let mut backgrounds = vec![background; text.len_chars() + 1];
    for columns in changed {
        for style in backgrounds.iter_mut().take(columns.end).skip(columns.start) {
            *style = changed_chars_style();
        }
    }
    let mut styles = backgrounds.clone();
    for (columns, name) in highlights {
        let colour = theme::style_for(name);
        let end = columns.end.min(styles.len());
        for index in columns.start.min(end)..end {
            styles[index] = backgrounds[index].patch(colour);
        }
    }
    let mut line = visible_line(text.slice(..), 0, width, &styles);
    let padding = width.saturating_sub(line.width());
    line.spans
        .push(Span::styled(" ".repeat(padding), background));
    line
}

/// Draws the viewer over `screen` (all of it but the status and message lines).
pub fn render(frame: &mut Frame, view: &DiffView, screen: Rect) {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    let inner = super::popup_frame(frame, area, &format!(" Diff: {} ", view.title));
    let [header, body] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(inner);
    let [left, divider, right] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(body);
    let [left_header, _, right_header] = Layout::horizontal([
        Constraint::Length(left.width),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(header);

    let changes = counted(view.change_count(), "change");
    frame.render_widget(
        Paragraph::new(Span::styled(format!(" {}", view.left_title), TITLE_STYLE)),
        left_header,
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {}", view.right_title), TITLE_STYLE),
            Span::styled(
                // a commit is history: nothing to roll back
                match view.right {
                    Right::Commit => format!("   {changes}   ]c [c jump   q close"),
                    Right::Editor | Right::WorkingTree => {
                        format!("   {changes}   ]c [c jump   >> roll back   q close")
                    }
                },
                hint_style(),
            ),
        ])),
        right_header,
    );

    // keep the scroll inside the rows
    let height = usize::from(body.height);
    let rows = view.rows();
    let top = view.top.get().min(rows.len().saturating_sub(height));
    view.top.set(top);
    let digits = rows.len().max(1).to_string().len();
    let (mut old_lines, mut new_lines) = (Vec::new(), Vec::new());
    let current = view.current_block().map(|block| block.rows.clone());
    let mut arrows = Vec::new();
    for (index, row) in rows.iter().enumerate().skip(top).take(height) {
        let (old_style, new_style) = match row.kind {
            RowKind::Same => (Style::new(), Style::new()),
            RowKind::Added => (gap_style(), added_style()),
            RowKind::Removed => (removed_style(), gap_style()),
            RowKind::Modified => (modified_style(), modified_style()),
        };
        old_lines.push(side_line(
            view.old_side(index),
            old_style,
            digits,
            left.width,
        ));
        new_lines.push(side_line(
            view.new_side(index),
            new_style,
            digits,
            right.width,
        ));
        // the arrow on the change `>>` would roll back
        let is_current = current.as_ref().is_some_and(|rows| rows.contains(&index));
        arrows.push(if is_current {
            Line::styled("»", arrow_style())
        } else {
            Line::styled("│", border_style())
        });
    }
    frame.render_widget(Paragraph::new(arrows), divider);
    frame.render_widget(Paragraph::new(old_lines), left);
    frame.render_widget(Paragraph::new(new_lines), right);
}

/// ` number code`, or a gap where this side has no line.
fn side_line(side: Option<Side>, background: Style, digits: usize, width: u16) -> Line<'static> {
    let width = usize::from(width);
    let Some(side) = side else {
        return Line::styled(" ".repeat(width), gap_style());
    };
    let number = format!(" {:>digits$} ", side.number);
    let mut line = code_line(
        side.text,
        side.highlights,
        background,
        side.changed,
        width.saturating_sub(number.chars().count()),
    );
    line.spans.insert(
        0,
        Span::styled(number, line_number_style().patch(background)),
    );
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::Path;

    #[test]
    fn both_sides_line_up_with_gaps_and_colours() {
        let view = DiffView::new(
            Path::new("x.rs"),
            "src/x.rs".into(),
            crate::diff_view::Right::WorkingTree,
            "fn a() {}\nkeep\n",
            "fn b() {}\nkeep\nadded\n",
        );
        let mut terminal = Terminal::new(TestBackend::new(60, 9)).unwrap();
        terminal
            .draw(|frame| render(frame, &view, frame.area()))
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        assert!(row(0).contains("Diff: src/x.rs"), "{}", row(0));
        assert!(row(1).contains("HEAD (last commit)") && row(1).contains("Working tree"));
        assert!(row(2).contains(" 1 fn a() {}") && row(2).contains(" 1 fn b() {}"));
        assert!(row(3).contains(" 2 keep") && row(3).matches("keep").count() == 2);
        // the added line on the right, a gap on the left
        assert!(row(4).contains(" 3 added"), "{}", row(4));
        assert_eq!(screen[(3, 4)].bg, gap_style().bg.unwrap());
        assert_eq!(screen[(3, 2)].bg, modified_style().bg.unwrap());
        let added_x = row(4).find("added").unwrap();
        let added_x = row(4)[..added_x].chars().count() as u16;
        assert_eq!(screen[(added_x, 4)].bg, added_style().bg.unwrap());
    }

    #[test]
    fn a_commits_diff_offers_no_roll_back() {
        let header = |right| {
            let view = DiffView::new(Path::new("x.rs"), "x.rs".into(), right, "a\n", "b\n");
            let mut terminal = Terminal::new(TestBackend::new(160, 6)).unwrap();
            terminal
                .draw(|frame| render(frame, &view, frame.area()))
                .unwrap();
            let screen = terminal.backend().buffer();
            (0..160)
                .map(|x| screen[(x, 1)].symbol())
                .collect::<String>()
        };
        assert!(header(Right::WorkingTree).contains(">> roll back"));
        let commit = header(Right::Commit);
        assert!(
            commit.contains("]c [c jump") && !commit.contains(">>"),
            "{commit}"
        );
    }
}
