//! The side-by-side diff viewer: the last commit on the left, the current
//! text on the right, changed rows on their colours; plus the code drawing it shares with the
//! Commit dialog's diff.

use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
use ropey::Rope;

use super::{theme, visible_line};
use crate::diff_view::{DiffView, Right, Side};
use crate::git::RowKind;

/// Darcula's diff colours: added lines on green, removed on grey, changed on blue.
pub(super) const ADDED_STYLE: Style = Style::new().bg(Color::Rgb(0x29, 0x44, 0x36));
pub(super) const REMOVED_STYLE: Style = Style::new().bg(Color::Rgb(0x48, 0x4a, 0x4a));
pub(super) const MODIFIED_STYLE: Style = Style::new().bg(Color::Rgb(0x2c, 0x3d, 0x52));
/// Where one side has no line opposite the other's.
pub(super) const GAP_STYLE: Style = Style::new().bg(Color::Rgb(0x32, 0x33, 0x35));
pub(super) const LINE_NUMBER_STYLE: Style = Style::new().fg(Color::Rgb(0x60, 0x63, 0x66));
const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const ARROW_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
/// The changed chars inside a changed row, brighter than the row.
const CHANGED_CHARS_STYLE: Style = Style::new().bg(Color::Rgb(0x3d, 0x5a, 0x80));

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
            *style = CHANGED_CHARS_STYLE;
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
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(format!(" Diff: {} ", view.title), TITLE_STYLE))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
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

    let changes = view.change_count();
    let noun = if changes == 1 { "change" } else { "changes" };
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
                    Right::Commit => format!("   {changes} {noun}   ]c [c jump   q close"),
                    Right::Editor | Right::WorkingTree => {
                        format!("   {changes} {noun}   ]c [c jump   >> roll back   q close")
                    }
                },
                HINT_STYLE,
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
            RowKind::Added => (GAP_STYLE, ADDED_STYLE),
            RowKind::Removed => (REMOVED_STYLE, GAP_STYLE),
            RowKind::Modified => (MODIFIED_STYLE, MODIFIED_STYLE),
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
            Line::styled("»", ARROW_STYLE)
        } else {
            Line::styled("│", BORDER_STYLE)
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
        return Line::styled(" ".repeat(width), GAP_STYLE);
    };
    let number = format!(" {:>digits$} ", side.number);
    let mut line = code_line(
        side.text,
        side.highlights,
        background,
        side.changed,
        width.saturating_sub(number.chars().count()),
    );
    line.spans
        .insert(0, Span::styled(number, LINE_NUMBER_STYLE.patch(background)));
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
        let row = |y: u16| -> String { (0..60).map(|x| screen[(x, y)].symbol()).collect() };
        assert!(row(0).contains("Diff: src/x.rs"), "{}", row(0));
        assert!(row(1).contains("HEAD (last commit)") && row(1).contains("Working tree"));
        assert!(row(2).contains(" 1 fn a() {}") && row(2).contains(" 1 fn b() {}"));
        assert!(row(3).contains(" 2 keep") && row(3).matches("keep").count() == 2);
        // the added line on the right, a gap on the left
        assert!(row(4).contains(" 3 added"), "{}", row(4));
        assert_eq!(screen[(3, 4)].bg, GAP_STYLE.bg.unwrap());
        assert_eq!(screen[(3, 2)].bg, MODIFIED_STYLE.bg.unwrap());
        let added_x = row(4).find("added").unwrap();
        let added_x = row(4)[..added_x].chars().count() as u16;
        assert_eq!(screen[(added_x, 4)].bg, ADDED_STYLE.bg.unwrap());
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
