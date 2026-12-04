//! What an empty window shows: the few keys that lead
//! everywhere else.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

const LABEL_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const KEY_STYLE: Style = Style::new().fg(Color::Rgb(0x58, 0x9d, 0xf6));
/// Columns for a hint's name, before its keys.
const LABEL_WIDTH: usize = 22;

/// Each hint: what it opens, and its keys as `:help` writes them.
pub const HINTS: [(&str, &[&str]); 9] = [
    ("Search Everywhere", &["<Space><Space>"]),
    ("Find in Files", &["<Space>/"]),
    ("Project", &["<Space>e"]),
    // in the Project tool window; searches follow it
    ("  show hidden files", &["H"]),
    ("  show ignored files", &["I"]),
    ("Git", &["<Space>gg"]),
    ("Commit", &["<Space>gc"]),
    ("All keys (help)", &["<F1>"]),
    ("Quit", &[":qa"]),
];

/// The hints in the middle of `area`.
pub fn render(frame: &mut Frame, area: Rect) {
    let lines: Vec<Line> = HINTS
        .iter()
        .map(|(label, keys)| {
            Line::from(vec![
                Span::styled(format!("{label:<LABEL_WIDTH$}"), LABEL_STYLE),
                Span::styled(keys.join("  "), KEY_STYLE),
            ])
        })
        .collect();
    let width = lines.iter().map(Line::width).max().unwrap_or(0) as u16;
    let [column] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(area);
    let [middle] = Layout::vertical([Constraint::Length(lines.len() as u16)])
        .flex(Flex::Center)
        .areas(column);
    frame.render_widget(Paragraph::new(lines), middle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, ProjectAction};
    use crate::input::{Binding, Lookup};
    use crate::testing::keys;
    use crate::vim::{Mode, default_keymap};

    #[test]
    fn every_hint_names_the_keys_bound_to_it() {
        let opens = [
            (Mode::Normal, Action::OpenSearch),
            (Mode::Normal, Action::OpenFindInFiles),
            (Mode::Normal, Action::ToggleProject),
            (
                Mode::ProjectTree,
                Action::Project(ProjectAction::ToggleHidden),
            ),
            (
                Mode::ProjectTree,
                Action::Project(ProjectAction::ToggleIgnored),
            ),
            (
                Mode::Normal,
                Action::OpenGit {
                    is_file_history: false,
                },
            ),
            (Mode::Normal, Action::ToggleCommit),
            (Mode::Normal, Action::OpenHelp),
        ];
        let keymap = default_keymap();
        for ((label, hint_keys), (mode, action)) in HINTS.iter().zip(opens) {
            for written in *hint_keys {
                let typed = keys(&written.replace("<Space>", " "));
                let expected = Binding::Actions(vec![action.clone()]);
                assert_eq!(
                    keymap.lookup(mode, &typed),
                    Lookup::Matched(&expected),
                    "{label}: {written}"
                );
            }
        }
        assert_eq!(HINTS[8], ("Quit", &[":qa"][..]), "a command, not a key");
    }
}
