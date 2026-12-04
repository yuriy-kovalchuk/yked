//! The Project tool window on the left.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme::HINT_STYLE;
use super::{SELECTION_STYLE, icons, scrolled_to, theme};
use crate::git::{FileStatus, Status as GitStatus};
use crate::project::{Entry, EntryKind, ProjectTree};

/// Columns the tool window takes, separator included.
const HEADER_STYLE: Style = Style::new()
    .bg(Color::Rgb(0x3c, 0x3f, 0x41))
    .add_modifier(Modifier::BOLD);
/// The selection while the editor has focus: still visible, but quieter.
pub(super) const UNFOCUSED_SELECTION_STYLE: Style = Style::new().bg(Color::Rgb(0x3c, 0x3f, 0x41));
pub(super) const SEPARATOR_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
/// What `y` copied or `x` cut, until pasted: copied in gold, cut in orange.
const YANKED_STYLE: Style = Style::new().fg(Color::Rgb(0xda, 0xbf, 0x5f));
const CUT_STYLE: Style = Style::new().fg(Color::Rgb(0xcc, 0x78, 0x32));
/// Hidden and git-ignored names, only there because `H` / `I` turned them on: a quiet grey,
/// and the olive git itself gives ignored files.
const HIDDEN_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const IGNORED_STYLE: Style = Style::new().fg(Color::Rgb(0x84, 0x85, 0x04));

/// A row's name colour: what `y` copied or `x` cut first, then the file's git status, then
/// hidden or git-ignored.
fn name_style(
    entry: &Entry,
    clipboard: Option<(&Path, bool)>,
    status: Option<FileStatus>,
) -> Style {
    if let Some((_, is_cut)) = clipboard.filter(|(path, _)| *path == entry.path) {
        return if is_cut { CUT_STYLE } else { YANKED_STYLE };
    }
    if let Some(status) = status {
        return Style::new().fg(theme::git_color(status));
    }
    if entry.is_hidden {
        HIDDEN_STYLE
    } else if entry.is_ignored {
        IGNORED_STYLE
    } else {
        Style::new()
    }
}

/// The tree's own keys, at its foot while it has focus, packed into rows that fit the
/// panel's width.
const HINT_ITEMS: [&str; 4] = ["a new", "r rename", "d delete", "u refresh"];

/// The hint items packed into rows of at most `width` columns, each row starting with a
/// space; a lone item longer than `width` stands on its own row (and is cut short).
fn hint_lines(width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for item in HINT_ITEMS {
        let candidate = if line.is_empty() {
            format!(" {item}")
        } else {
            format!("{line}  {item}")
        };
        if candidate.chars().count() <= width || line.is_empty() {
            line = candidate;
        } else {
            lines.push(std::mem::take(&mut line));
            line = format!(" {item}");
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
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
    let hints = if panel.has_focus {
        hint_lines(tree_area.width as usize)
    } else {
        Vec::new()
    };
    let hint_height = hints.len() as u16;
    let [header_area, rows_area, hint_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(hint_height),
    ])
    .areas(tree_area);
    let hint_rows: Vec<Line> = hints.into_iter().map(Line::raw).collect();
    frame.render_widget(Paragraph::new(hint_rows).style(HINT_STYLE), hint_area);
    let tree = panel.tree;
    let title = format!(" Project: {}", tree.title());
    frame.render_widget(Paragraph::new(title).style(HEADER_STYLE), header_area);

    let height = rows_area.height.into();
    let clipboard = tree.clipboard();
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
            let name_style = name_style(
                entry,
                clipboard,
                git.and_then(|status| status.of(&entry.path)),
            );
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
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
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
        assert_eq!(name_style(&entry(true, false), None, None), HIDDEN_STYLE);
        assert_eq!(name_style(&entry(false, true), None, None), IGNORED_STYLE);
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
            YANKED_STYLE
        );
        assert_eq!(
            name_style(&entry(true, true), Some((a_txt, true)), None),
            CUT_STYLE
        );
        // another entry is untouched
        assert_eq!(
            name_style(&plain, Some((Path::new("/p/other.txt"), false)), None),
            Style::new()
        );
    }

    #[test]
    fn scrolls_just_enough_to_show_the_selection() {
        assert_eq!(scrolled_to(0, 3, 10), 0);
        assert_eq!(scrolled_to(0, 12, 10), 3);
        assert_eq!(scrolled_to(5, 2, 10), 2);
    }

    #[test]
    fn the_hints_pack_into_rows_that_fit_the_panel() {
        // wide enough for all four on one row
        assert_eq!(hint_lines(40), [" a new  r rename  d delete  u refresh"]);
        // the default width of 32: two rows
        assert_eq!(hint_lines(32), [" a new  r rename  d delete", " u refresh"]);
        // the least width of 16: as few rows as it takes
        assert_eq!(
            hint_lines(16),
            [" a new  r rename", " d delete", " u refresh"]
        );
    }

    #[test]
    fn every_hint_is_shown_at_the_default_width() {
        let dir = crate::testing::TempDir::new("project-hints");
        let tree = ProjectTree::open(dir.path()).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    ProjectPanel {
                        tree: &tree,
                        has_focus: true,
                    },
                    None,
                    Rect::new(0, 0, 32, 10),
                );
            })
            .unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        assert!(rows.iter().any(|row| row.contains("a new")), "{rows:#?}");
        assert!(
            rows.iter().any(|row| row.contains("u refresh")),
            "{rows:#?}"
        );
    }
}
