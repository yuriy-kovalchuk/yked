//! The Project tool window on the left.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::text_line::{scrolled_to, selection_style};
use super::{icons, theme};
use crate::git::{FileStatus, Status as GitStatus};
use crate::project::{Entry, EntryKind, ProjectTree};

/// The project's name over the tree: bright while the tree has focus.
fn header_style(has_focus: bool) -> Style {
    let p = theme::active();
    Style::new()
        .fg(if has_focus { p.link } else { p.text_dim })
        .add_modifier(Modifier::BOLD)
}
fn panel_style() -> Style {
    Style::new().bg(theme::active().panel_background)
}
/// The selection while the editor has focus: still visible, but quieter.
pub(super) fn unfocused_selection_style() -> Style {
    Style::new().bg(theme::active().active_background)
}
pub(super) fn separator_style() -> Style {
    Style::new().fg(theme::active().border)
}
/// What `y` copied or `x` cut, until pasted: copied in gold, cut in orange.
fn yanked_style() -> Style {
    Style::new().fg(theme::active().yanked)
}
fn cut_style() -> Style {
    Style::new().fg(theme::active().keyword)
}
/// Hidden and git-ignored names, only there because `H` / `I` turned them on: a quiet grey,
/// and the olive git itself gives ignored files.
fn hidden_style() -> Style {
    Style::new().fg(theme::active().muted)
}
fn ignored_style() -> Style {
    Style::new().fg(theme::active().git_ignored)
}

/// A row's name colour: what `y` copied or `x` cut first, then the file's git status, then
/// hidden or git-ignored.
fn name_style(
    entry: &Entry,
    clipboard: Option<(&Path, bool)>,
    status: Option<FileStatus>,
) -> Style {
    if let Some((_, is_cut)) = clipboard.filter(|(path, _)| *path == entry.path) {
        return if is_cut { cut_style() } else { yanked_style() };
    }
    if let Some(status) = status {
        return Style::new().fg(theme::git_color(status));
    }
    if entry.is_hidden {
        hidden_style()
    } else if entry.is_ignored {
        ignored_style()
    } else {
        Style::new()
    }
}

/// The letter at the end of a changed file's row.
pub(super) fn status_letter(status: FileStatus) -> Option<char> {
    match status {
        FileStatus::Modified => Some('M'),
        FileStatus::Renamed => Some('R'),
        FileStatus::Added => Some('A'),
        FileStatus::Deleted => Some('D'),
        FileStatus::Untracked => Some('U'),
        FileStatus::Conflict => Some('!'),
        FileStatus::Ignored => None,
    }
}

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
    let [header_area, rows_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(tree_area);
    let tree = panel.tree;
    frame.buffer_mut().set_style(area, panel_style());
    let title = format!(" {}", tree.title());
    let title = Paragraph::new(title).style(header_style(panel.has_focus));
    frame.render_widget(title, header_area);

    let height = rows_area.height.into();
    let clipboard = tree.clipboard();
    let top = scrolled_to(tree.scroll.get(), tree.selected(), height);
    tree.scroll.set(top);
    let selection_style = if panel.has_focus {
        selection_style()
    } else {
        unfocused_selection_style()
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
            let status = git.and_then(|status| status.of(&entry.path));
            let letter = status
                .filter(|_| entry.kind == EntryKind::File)
                .and_then(status_letter);
            let mut name = format!(" {}", entry.name);
            if letter.is_some() {
                // a long name is cut, so the letter keeps its place
                let room = width.saturating_sub(indent.chars().count() + 3);
                name = name.chars().take(room).collect();
            }
            // pad so a selected row is highlighted across the whole tool window
            let used = indent.chars().count() + 1 + name.chars().count();
            let mut end = " ".repeat(width.saturating_sub(used));
            if let Some(letter) = letter {
                end.pop();
                end.push(letter);
            }
            let name_style = name_style(entry, clipboard, status);
            let end_style = status.map_or_else(Style::new, |status| {
                Style::new().fg(theme::git_color(status))
            });
            let line = Line::from(vec![
                Span::raw(indent),
                Span::styled(icon.0, Style::new().fg(icon.1)),
                Span::styled(name, name_style),
                Span::styled(end, end_style),
            ]);
            if row == tree.selected() {
                line.patch_style(selection_style)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows_area);

    // the panel's own shade ends it; a theme with one background for both gets a line
    let p = theme::active();
    if p.panel_background == p.editor_background {
        let separator = vec![Line::raw("│"); area.height.into()];
        let separator = Paragraph::new(separator).style(separator_style());
        frame.render_widget(separator, separator_area);
    }
    (rows_area, top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(is_hidden: bool, is_ignored: bool) -> Entry {
        Entry {
            path: PathBuf::from("/p/a.txt"),
            name: "a.txt".into(),
            depth: 0,
            kind: EntryKind::File,
            is_hidden,
            is_ignored,
        }
    }

    #[test]
    fn yanked_cut_hidden_and_ignored_names_get_their_colour() {
        let plain = entry(false, false);
        assert_eq!(name_style(&plain, None, None), Style::new());
        assert_eq!(name_style(&entry(true, false), None, None), hidden_style());
        assert_eq!(name_style(&entry(false, true), None, None), ignored_style());
        // the git status comes before hidden and ignored
        let modified = Style::new().fg(theme::git_color(FileStatus::Modified));
        assert_eq!(
            name_style(&entry(true, false), None, Some(FileStatus::Modified)),
            modified
        );
        assert_eq!(
            name_style(&plain, None, Some(FileStatus::Untracked)),
            Style::new().fg(theme::git_color(FileStatus::Untracked))
        );
        // what was copied or cut comes before all of it
        let a_txt = Path::new("/p/a.txt");
        assert_eq!(
            name_style(&plain, Some((a_txt, false)), Some(FileStatus::Modified)),
            yanked_style()
        );
        assert_eq!(
            name_style(&entry(true, true), Some((a_txt, true)), None),
            cut_style()
        );
        // another entry is untouched
        assert_eq!(
            name_style(&plain, Some((Path::new("/p/other.txt"), false)), None),
            Style::new()
        );
    }

    #[test]
    fn a_long_changed_name_is_cut_so_its_letter_shows() {
        let dir = crate::testing::TempDir::new("tree-letters");
        let name = "a_very_long_file_name_that_does_not_fit_in_the_tree.txt";
        std::fs::write(dir.join(name), "").unwrap();
        let tree = ProjectTree::open(dir.path()).unwrap();
        let status = GitStatus::parse(dir.path(), format!("? {name}\0").as_bytes());
        let backend = ratatui::backend::TestBackend::new(24, 3);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let panel = ProjectPanel {
            tree: &tree,
            has_focus: true,
        };
        terminal
            .draw(|frame| {
                render(frame, panel, Some(&status), frame.area());
            })
            .unwrap();
        let row = crate::testing::screen_row(terminal.backend().buffer(), 1);
        assert!(row.contains("a_very_long"), "{row}");
        assert_eq!(row.trim_end().chars().count(), 23, "{row}");
        assert!(row.trim_end().ends_with(" U"), "{row}");
    }

    #[test]
    fn scrolls_just_enough_to_show_the_selection() {
        assert_eq!(scrolled_to(0, 3, 10), 0);
        assert_eq!(scrolled_to(0, 12, 10), 3);
        assert_eq!(scrolled_to(5, 2, 10), 2);
    }
}
