//! The Conflicts dialog: the files with conflicts and what to do with them.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme::{TITLE_STYLE, border_style, hint_style};
use super::{icons, selection_style, theme};
use crate::conflicts::Conflicts;
use crate::git::FileStatus;
use crate::git::merge::Operation;
use crate::text::counted;

const WIDTH: u16 = 72;

/// Draws the dialog over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, conflicts: &Conflicts, screen: Rect) -> (Rect, usize) {
    let width = WIDTH.min(screen.width);
    let height = (screen.height / 2).clamp(10, 24).min(screen.height);
    let area = Rect::new(
        screen.x + (screen.width - width) / 2,
        screen.y + (screen.height - height) / 3,
        width,
        height,
    );
    let inner = super::popup_frame(frame, area, " Conflicts ");
    let [header, rows, rule, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(border_style()),
        rule,
    );
    let files = conflicts.files();
    let (title, hint) = if files.is_empty() {
        match conflicts.operation {
            Operation::Rebase => (
                " All conflicts are resolved".to_string(),
                " c Continue Rebase   a Abort Rebase   Esc close",
            ),
            _ => (" All conflicts are resolved".to_string(), " Esc close"),
        }
    } else {
        (
            format!(" {} with conflicts", counted(files.len(), "file")),
            " y Accept Yours   t Accept Theirs   Enter Merge…   a Abort   Esc close",
        )
    };
    frame.render_widget(Paragraph::new(Span::styled(title, TITLE_STYLE)), header);
    frame.render_widget(Paragraph::new(Span::styled(hint, hint_style())), keys);

    let height = usize::from(rows.height);
    let top = conflicts
        .selected()
        .saturating_sub(height.saturating_sub(1));
    let colour = Style::new().fg(theme::git_color(FileStatus::Conflict));
    let lines: Vec<Line> = files
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, file)| {
            let name = conflicts.name(file);
            let icon = icons::for_file(&name);
            let mut line = Line::from(vec![
                Span::raw("   "),
                Span::styled(icon.0, Style::new().fg(icon.1)),
                Span::styled(format!(" {name}"), colour),
            ]);
            let padding = usize::from(rows.width).saturating_sub(line.width());
            line.spans.push(Span::raw(" ".repeat(padding)));
            if index == conflicts.selected() {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}
