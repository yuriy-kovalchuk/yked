//! The Project tool window's file dialogs: a name typed for a new file or a rename, or a
//! question before deleting; a small popup near the top.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::branches::{danger_style, render_text};
use super::conflicts::Drawn;
use super::help::{fitted, wrapped};
use super::icons;
use super::search::{render_clickable_keys, render_field, render_rule, tab_style};
use super::theme::dim_hint_style;
use crate::file_dialog::{FileDialog, MOST_COUNTED, Request};
use crate::input::Key;
use crate::popup::QueryInput;
use crate::text::counted;

const WIDTH: u16 = 64;

/// Draws the dialog over `screen`; returns its area (a click outside closes it) and its keys.
pub fn render(frame: &mut Frame, dialog: &FileDialog, screen: Rect) -> Drawn {
    let name = |path: &std::path::Path| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let (title, about, yes, no) = match dialog {
        FileDialog::New { shown, .. } => {
            let folder = format!("in {shown}/");
            ("New file or folder", folder, "create", "cancel")
        }
        FileDialog::Rename { path, .. } => ("Rename", name(path), "rename", "cancel"),
        FileDialog::Paste { path, .. } => {
            let about = format!("{} under a new name", name(path));
            ("Paste", about, "paste", "cancel")
        }
        FileDialog::Delete { .. } => ("Delete", String::new(), "delete", "keep it"),
        FileDialog::RollBack { .. } => ("Roll back", String::new(), "roll back", "keep it"),
        FileDialog::Outside { request, .. } => {
            let (_, yes) = outside_words(request);
            ("Outside the project", String::new(), yes, "cancel")
        }
    };
    let question = question(dialog);
    let (text, style) = match (&question, dialog.problem()) {
        (Some(question), _) => (question.clone(), danger_style()),
        (None, Some(problem)) => (problem, danger_style()),
        (None, None) if matches!(dialog, FileDialog::New { .. }) => {
            ("End with / for a folder".to_string(), dim_hint_style())
        }
        (None, None) => (String::new(), dim_hint_style()),
    };
    // as `render_text` wraps it, inside the frame
    let text_rows = wrapped(&text, usize::from(WIDTH) - 6).len().max(1) as u16;
    // the name typed and the rule under it
    let input_rows = if question.is_some() { 0 } else { 2 };
    // the frame, the title and the keys; an empty row under the title and over the keys
    let needed = 4 + input_rows + text_rows;
    let gap = u16::from(screen.height >= needed + 2);
    let area = super::popup_frame::popup_area(screen, WIDTH, needed + 2 * gap, |free| {
        (screen.height / 8).min(free)
    });
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let [header, _, input, rule, body, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(input_rows / 2),
        Constraint::Length(input_rows / 2),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    let tab = Span::styled(format!(" {title} "), tab_style());
    let room = usize::from(header.width).saturating_sub(tab.width() + 4);
    let about = Span::styled(format!("  {}", fitted(&about, room)), dim_hint_style());
    let line = Line::from(vec![Span::raw(" "), tab, about]);
    frame.render_widget(Paragraph::new(line), header);
    if question.is_none() {
        let typed = dialog.typed();
        let icon = if typed.ends_with('/') {
            icons::for_folder(false)
        } else {
            icons::for_file(typed)
        };
        let hint = "Type a name";
        render_field(frame, icon.0, dialog, hint, Span::raw(""), input);
        render_rule(frame, rule);
    }
    render_text(frame, &text, style, body);
    let hints = [
        ("Enter", yes, Key::plain(KeyCode::Enter)),
        ("Esc", no, Key::plain(KeyCode::Esc)),
    ];
    let keys = render_clickable_keys(frame, &hints, keys);
    ((area, 0), keys)
}

/// What a dialog without a name asks.
fn question(dialog: &FileDialog) -> Option<String> {
    match dialog {
        FileDialog::Delete { shown, files, .. } => {
            let what = match files {
                None => shown.clone(),
                Some(0) => format!("{shown}, an empty folder"),
                Some(count) if *count > MOST_COUNTED => {
                    format!("{shown} and the more than {MOST_COUNTED} files in it")
                }
                Some(count) => format!("{shown} and the {} in it", counted(*count, "file")),
            };
            Some(format!("Delete {what}? It can't be undone."))
        }
        FileDialog::RollBack { shown, .. } => Some(format!(
            "Roll {shown} back to the last commit? Its changes are lost."
        )),
        FileDialog::Outside { request, real } => {
            let (what, _) = outside_words(request);
            let real = real.display();
            Some(format!(
                "{what} {real}? A linked folder leads there, outside the project."
            ))
        }
        _ => None,
    }
}

/// How the question about a request that lands outside the project starts, and its yes.
fn outside_words(request: &Request) -> (&'static str, &'static str) {
    match request {
        Request::Rename { .. } => ("Move it to", "move"),
        Request::Copy { .. } => ("Copy it to", "copy"),
        _ => ("Create", "create"),
    }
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
        assert!(
            rows[2].contains(" New file or folder   in src/"),
            "{rows:#?}"
        );
        assert!(rows[4].contains(" a.rs"), "{rows:#?}");
        assert!(rows[6].contains("End with / for a folder"), "{rows:#?}");
        assert!(rows[8].contains("Enter create  Esc cancel"), "{rows:#?}");

        let rows = drawn(&FileDialog::rename(&root.join("b.txt")));
        assert!(rows[2].contains(" Rename   b.txt"), "{rows:#?}");
        assert!(rows[4].contains(" b.txt"), "{rows:#?}");

        let rows = drawn(&FileDialog::paste(&root.join("notes.txt"), false, root));
        assert!(rows[2].contains(" Paste   notes.txt"), "{rows:#?}");
        assert!(rows[4].contains(" notes-new.txt"), "{rows:#?}");
        assert!(rows[8].contains("Enter paste"), "{rows:#?}");

        let rows = drawn(&FileDialog::delete(&root.join("docs"), root));
        assert!(
            rows[4].contains("Delete docs? It can't be undone."),
            "{rows:#?}"
        );
        assert!(rows[6].contains("Enter delete  Esc keep it"), "{rows:#?}");
    }

    #[test]
    fn a_taken_name_and_a_folders_files_are_told_before_enter() {
        let root = crate::testing::TempDir::new("ui-file-dialog");
        std::fs::create_dir_all(root.join("docs/deep")).unwrap();
        for name in ["docs/a.md", "docs/deep/b.md", "c.md"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let has = |dialog: &FileDialog, text: &str| {
            let rows = drawn(dialog);
            assert!(rows.iter().any(|row| row.contains(text)), "{rows:#?}");
        };
        let mut dialog = FileDialog::new_file(&root, &root);
        "c.md".chars().for_each(|c| dialog.type_char(c));
        has(&dialog, "'c.md' already exists");
        dialog.type_char('x');
        assert_eq!(dialog.problem(), None);
        // its own name is not taken
        assert_eq!(FileDialog::rename(&root.join("c.md")).problem(), None);

        let delete = |name: &str| FileDialog::delete(&root.join(name), &root);
        has(&delete("docs"), "Delete docs and the 2 files in it?");
        has(&delete("c.md"), "Delete c.md? It can't be undone.");
        for (width, height) in [(30, 6), (8, 3), (1, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, &delete("docs"), frame.area());
                    render(frame, &dialog, frame.area());
                })
                .unwrap();
        }
    }

    #[test]
    fn the_question_about_a_linked_folder_names_the_real_place() {
        let request = Request::Create {
            path: Path::new("/p/shared/new.txt").to_path_buf(),
            is_folder: false,
        };
        let real = Path::new("/mnt/elsewhere/new.txt").to_path_buf();
        let rows = drawn(&FileDialog::Outside { request, real }).join("\n");
        assert!(rows.contains("Create /mnt/elsewhere/new.txt?"), "{rows}");
        assert!(rows.contains("outside the project"), "{rows}");
        assert!(rows.contains("Enter create"), "{rows}");
    }

    #[test]
    fn a_long_folder_path_keeps_the_typed_name_in_sight() {
        let root = Path::new("/p");
        let deep = root
            .join("some")
            .join("very")
            .join("deeply")
            .join("nested")
            .join("folder")
            .join("with")
            .join("a")
            .join("rather")
            .join("long")
            .join("name");
        let mut dialog = FileDialog::new_file(&deep, root);
        "long-name.rs".chars().for_each(|c| dialog.type_char(c));
        let rows = drawn(&dialog);
        // the path is longer than the box: the window scrolls, the name stays visible
        assert!(rows[4].contains("long-name.rs"), "{rows:#?}");
    }

    #[test]
    fn the_cursor_moves_through_a_typed_name() {
        let root = Path::new("/p");
        let mut dialog = FileDialog::rename(&root.join("notes.txt"));
        assert_eq!(dialog.cursor(), 9, "the cursor starts behind the name");
        dialog.move_cursor(-4);
        dialog.type_char('X');
        assert_eq!(dialog.typed(), "notesX.txt", "typed where the cursor is");
        dialog.backspace();
        assert_eq!(
            dialog.typed(),
            "notes.txt",
            "Backspace goes before the cursor"
        );
        dialog.move_cursor(isize::MIN);
        dialog.type_char('M');
        assert_eq!(dialog.typed(), "Mnotes.txt");
        dialog.move_cursor(isize::MAX);
        dialog.type_char('!');
        assert_eq!(dialog.typed(), "Mnotes.txt!");

        // Ctrl+W takes the part of the name before the / before the cursor
        let mut dialog = FileDialog::new_file(root, root);
        "docs/notes.txt".chars().for_each(|c| dialog.type_char(c));
        dialog.delete_word();
        assert_eq!(dialog.typed(), "docs/");
    }
}
