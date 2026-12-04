//! The Project tool window's file dialogs: a name typed for a new file or a rename, or a
//! question before deleting; a small popup near the top.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Span;
use ratatui::widgets::Paragraph;

use super::theme::{HINT_STYLE, TITLE_STYLE};
use crate::file_dialog::FileDialog;

const WIDTH: u16 = 64;

/// Draws the dialog over `screen`; returns its area (a click outside closes it) and 0.
pub fn render(frame: &mut Frame, dialog: &FileDialog, screen: Rect) -> (Rect, usize) {
    let width = WIDTH.min(screen.width);
    let height = 4.min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height / 8).min(screen.height - height);
    let area = Rect::new(x, y, width, height);
    let title = match dialog {
        FileDialog::New { .. } => " New File or Folder ",
        FileDialog::Rename { .. } => " Rename ",
        FileDialog::Paste { .. } => " New name ",
        FileDialog::Delete { .. } => " Delete ",
        FileDialog::RollBack { .. } => " Roll Back ",
    };
    let inner = super::popup_frame(frame, area, title);
    let [header, hint] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);
    let hint_text = match dialog {
        FileDialog::New { shown, text, .. } => {
            super::input(frame, header, &format!(" {shown}/"), text);
            " Enter: create (end with / for a folder)   Esc: cancel"
        }
        FileDialog::Rename { text, .. } => {
            super::input(frame, header, " New name: ", text);
            " Enter: rename   Esc: cancel"
        }
        FileDialog::Paste { text, .. } => {
            super::input(frame, header, " New name: ", text);
            " Enter: paste   Esc: cancel"
        }
        FileDialog::Delete { shown, .. } => {
            let question = format!(" Delete {shown}? It can't be undone.");
            frame.render_widget(Paragraph::new(Span::styled(question, TITLE_STYLE)), header);
            " Enter: delete   Esc: keep it"
        }
        FileDialog::RollBack { shown, .. } => {
            let question = format!(" Roll {shown} back to the last commit? Its changes go.");
            frame.render_widget(Paragraph::new(Span::styled(question, TITLE_STYLE)), header);
            " Enter: roll back   Esc: keep the changes"
        }
    };
    frame.render_widget(Paragraph::new(Span::styled(hint_text, HINT_STYLE)), hint);
    (area, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::QueryInput;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::Path;

    fn drawn(dialog: &FileDialog) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(70, 12)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, dialog, frame.area());
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        crate::testing::screen_rows(buffer)
    }

    #[test]
    fn the_dialogs_show_where_the_file_goes_and_what_goes() {
        let root = Path::new("/p");
        let mut dialog = FileDialog::new_file(&root.join("src"), root);
        "a.rs".chars().for_each(|c| dialog.type_char(c));
        let rows = drawn(&dialog);
        assert!(rows[1].contains("╭ New File or Folder "), "{rows:#?}");
        assert!(rows[2].contains("│ src/a.rs"), "{rows:#?}");
        assert!(rows[3].contains("end with / for a folder"), "{rows:#?}");

        let rows = drawn(&FileDialog::rename(&root.join("b.txt")));
        assert!(rows[2].contains("New name: b.txt"), "{rows:#?}");

        let rows = drawn(&FileDialog::paste(&root.join("notes.txt"), false, root));
        assert!(rows[2].contains("New name: notes-new.txt"), "{rows:#?}");
        assert!(rows[3].contains("Enter: paste"), "{rows:#?}");

        let rows = drawn(&FileDialog::delete(&root.join("docs"), root));
        assert!(
            rows[2].contains("Delete docs? It can't be undone."),
            "{rows:#?}"
        );
        assert!(
            rows[3].contains("Enter: delete   Esc: keep it"),
            "{rows:#?}"
        );
    }
}
