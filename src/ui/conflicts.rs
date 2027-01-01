//! The Conflicts dialog: what is being put together, the files with conflicts and what to do
//! with them; resolved ones are ticked.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::help::fitted;
use super::search::{
    ClickableKey, ROOMY_HEIGHT, SELECTED_BAR, accent_style, render_clickable_keys, render_question,
    tab_style,
};
use super::text_line::{scrolled_to, selection_style};
use super::theme::dim_hint_style;
use super::{icons, theme};
use crate::conflicts::{ConflictFile, Conflicts};
use crate::git::FileStatus;
use crate::git::merge::Operation;
use crate::input::Key;

const WIDTH: u16 = 84;

/// Where a popup drew its rows (and the first one shown) and its keys.
pub type Drawn = ((Rect, usize), Vec<(Rect, Key)>);

/// Draws the dialog over `screen`.
pub fn render(frame: &mut Frame, conflicts: &Conflicts, screen: Rect) -> Drawn {
    let height = (screen.height / 2).clamp(10, 24);
    let area = super::popup_frame::popup_area(screen, WIDTH, height, |free| free / 3);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, rows, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    let width = usize::from(title.width);
    let mut line = Line::from(vec![
        Span::raw(" "),
        Span::styled(" Conflicts ", tab_style()),
    ]);
    let left = conflicts.files().len();
    let left = if left == 0 {
        Span::styled("  all resolved", done_style())
    } else {
        Span::raw(format!("  {left} left"))
    };
    line.push_span(left);
    let what = fitted(
        &conflicts.sides.what,
        width.saturating_sub(line.width() + 3),
    );
    let what = Span::styled(what, dim_hint_style());
    line.push_span(" ".repeat(width.saturating_sub(line.width() + what.width() + 1)));
    line.push_span(what);
    frame.render_widget(Paragraph::new(line), title);

    let height = usize::from(rows.height);
    let top = scrolled_to(0, conflicts.selected(), height);
    let names = conflicts.rows().iter();
    let name_width = names
        .map(|row| Span::raw(conflicts.name(&row.path)).width())
        .max()
        .unwrap_or(0);
    let lines: Vec<Line> = conflicts
        .rows()
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, file)| {
            let is_selected = index == conflicts.selected();
            let name = conflicts.name(&file.path);
            file_line(file, &name, name_width, is_selected, rows.width.into())
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    let keys = if conflicts.is_aborting {
        let answers = [
            ("a", "abort", Key::char('a')),
            ("Esc", "go on", Key::plain(KeyCode::Esc)),
        ];
        render_question(frame, "Abort? What you resolved is lost.", &answers, keys)
    } else {
        render_clickable_keys(frame, &hints(conflicts), keys)
    };
    ((rows, top), keys)
}

fn done_style() -> Style {
    Style::new().fg(theme::git_color(FileStatus::Added))
}

/// `! icon name  folder   2 conflicts`, or `✓ ... resolved, yours`.
fn file_line(
    file: &ConflictFile,
    path: &str,
    name_width: usize,
    is_selected: bool,
    width: usize,
) -> Line<'static> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let icon = icons::for_file(name);
    let (mark, style, detail) = match file.resolved {
        Some(how) => ("✓", done_style(), format!("resolved, {how}")),
        None => {
            let style = Style::new().fg(theme::git_color(FileStatus::Conflict));
            ("!", style, file.detail.clone())
        }
    };
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut line = Line::from(vec![
        Span::styled(bar, accent_style()),
        Span::styled(format!(" {mark}  "), style),
        Span::styled(icon.0, Style::new().fg(icon.1)),
        Span::styled(format!(" {name}"), style),
        Span::styled(format!("  {folder}"), dim_hint_style()),
    ]);
    // the details line up after the longest name, as far as there is room
    let column = (name_width + 12).min(width.saturating_sub(detail.len() + 1));
    line.push_span(" ".repeat(column.saturating_sub(line.width()).max(2)));
    line.push_span(Span::styled(detail, dim_hint_style()));
    line.push_span(" ".repeat(width.saturating_sub(line.width())));
    if is_selected {
        line.patch_style(selection_style())
    } else {
        line
    }
}

fn hints(conflicts: &Conflicts) -> Vec<ClickableKey> {
    let mut keys: Vec<ClickableKey> = Vec::new();
    if conflicts.selected_file().is_some() {
        keys.extend([
            ("Enter", "merge", Key::plain(KeyCode::Enter)),
            ("y", "take yours", Key::char('y')),
            ("t", "take theirs", Key::char('t')),
        ]);
    }
    if conflicts.files().is_empty() && conflicts.operation == Operation::Rebase {
        keys.push(("c", "continue the rebase", Key::char('c')));
    }
    if conflicts.operation != Operation::Other {
        keys.push(("a", "abort", Key::char('a')));
    }
    keys.push(("Esc", "close", Key::plain(KeyCode::Esc)));
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::Path;

    #[test]
    fn resolved_files_stay_ticked_and_the_keys_follow_the_selection() {
        let root = Path::new("/repo");
        let paths = ["src/a.rs", "notes.md"].map(|name| root.join(name));
        let mut conflicts = Conflicts::new(root, paths.to_vec(), Operation::Rebase);
        conflicts.sides.what = "rebasing topic onto main".into();
        let drawn = |conflicts: &Conflicts, width: u16, height: u16| -> String {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, conflicts, frame.area());
                })
                .unwrap();
            crate::testing::screen_rows(terminal.backend().buffer()).join("\n")
        };
        let screen = drawn(&conflicts, 100, 30);
        assert!(screen.contains(" Conflicts   2 left"), "{screen}");
        assert!(screen.contains("rebasing topic onto main"), "{screen}");
        assert!(screen.contains("a.rs  src"), "{screen}");
        assert!(screen.contains("Enter merge  y take yours"), "{screen}");

        conflicts.refresh(vec![paths[1].clone()], Operation::Rebase, "yours");
        let screen = drawn(&conflicts, 100, 30);
        assert!(screen.contains("✓") && screen.contains("resolved, yours"));
        assert!(!screen.contains("continue"), "{screen}");
        conflicts.refresh(Vec::new(), Operation::Rebase, "merged");
        let screen = drawn(&conflicts, 100, 30);
        assert!(screen.contains("all resolved"), "{screen}");
        assert!(
            screen.contains("c continue the rebase  a abort"),
            "{screen}"
        );
        assert!(!screen.contains("take yours"), "{screen}");
        conflicts.is_aborting = true;
        let screen = drawn(&conflicts, 100, 30);
        assert!(screen.contains("is lost.   a abort  Esc go on"), "{screen}");
        for (width, height) in [(40, 8), (10, 4), (1, 1)] {
            drawn(&conflicts, width, height);
        }
    }
}
