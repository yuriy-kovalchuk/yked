//! The editor tabs along the top: one per open file.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{icons, theme};
use crate::editor::{Document, WindowContent};
use crate::git::Status as GitStatus;

fn bar_style() -> Style {
    Style::new().bg(theme::active().panel_background)
}
fn tab_style() -> Style {
    Style::new().fg(theme::active().tab_inactive)
}
/// The active tab: open to the text below it, over an accent line.
fn active_tab_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.text_bright)
        .bg(p.editor_background)
        .underline_color(p.link)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}
/// The shown tab of a window without the focus.
fn shown_tab_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.foreground)
        .bg(p.editor_background)
        .underline_color(p.muted)
        .add_modifier(Modifier::UNDERLINED)
}
const MODIFIED_MARK: &str = " ●";

/// Draws a window's tabs; returns which columns each shown tab took, for clicks.
pub fn render(
    frame: &mut Frame,
    window: &WindowContent,
    has_focus: bool,
    git: Option<&GitStatus>,
    area: Rect,
) -> Vec<(Range<u16>, usize)> {
    let (documents, active) = (&window.tabs, window.active_tab);
    let labels = labels(documents);
    // each tab is " ", its icon, then its label
    let widths: Vec<usize> = labels
        .iter()
        .map(|label| label.chars().count() + 2)
        .collect();
    let first = first_shown(&widths, active, area.width.into());
    let mut columns = Vec::new();
    let mut x = area.x;
    let mut spans = Vec::new();
    for (index, label) in labels.into_iter().enumerate().skip(first) {
        let width = widths[index] as u16;
        columns.push((x..x.saturating_add(width), index));
        x = x.saturating_add(width);
        let style = if index == active && has_focus {
            active_tab_style()
        } else if index == active {
            shown_tab_style()
        } else {
            tab_style()
        };
        let icon = icons::for_file(&documents[index].name());
        spans.push(Span::styled(" ", style));
        spans.push(Span::styled(icon.0, style.fg(icon.1)));
        // the name in its git colour
        let status = documents[index]
            .buffer()
            .path()
            .and_then(|path| path.canonicalize().ok())
            .and_then(|path| git?.of(&path));
        let label_style = status.map_or(style, |status| style.fg(theme::git_color(status)));
        spans.push(Span::styled(label, label_style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(bar_style()), area);
    columns
}

/// Draws the bar alone, for a window with nothing open.
pub fn render_empty(frame: &mut Frame, area: Rect) {
    frame.render_widget(Paragraph::default().style(bar_style()), area);
}

/// Each tab's text: its file name (with its folder when two tabs share a name) and a mark
/// when it has unsaved changes.
fn labels(documents: &[&Document]) -> Vec<String> {
    let names: Vec<String> = documents.iter().map(|doc| doc.name()).collect();
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for name in &names {
        *uses.entry(name).or_default() += 1;
    }
    documents
        .iter()
        .zip(&names)
        .map(|(doc, name)| {
            let folder = doc
                .buffer()
                .path()
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .filter(|_| uses[name.as_str()] > 1)
                .map(|folder| format!(" ({})", folder.to_string_lossy()))
                .unwrap_or_default();
            let mark = if doc.buffer().is_dirty() {
                MODIFIED_MARK
            } else {
                ""
            };
            format!(" {name}{folder}{mark} ")
        })
        .collect()
}

/// The first tab to draw so that the active one fits in `width`, given each tab's width.
fn first_shown(widths: &[usize], active: usize, width: usize) -> usize {
    let mut first = 0;
    while first < active && widths[first..=active].iter().sum::<usize>() > width {
        first += 1;
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_tab_stays_in_view() {
        let widths = [4, 4, 4, 4];
        assert_eq!(first_shown(&widths, 0, 8), 0);
        assert_eq!(first_shown(&widths, 3, 8), 2);
        assert_eq!(first_shown(&widths, 3, 100), 0);
    }
}
