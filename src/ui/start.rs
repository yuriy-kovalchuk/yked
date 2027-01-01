//! What an empty window shows: two columns of tips, the Project tool window's own keys and
//! the keys that work everywhere.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;

fn label_style() -> Style {
    Style::new().fg(theme::active().muted)
}
fn key_style() -> Style {
    Style::new().fg(theme::active().link)
}
/// A column's title, bold over its hints.
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
/// Columns for a hint's name, before its keys.
const LABEL_WIDTH: usize = 22;
/// Blank columns between two tip columns.
const GAP: u16 = 6;

/// One column of tips: its title, and the tips under it, each a name and its keys as
/// `:help` writes them.
pub struct Column {
    pub title: &'static str,
    pub hints: &'static [(&'static str, &'static [&'static str])],
}

/// The empty window's tips: what the Project tool window is for, and what works anywhere.
pub const COLUMNS: [Column; 2] = [
    Column {
        title: "Project",
        hints: &[
            ("show the tree", &["<Space>e"]),
            ("new file or folder", &["a"]),
            ("rename", &["r"]),
            ("delete", &["d"]),
            ("copy", &["y"]),
            ("cut", &["x"]),
            ("paste", &["p"]),
            ("refresh", &["u"]),
            ("show hidden files", &["H"]),
            ("show ignored files", &["I"]),
        ],
    },
    Column {
        title: "Global",
        hints: &[
            ("Search Everywhere", &["<Space><Space>"]),
            ("Find in Files", &["<Space>/"]),
            ("Command palette", &["Ctrl+P"]),
            ("Git", &["<Space>gg"]),
            ("Commit", &["<Space>gc"]),
            ("All keys (help)", &["<F1>"]),
            ("Quit", &[":qa"]),
        ],
    },
];

/// The tips in the middle of `area`: the columns side by side when they fit, their
/// titles level; stacked with a blank row between when the window is too narrow for that.
pub fn render(frame: &mut Frame, area: Rect) {
    let columns: Vec<Vec<Line>> = COLUMNS
        .iter()
        .map(|column| {
            let mut lines = vec![Line::styled(column.title, TITLE_STYLE)];
            for (label, keys) in column.hints {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {label:<LABEL_WIDTH$}"), label_style()),
                    Span::styled(keys.join("  "), key_style()),
                ]));
            }
            lines
        })
        .collect();
    let width = |lines: &[Line]| lines.iter().map(Line::width).max().unwrap_or(0) as u16;
    let gaps = GAP * (columns.len().saturating_sub(1)) as u16;
    let side_by_side: u16 = columns.iter().map(|lines| width(lines)).sum::<u16>() + gaps;
    if side_by_side <= area.width {
        let height = columns.iter().map(Vec::len).max().unwrap_or(0) as u16;
        let [row] = Layout::horizontal([Constraint::Length(side_by_side)])
            .flex(Flex::Center)
            .areas(area);
        let [middle] = Layout::vertical([Constraint::Length(height)])
            .flex(Flex::Center)
            .areas(row);
        let mut x = middle.x;
        for lines in &columns {
            let width = width(lines);
            frame.render_widget(
                Paragraph::new(lines.clone()),
                Rect::new(x, middle.y, width, height),
            );
            x += width + GAP;
        }
    } else {
        let height: u16 = columns.iter().map(|lines| lines.len() as u16).sum::<u16>()
            + (columns.len().saturating_sub(1)) as u16;
        let widest = columns.iter().map(|lines| width(lines)).max().unwrap_or(0);
        let [column] = Layout::horizontal([Constraint::Length(widest)])
            .flex(Flex::Center)
            .areas(area);
        let [middle] = Layout::vertical([Constraint::Length(height)])
            .flex(Flex::Center)
            .areas(column);
        let mut y = middle.y;
        for (index, lines) in columns.iter().enumerate() {
            if index > 0 {
                // the blank row between two stacked columns
                y += 1;
            }
            frame.render_widget(
                Paragraph::new(lines.clone()),
                Rect::new(middle.x, y, widest, lines.len() as u16),
            );
            y += lines.len() as u16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, ProjectAction};
    use crate::input::{Binding, Lookup};
    use crate::testing::keys;
    use crate::vim::{Mode, default_keymap};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn the_columns_stand_side_by_side_when_they_fit() {
        let mut terminal = Terminal::new(TestBackend::new(100, 14)).unwrap();
        terminal.draw(|frame| render(frame, frame.area())).unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        assert!(
            rows.iter()
                .any(|row| row.contains("Project") && row.contains("Global")),
            "both titles on one row: {rows:#?}"
        );
        assert!(
            rows.iter().any(|row| row.contains("<Space>gg")),
            "the keys are on screen: {rows:#?}"
        );
        assert!(
            rows.iter()
                .any(|row| row.contains("Command palette") && row.contains("Ctrl+P")),
            "{rows:#?}"
        );
    }

    #[test]
    fn the_columns_stack_when_the_window_is_too_narrow() {
        let mut terminal = Terminal::new(TestBackend::new(40, 30)).unwrap();
        terminal.draw(|frame| render(frame, frame.area())).unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        let project = rows.iter().position(|row| row.contains("Project")).unwrap();
        let global = rows.iter().position(|row| row.contains("Global")).unwrap();
        assert!(global > project, "{rows:#?}");
        assert!(
            rows.iter().any(|row| row.contains("show the tree")),
            "{rows:#?}"
        );
        assert!(
            rows.iter().any(|row| row.contains("Search Everywhere")),
            "{rows:#?}"
        );
    }

    #[test]
    fn every_hint_names_the_keys_bound_to_it() {
        let opens = |label: &str| -> (Mode, Action) {
            let tree = |action: ProjectAction| (Mode::ProjectTree, Action::Project(action));
            match label {
                "show the tree" => (Mode::Normal, Action::ToggleProject),
                "new file or folder" => tree(ProjectAction::Add),
                "rename" => tree(ProjectAction::Rename),
                "delete" => tree(ProjectAction::Delete),
                "copy" => tree(ProjectAction::Copy),
                "cut" => tree(ProjectAction::Cut),
                "paste" => tree(ProjectAction::Paste),
                "refresh" => tree(ProjectAction::Refresh),
                "show hidden files" => tree(ProjectAction::ToggleHidden),
                "show ignored files" => tree(ProjectAction::ToggleIgnored),
                "Search Everywhere" => (Mode::Normal, Action::OpenSearch),
                "Command palette" => (Mode::Normal, Action::OpenPalette),
                "Find in Files" => (Mode::Normal, Action::OpenFindInFiles),
                "Git" => (
                    Mode::Normal,
                    Action::OpenGit {
                        is_file_history: false,
                    },
                ),
                "Commit" => (Mode::Normal, Action::ToggleCommit),
                "All keys (help)" => (Mode::Normal, Action::OpenHelp),
                other => panic!("no binding to check for {other}"),
            }
        };
        let keymap = default_keymap();
        for column in COLUMNS {
            for (label, written) in column.hints {
                if *label == "Quit" {
                    // a command, not a key
                    assert_eq!(*written, &[":qa"][..]);
                    continue;
                }
                let (mode, action) = opens(label);
                let expected = Binding::Actions(vec![action]);
                for written in *written {
                    let typed = keys(&written.replace("<Space>", " ").replace("Ctrl+P", "<C-p>"));
                    assert_eq!(
                        keymap.lookup(mode, &typed),
                        Lookup::Matched(&expected),
                        "{label}: {written}"
                    );
                }
            }
        }
    }
}
