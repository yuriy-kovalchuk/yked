//! The Project tool window's file dialogs: a name typed for a new file or a rename, or a
//! question before deleting; a small popup near the top.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::file_dialog::FileDialog;

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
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
        FileDialog::Delete { .. } => " Delete ",
        FileDialog::RollBack { .. } => " Roll Back ",
    };
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(title, TITLE_STYLE))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [header, hint] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);
    let hint_text = match dialog {
        FileDialog::New { shown, text, .. } => {
            input(frame, header, &format!(" {shown}/"), text);
            " Enter: create (end with / for a folder)   Esc: cancel"
        }
        FileDialog::Rename { text, .. } => {
            input(frame, header, " New name: ", text);
            " Enter: rename   Esc: cancel"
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

/// `prompt` in grey, then `text` with the cursor after it.
fn input(frame: &mut Frame, area: Rect, prompt: &str, text: &str) {
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt.to_string(), HINT_STYLE),
            Span::raw(text.to_string()),
        ])),
        area,
    );
    let typed = prompt.chars().count() + text.chars().count();
    let column = typed.min(usize::from(area.width).saturating_sub(1)) as u16;
    frame.set_cursor_position((area.x + column, area.y));
}

#[cfg(test)]
mod tests {
    use super::*;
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
        (0..12)
            .map(|y| (0..70).map(|x| buffer[(x, y)].symbol()).collect())
            .collect()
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
