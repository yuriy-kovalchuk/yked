//! The side-by-side diff viewer: the last commit on the left, the current
//! text on the right, changed rows on their colours, long unchanged stretches folded; plus the
//! code drawing it shares with the Commit dialog's diff and the merge window.

use std::ops::Range;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ropey::Rope;

use super::change_tree::count_spans;
use super::help::fitted;
use super::project::separator_style;
use super::search::{
    ClickableKey, ROOMY_HEIGHT, SELECTED_BAR, accent_style, render_clickable_keys, render_question,
    tab_style, title_style,
};
use super::text_line::visible_line;
use super::theme::{self, dim_hint_style};
use crate::diff_view::{DiffView, Right, Side, ViewLine};
use crate::git::RowKind;
use crate::input::Key;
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
/// The changed chars inside a changed row, brighter than the row.
fn changed_chars_style() -> Style {
    Style::new().bg(theme::active().changed_chars_background)
}

/// `text` from column `left` on, in its syntax colours over `background` (brighter on the
/// `changed` chars), fitted to `width` columns and padded so the background fills them; later highlights go on top.
pub(super) fn code_line(
    text: &str,
    highlights: &[(Range<usize>, String)],
    background: Style,
    changed: &[Range<usize>],
    left: usize,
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
    let mut line = visible_line(text.slice(..), left, width, &styles);
    let padding = width.saturating_sub(line.width());
    line.spans
        .push(Span::styled(" ".repeat(padding), background));
    line
}

/// The columns `text` takes.
pub(super) fn text_width(text: &str) -> usize {
    text.chars().fold(0, |column, c| {
        column + super::text_line::char_width(c, column)
    })
}

/// The window's title: the file's name, its folder dimmed after it, and `right` at the end.
pub(super) fn file_title(path: &str, right: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let right_width: usize = right.iter().map(Span::width).sum();
    let room = width.saturating_sub(right_width + 5);
    let mut line = Line::from(vec![
        Span::raw(" "),
        Span::styled(format!(" {} ", fitted(name, room)), tab_style()),
    ]);
    let room = width.saturating_sub(line.width() + right_width + 4);
    if !folder.is_empty() && room > 0 {
        let folder = format!("  {}", fitted(folder, room));
        line.push_span(Span::styled(folder, dim_hint_style()));
    }
    line.push_span(" ".repeat(width.saturating_sub(line.width() + right_width + 1)));
    line.spans.extend(right);
    line
}

/// The window's rows: its title, its columns' heads, them, and the keys; empty rows between
/// where there is room.
pub(super) fn window_rows(inner: Rect) -> [Rect; 4] {
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, heads, body, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    [title, heads, body, keys]
}

/// Draws the viewer over `screen` (all of it but the status and message lines); returns its
/// keys.
pub fn render(frame: &mut Frame, view: &DiffView, screen: Rect) -> Vec<(Rect, Key)> {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let [title, heads, body, keys] = window_rows(inner);

    let changes = view.change_count();
    let mut right = match view.current_number() {
        Some(number) => vec![Span::styled(
            format!("change {number} of {changes}"),
            accent_style(),
        )],
        None => vec![Span::raw(counted(changes, "change"))],
    };
    let (added, removed) = view.line_counts();
    right.extend(count_spans(added, removed));
    let line = file_title(&view.title, right, title.width.into());
    frame.render_widget(Paragraph::new(line), title);

    let columns = [
        // the bar along the current change
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ];
    let [_, left_head, _, right_head] = Layout::horizontal(columns).areas(heads);
    for (area, head) in [
        (left_head, &view.left_title),
        (right_head, &view.right_title),
    ] {
        let head = Line::styled(format!(" {head}"), title_style());
        frame.render_widget(Paragraph::new(head), area);
    }
    let [bars, left, divider, right] = Layout::horizontal(columns).areas(body);

    // keep the scroll inside the lines
    let height = usize::from(body.height);
    let lines = view.lines();
    let top = view.top.get().min(lines.len().saturating_sub(height));
    view.top.set(top);
    view.height.set(height);
    let shown = || lines.iter().skip(top).take(height);
    let digits = view.rows().len().max(1).to_string().len();
    let widest = shown()
        .filter_map(|line| match *line {
            ViewLine::Row(row) => Some([view.old_side(row), view.new_side(row)]),
            ViewLine::Fold { .. } => None,
        })
        .flatten()
        .flatten()
        .map(|side| text_width(side.text))
        .max()
        .unwrap_or(0);
    // the number and the spaces around it
    let room = usize::from(left.width.min(right.width)).saturating_sub(digits + 2);
    view.sideways.most.set(widest.saturating_sub(room));
    let at = view.sideways.left.get();

    let (mut old_lines, mut new_lines) = (Vec::new(), Vec::new());
    let current = view.current_block().map(|block| block.rows.clone());
    let mut marks = Vec::new();
    for line in shown() {
        let index = match *line {
            ViewLine::Row(index) => index,
            ViewLine::Fold { count, .. } => {
                let fold = format!(" {:>digits$} {}", "⋯", counted(count, "unchanged line"));
                old_lines.push(Line::styled(fold.clone(), dim_hint_style()));
                new_lines.push(Line::styled(fold, dim_hint_style()));
                marks.push(Line::raw(" "));
                continue;
            }
        };
        let (old_style, new_style) = match view.rows()[index].kind {
            RowKind::Same => (Style::new(), Style::new()),
            RowKind::Added => (gap_style(), added_style()),
            RowKind::Removed => (removed_style(), gap_style()),
            RowKind::Modified => (modified_style(), modified_style()),
        };
        old_lines.push(side_line(
            view.old_side(index),
            old_style,
            digits,
            at,
            left.width,
        ));
        new_lines.push(side_line(
            view.new_side(index),
            new_style,
            digits,
            at,
            right.width,
        ));
        let is_current = current.as_ref().is_some_and(|rows| rows.contains(&index));
        marks.push(if is_current {
            Line::styled(SELECTED_BAR, accent_style())
        } else {
            Line::raw(" ")
        });
    }
    let rule = vec![Line::raw("│"); height];
    frame.render_widget(Paragraph::new(rule).style(separator_style()), divider);
    frame.render_widget(Paragraph::new(marks), bars);
    frame.render_widget(Paragraph::new(old_lines), left);
    frame.render_widget(Paragraph::new(new_lines), right);

    let esc = Key::plain(KeyCode::Esc);
    if view.is_asking {
        let answers = [
            ("x", "roll it back", Key::char('x')),
            ("Esc", "keep it", esc),
        ];
        let question = "Roll this change back in the file? It can't be undone.";
        return render_question(frame, question, &answers, keys);
    }
    let mut hints: Vec<ClickableKey> = vec![
        ("j", "next", Key::char('j')),
        ("k", "previous", Key::char('k')),
    ];
    // a commit is history: nothing to roll back
    if view.right != Right::Commit {
        hints.push(("x", "roll back", Key::char('x')));
    }
    let whole = if view.is_whole() {
        "fold"
    } else {
        "whole file"
    };
    hints.push(("z", whole, Key::char('z')));
    hints.push(("Esc", "close", esc));
    if widest > room || at > 0 {
        hints.push(("h", "left", Key::char('h')));
        hints.push(("l", "right", Key::char('l')));
    }
    render_clickable_keys(frame, &hints, keys)
}

/// ` number code`, the code from column `left` on, or a gap where this side has no line.
fn side_line(
    side: Option<Side>,
    background: Style,
    digits: usize,
    left: usize,
    width: u16,
) -> Line<'static> {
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
        left,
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
        let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &view, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        assert!(row(1).contains(" x.rs   src"), "{}", row(1));
        assert!(row(1).contains("2 changes  +2 -1"), "{}", row(1));
        assert!(row(2).contains("Last commit") && row(2).contains("Working tree"));
        assert!(row(3).contains(" 1 fn a() {}") && row(3).contains(" 1 fn b() {}"));
        assert!(row(4).contains(" 2 keep") && row(4).matches("keep").count() == 2);
        // the added line on the right, a gap on the left
        assert!(row(5).contains(" 3 added"), "{}", row(5));
        assert_eq!(screen[(3, 5)].bg, gap_style().bg.unwrap());
        assert_eq!(screen[(3, 3)].bg, modified_style().bg.unwrap());
        let added_x = row(5).find("added").unwrap();
        let added_x = row(5)[..added_x].chars().count() as u16;
        assert_eq!(screen[(added_x, 5)].bg, added_style().bg.unwrap());
    }

    /// The viewer's rows and keys at `width` by `height`.
    fn drawn(view: &DiffView, width: u16, height: u16) -> (Vec<String>, Vec<(Rect, Key)>) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut keys = Vec::new();
        terminal
            .draw(|frame| keys = render(frame, view, frame.area()))
            .unwrap();
        let screen = terminal.backend().buffer();
        (crate::testing::screen_rows(screen), keys)
    }

    #[test]
    fn a_commits_diff_offers_no_roll_back() {
        let keys = |right| {
            let view = DiffView::new(Path::new("x.rs"), "x.rs".into(), right, "a\n", "b\n");
            let (rows, _) = drawn(&view, 160, 8);
            rows[rows.len() - 4].clone()
        };
        assert!(keys(Right::WorkingTree).contains("x roll back"));
        let commit = keys(Right::Commit);
        assert!(
            commit.contains("j next") && !commit.contains("roll back"),
            "{commit}"
        );
    }

    #[test]
    fn long_lines_move_sideways_and_unchanged_ones_fold() {
        let same: String = (0..20).map(|n| format!("same {n}\n")).collect();
        let long = format!("{}END", "x".repeat(60));
        let (old, new) = (format!("{same}old\n"), format!("{same}{long}\n"));
        let path = Path::new("x.txt");
        let mut view = DiffView::new(path, "x.txt".into(), Right::Editor, &old, &new);
        let has = |view: &DiffView, text: &str| {
            let (rows, _) = drawn(view, 80, 20);
            rows.iter().any(|row| row.contains(text))
        };
        assert!(has(&view, "⋯ 17 unchanged lines"));
        assert!(has(&view, "l right") && !has(&view, "END"));
        for _ in 0..9 {
            drawn(&view, 80, 20);
            view.sideways.scroll(true);
        }
        assert!(has(&view, "END"), "it stops where the longest line ends");
        // the current change has the bar; the question takes the keys' place
        view.next(true);
        assert!(has(&view, "change 1 of 1") && has(&view, SELECTED_BAR));
        view.is_asking = true;
        let (rows, keys) = drawn(&view, 100, 20);
        assert!(rows.iter().any(|row| row.contains("Roll this change back")));
        let keys: Vec<Key> = keys.into_iter().map(|(_, key)| key).collect();
        assert_eq!(keys, [Key::char('x'), Key::plain(KeyCode::Esc)]);
        for (width, height) in [(30, 6), (5, 3), (1, 1)] {
            drawn(&view, width, height);
        }
    }
}
