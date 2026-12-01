//! The Project tool window on the left.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{SELECTION_STYLE, icons, scrolled_to, theme};
use crate::git::Status as GitStatus;
use crate::project::{EntryKind, ProjectTree};

/// Columns the tool window takes, separator included.
const HEADER_STYLE: Style = Style::new()
    .bg(Color::Rgb(0x3c, 0x3f, 0x41))
    .add_modifier(Modifier::BOLD);
/// The selection while the editor has focus: still visible, but quieter.
pub(super) const UNFOCUSED_SELECTION_STYLE: Style = Style::new().bg(Color::Rgb(0x3c, 0x3f, 0x41));
pub(super) const SEPARATOR_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
/// The tree's own keys, at its foot while it has focus (cut short when it is narrow).
const HINTS: &str = " a new  r rename  d delete  u refresh";

/// The tool window as drawn: its tree, and whether it has focus.
#[derive(Clone, Copy)]
pub struct ProjectPanel<'a> {
    pub tree: &'a ProjectTree,
    pub has_focus: bool,
}

/// Draws the tool window; returns the area of its rows and the first row shown, for clicks.
pub fn render(
    frame: &mut Frame,
    panel: ProjectPanel,
    git: Option<&GitStatus>,
    area: Rect,
) -> (Rect, usize) {
    let [tree_area, separator_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let hint_height = u16::from(panel.has_focus);
    let [header_area, rows_area, hint_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(hint_height),
    ])
    .areas(tree_area);
    frame.render_widget(Paragraph::new(Span::styled(HINTS, HINT_STYLE)), hint_area);
    let tree = panel.tree;
    let title = format!(" Project: {}", tree.title());
    frame.render_widget(Paragraph::new(title).style(HEADER_STYLE), header_area);

    let height = rows_area.height.into();
    let top = scrolled_to(tree.scroll.get(), tree.selected(), height);
    tree.scroll.set(top);
    let selection_style = if panel.has_focus {
        SELECTION_STYLE
    } else {
        UNFOCUSED_SELECTION_STYLE
    };
    let width: usize = rows_area.width.into();
    let lines: Vec<Line> = tree
        .entries()
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(row, entry)| {
            let (arrow, icon) = match entry.kind {
                EntryKind::Folder { is_expanded } => (
                    if is_expanded { "▾ " } else { "▸ " },
                    icons::for_folder(is_expanded),
                ),
                EntryKind::File => ("  ", icons::for_file(&entry.name)),
            };
            let indent = format!(" {}{arrow}", "  ".repeat(entry.depth));
            let name = format!(" {}", entry.name);
            // pad so a selected row is highlighted across the whole tool window
            let used = indent.chars().count() + 1 + name.chars().count();
            let padding = " ".repeat(width.saturating_sub(used));
            let name_style = git
                .and_then(|status| status.of(&entry.path))
                .map_or_else(Style::new, |status| {
                    Style::new().fg(theme::git_color(status))
                });
            let line = Line::from(vec![
                Span::raw(indent),
                Span::styled(icon.0, Style::new().fg(icon.1)),
                Span::styled(name, name_style),
                Span::raw(padding),
            ]);
            if row == tree.selected() {
                line.patch_style(selection_style)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows_area);

    let separator: Vec<Line> = (0..area.height).map(|_| Line::raw("│")).collect();
    frame.render_widget(
        Paragraph::new(separator).style(SEPARATOR_STYLE),
        separator_area,
    );
    (rows_area, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_just_enough_to_show_the_selection() {
        assert_eq!(scrolled_to(0, 3, 10), 0);
        assert_eq!(scrolled_to(0, 12, 10), 3);
        assert_eq!(scrolled_to(5, 2, 10), 2);
    }
}
