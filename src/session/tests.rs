use super::diff::replace_lines;
use super::macros::{Change, split_counts};
use super::*;
use crate::branches::Row;
use crate::editor::Layout;
use crate::find_in_files::FindInFiles;
use crate::git_panel::{Divider, Pane};
use crate::help::Help;
use crate::input::Key;
use crate::palette::Palette;
use crate::testing::{assert_normal, keys};
use crate::text::{Buffer, Position};
use crate::{blame_card, git};

/// A session on a folder holding `docs/guide.md` and `notes.txt`, as `yked folder` starts,
/// after typing `notation`.
fn on_folder(name: &str, notation: &str) -> (Session, crate::testing::TempDir) {
    let root = crate::testing::TempDir::new(&format!("session-{name}"));
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/guide.md"), "# Guide\n").unwrap();
    std::fs::write(root.join("notes.txt"), "note\n").unwrap();
    let editor = Editor::for_test(Buffer::default());
    let mut session = Session::new(editor).with_project(ProjectTree::open(&root).unwrap());
    session.press(notation);
    (session, root)
}

/// Types `before` into marked `start`, pastes `text`, then types `after`; returns the
/// marked text and the mode.
fn after_paste(start: &str, before: &str, text: &str, after: &str) -> (String, Mode) {
    let (buffer, pos) = crate::testing::parse_marked(start);
    let mut session = Session::new(Editor::with_cursor(buffer, pos));
    session.press(before);
    session.paste(text);
    session.press(after);
    let editor = session.editor();
    let text = crate::testing::marked(editor.buffer(), editor.cursor().pos);
    (text, editor.mode())
}

#[test]
fn a_paste_in_insert_mode_keeps_its_indent_without_autoindent() {
    assert_eq!(
        after_paste("    |", "a", "fn a() {\n    b();\n}\n", ""),
        ("    fn a() {\n    b();\n}\n|".to_string(), Mode::Insert)
    );
}

#[test]
fn a_paste_takes_the_terminals_carriage_returns_as_new_lines() {
    assert_eq!(
        after_paste("|", "i", "a\r\nb\rc", "<Esc>"),
        ("a\nb\n|c".to_string(), Mode::Normal)
    );
}

#[test]
fn a_paste_in_normal_mode_goes_after_the_cursor_and_undoes_in_one_step() {
    assert_eq!(
        after_paste("|ab", "", "x\ny", ""),
        ("a|x\nyb".to_string(), Mode::Normal)
    );
    assert_eq!(
        after_paste("|ab", "", "x\ny", "u"),
        ("|ab".to_string(), Mode::Normal)
    );
}

#[test]
fn a_paste_in_visual_mode_replaces_the_selection() {
    assert_eq!(
        after_paste("|abc d", "ve", "xy", ""),
        ("x|y d".to_string(), Mode::Normal)
    );
}

#[test]
fn a_paste_on_the_command_line_drops_its_line_breaks() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("a")));
    session.handle_key(Key::char(':'));
    session.paste("e x\n");
    assert_eq!(session.editor().command_line(), "e x");
}

#[test]
fn dot_repeats_a_terminal_paste() {
    // the paste has no keys to record, so `.` replays its text instead
    assert_eq!(
        after_paste("|ab", "", "x", "."),
        ("ax|xb".to_string(), Mode::Normal)
    );
    assert_eq!(
        after_paste("|", "i", "ab", "<Esc>."),
        ("aba|b".to_string(), Mode::Normal)
    );
    // a command line paste changes no buffer, so `.` has nothing to repeat
    assert_eq!(
        after_paste("|a", ":", "e w", "<Esc>."),
        ("|a".to_string(), Mode::Normal)
    );
}

#[test]
fn a_paste_in_insert_mode_undoes_apart_from_the_typing_around_it() {
    let cases = [
        ("<Esc>u", "typed\npaste|d"),
        ("<Esc>uu", "typed\n|"),
        ("<Esc>uuu", "|"),
        ("<Esc>uuu<C-r><C-r>", "typed\n|pasted"),
    ];
    for (after, expected) in cases {
        assert_eq!(
            after_paste("|", "ityped<CR>", "pasted", &format!(" more{after}")),
            (expected.to_string(), Mode::Normal),
            "{after}"
        );
    }
}

#[test]
fn a_paste_goes_into_the_search_prompt_as_one_line() {
    assert_eq!(
        after_paste("|ab\nx b", "/", "b\n", "<CR>"),
        ("a|b\nx b".to_string(), Mode::Normal)
    );
}

#[test]
fn a_paste_types_the_popups_query_and_never_runs_tree_keys() {
    let (mut session, _root) = on_folder("paste", "");
    assert_eq!(session.focus(), Focus::Project);
    session.paste("dd:q\n");
    assert!(session.popup().is_none(), "`d` would ask to delete");
    assert!(!session.editor().should_quit());

    session.press("  ");
    session.paste("notes\n");
    let Some(Popup::Everywhere(everywhere)) = session.popup() else {
        panic!("Search Everywhere is open");
    };
    assert_eq!(everywhere.query(), "notes");
}

#[test]
fn h_and_i_in_the_tree_take_hidden_and_ignored_files_into_the_tree_and_searches() {
    let (mut session, root) = on_folder("filter", "");
    std::fs::write(root.join(".env"), "SECRET=1\n").unwrap();
    std::fs::write(root.join(".gitignore"), "build/\n").unwrap();
    std::fs::create_dir_all(root.join("build")).unwrap();
    std::fs::write(root.join("build/out.txt"), "").unwrap();
    let rows = |session: &Session| -> Vec<String> {
        let tree = session.project().unwrap();
        tree.entries()
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    };
    let files_found = |session: &mut Session| {
        session.press("  ");
        session.wait_for_background();
        let Some(Popup::Everywhere(everywhere)) = session.popup() else {
            panic!("Search Everywhere is open");
        };
        let count = everywhere.files.file_count();
        session.handle_key(Key::plain(KeyCode::Esc));
        count
    };
    session.handle_key(Key::char('u'));
    assert_eq!(rows(&session), ["docs", "notes.txt"], "left out at first");
    assert_eq!(files_found(&mut session), 2);

    session.handle_key(Key::char('H'));
    assert_eq!(
        session.editor().status(),
        Some("Hidden files shown (tree and searches)")
    );
    assert_eq!(rows(&session), ["docs", ".env", ".gitignore", "notes.txt"]);
    // the toggle kept the settings, so `.yked` is in the project now; the tree read it
    // in before the file was written, so it joins at the reading `I` triggers
    assert_eq!(files_found(&mut session), 5);

    session.handle_key(Key::char('I'));
    assert_eq!(rows(&session)[0], ".yked");
    assert_eq!(files_found(&mut session), 6);
    // text is searched in both kinds too: `.env` and the ignored `build/`
    std::fs::write(root.join("build/out.txt"), "SECRET\n").unwrap();
    session.press(" /SECRET");
    let find = session.popup.as_mut().and_then(Popup::text_search_mut);
    let find = find.expect("the Text tab is open");
    find.wait();
    assert_eq!(find.files_with_matches(), 2);
    session.handle_key(Key::plain(KeyCode::Esc));

    session.handle_key(Key::char('H'));
    assert_eq!(
        session.editor().status(),
        Some("Hidden files left out (tree and searches)")
    );
    assert_eq!(files_found(&mut session), 3);
}

#[test]
fn lines_are_numbered_from_the_top_until_a_setting_says_otherwise() {
    assert!(!Editor::for_test(Buffer::default()).relative_numbers());
    let dir = crate::testing::TempDir::new("settings-numbers");
    let open = || {
        Session::new(Editor::for_test(Buffer::default()))
            .with_project(ProjectTree::open(dir.path()).unwrap())
    };
    assert!(!open().editor().relative_numbers());
    open().press("<Esc> uL");
    assert!(open().editor().relative_numbers(), "kept by the project");
}

#[test]
fn a_project_opens_with_the_settings_it_keeps() {
    let dir = crate::testing::TempDir::new("settings-open");
    std::fs::create_dir_all(dir.path().join(".yked")).unwrap();
    std::fs::write(
        dir.path().join(".yked/settings"),
        "whitespace = true\nrelative_numbers = true\n",
    )
    .unwrap();
    let session = Session::new(Editor::for_test(Buffer::from_text("a")))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    assert!(session.editor().shows_whitespace());
    assert!(session.editor().relative_numbers());
}

#[test]
fn the_tree_shows_what_the_project_settings_allow() {
    let dir = crate::testing::TempDir::new("settings-tree");
    std::fs::write(dir.path().join(".secret"), "x\n").unwrap();
    std::fs::create_dir_all(dir.path().join(".yked")).unwrap();
    std::fs::write(dir.path().join(".yked/settings"), "shows_hidden = true\n").unwrap();
    let session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    let shown: Vec<&str> = session
        .project()
        .unwrap()
        .entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert!(shown.contains(&".secret"), "{shown:?}");
}

#[test]
fn a_view_toggle_is_kept_and_comes_back_next_run() {
    let dir = crate::testing::TempDir::new("settings-toggle");
    let mut session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    session.press("<Esc> uW");
    assert!(session.editor().shows_whitespace());
    let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
    assert!(kept.contains("whitespace = true"), "{kept}");
    let again = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    assert!(again.editor().shows_whitespace());
}

#[test]
fn the_tree_filter_toggle_is_kept() {
    let dir = crate::testing::TempDir::new("settings-filter-keep");
    let mut session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    session.press("H");
    let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
    assert!(kept.contains("shows_hidden = true"), "{kept}");
}

#[test]
fn the_settings_panel_toggles_and_keeps() {
    let dir = crate::testing::TempDir::new("settings-panel");
    let mut session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    session.press("<Esc> us");
    assert!(matches!(session.popup(), Some(Popup::Settings(_))));
    // the first row is relative line numbers, off: Enter turns it on and keeps it
    session.press("<CR>");
    assert!(session.editor().relative_numbers());
    let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
    assert!(kept.contains("relative_numbers = true"), "{kept}");
    // down to whitespace, off: Enter turns it on
    session.press("<Down>");
    session.press("<CR>");
    assert!(session.editor().shows_whitespace());
    // and the panel draws the new state
    session.press("<Up>");
    session.press("<CR>");
    assert!(!session.editor().relative_numbers());
    session.press("<Esc>");
    assert!(session.popup().is_none());
}

#[test]
fn j_and_k_move_in_the_settings_panel() {
    let mut session = Session::new(Editor::for_test(Buffer::default()));
    session.press("<Esc> us");
    let selected = |session: &Session| match session.popup() {
        Some(Popup::Settings(panel)) => panel.selected(),
        _ => panic!("the settings panel closed"),
    };
    session.press("jj");
    assert_eq!(selected(&session), Some(Setting::AutoPairs));
    session.press("k");
    assert_eq!(selected(&session), Some(Setting::Whitespace));
    // past the toggles: the theme's row
    session.press("jjjjjj");
    assert_eq!(selected(&session), None);
}

#[test]
fn the_theme_row_opens_a_picker_that_takes_the_theme() {
    // the theme is process-wide: the default goes back even when the test fails
    struct DefaultBack;
    impl Drop for DefaultBack {
        fn drop(&mut self) {
            crate::ui::theme::set(crate::ui::palettes::standard());
        }
    }
    let _back = DefaultBack;
    let dir = crate::testing::TempDir::new("settings-theme-picker");
    let mut session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    session.press("<Esc> us");
    // down past the five toggles to the theme's row; Enter opens the picker
    session.press("<Down><Down><Down><Down><Down><CR>");
    assert!(matches!(session.popup(), Some(Popup::Theme { .. })));
    // the screen has the selected theme's colours until Esc puts the kept one back
    let active = || crate::ui::theme::active().name;
    session.press("<Down>");
    assert_eq!(active(), "catppuccin-latte");
    assert_eq!(session.settings().theme(), "graphite");
    session.press("<Esc>");
    assert_eq!(active(), "graphite");
    session.press("<Down><Down><Down><Down><Down><CR>");
    // typing narrows the list; Enter takes the theme and goes back to the settings
    session.press("nord");
    session.press("<CR>");
    assert_eq!(session.settings().theme(), "nord");
    assert_eq!(crate::ui::theme::active().name, "nord");
    assert!(matches!(session.popup(), Some(Popup::Settings(_))));
    let kept = std::fs::read_to_string(dir.path().join(".yked/settings")).unwrap();
    assert!(kept.contains("theme = nord"), "{kept}");
    // Esc from the picker also goes back to the settings, and from there out
    session.press("<Down><Down><Down><Down><Down><CR>");
    assert!(matches!(session.popup(), Some(Popup::Theme { .. })));
    session.press("<Esc>");
    assert!(matches!(session.popup(), Some(Popup::Settings(_))));
    session.press("<Esc>");
    assert!(session.popup().is_none());
}

#[test]
fn the_global_settings_apply_under_the_project_ones() {
    let dir = crate::testing::TempDir::new("settings-global");
    std::fs::write(dir.path().join("global-settings"), "whitespace = true\n").unwrap();
    let root = dir.path().join("project");
    std::fs::create_dir_all(&root).unwrap();
    let session = Session::new(Editor::for_test(Buffer::default()))
        .with_global_settings(dir.path().join("global-settings"))
        .with_project(ProjectTree::open(&root).unwrap());
    assert!(session.editor().shows_whitespace());
}

#[test]
fn the_settings_command_opens_the_panel() {
    let dir = crate::testing::TempDir::new("settings-cmd");
    let mut session = Session::new(Editor::for_test(Buffer::default()))
        .with_project(ProjectTree::open(dir.path()).unwrap());
    session.press(":settings<CR>");
    assert!(matches!(session.popup(), Some(Popup::Settings(_))));
}

/// A session on the repository `dir` with `buffer` open, once git's first status is in.
fn on_repository(dir: &std::path::Path, buffer: Buffer) -> Session {
    let mut session = Session::new(Editor::for_test(buffer))
        .with_project(ProjectTree::open(dir).unwrap())
        .with_git();
    session.wait_for_background();
    session
}

fn open_file(session: &Session) -> Option<String> {
    let path = session.editor().buffer().path()?;
    Some(path.file_name()?.to_string_lossy().into_owned())
}

#[test]
fn the_tree_starts_on_the_open_file() {
    let (_session, root) = on_folder("tree-start", "");
    let editor = Editor::for_test(Buffer::open(&root.join("docs/guide.md")).unwrap());
    let session = Session::new(editor).with_project(ProjectTree::open(&root).unwrap());
    let tree = session.project().unwrap();
    assert_eq!(
        tree.selected_entry().unwrap().path,
        root.join("docs/guide.md")
    );
}

#[test]
fn files_are_added_renamed_and_deleted_from_the_tree() {
    let (mut session, root) = on_folder("file-ops", "");
    let selected = |session: &Session| {
        let tree = session.project().unwrap();
        tree.selected_entry().unwrap().path.clone()
    };

    // `a` on the docs folder: a file in a new folder there, selected once made
    session.press("a");
    assert!(matches!(session.popup(), Some(Popup::File(_))));
    session.press("src/x.rs<CR>");
    assert!(root.join("docs/src/x.rs").is_file());
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Project);
    assert_eq!(selected(&session), root.join("docs/src/x.rs"));
    assert_eq!(session.editor().status(), Some("Created docs/src/x.rs"));
    // on a file: beside it; a name ending in / is a folder
    session.press("anew/<CR>");
    assert!(root.join("docs/src/new").is_dir());
    // a name taken keeps the dialog open to type another
    session.press("Ganotes.txt<CR>");
    assert!(session.popup().is_some());
    let status = session.editor().status().unwrap_or_default();
    assert!(status.contains("already exists"), "{status}");
    session.press("<Esc>");
    assert_eq!(session.focus(), Focus::Project);

    // an open file with unsaved changes follows its rename
    session.press("lAhi<Esc> er<C-u>renamed.md<CR>");
    let renamed = root.join("renamed.md");
    assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "note\n");
    assert_eq!(session.editor().buffer().path(), Some(renamed.as_path()));
    assert_eq!(session.editor().buffer().line(0).to_string(), "notehi");
    assert_eq!(selected(&session), renamed);

    // deleting asks first; Esc keeps it, Enter deletes it and closes its tab
    session.press("d<Esc>");
    assert!(renamed.exists());
    session.press("d<CR>");
    assert!(!renamed.exists());
    assert_eq!(session.editor().buffer().path(), None, "its tab closed");
    assert_eq!(session.editor().status(), Some("Deleted renamed.md"));
    // a folder goes with what is in it
    session.press("ggd<CR>");
    assert!(!root.join("docs").exists());
}

#[test]
fn a_copied_item_is_pasted_once_then_left_alone() {
    let (mut session, root) = on_folder("copy-paste", "");
    session.press("p");
    assert_eq!(
        session.editor().status(),
        Some("project: nothing copied or cut yet")
    );

    // `y` on notes.txt copies it
    session.press("jy");
    assert_eq!(session.editor().status(), Some("Copied notes.txt"));

    // pasting onto the same folder asks for a name, proposed as notes-new.txt; Esc
    // cancels and nothing is made
    session.press("p");
    let Some(Popup::File(dialog)) = session.popup() else {
        panic!("the new-name dialog is open");
    };
    assert_eq!(dialog.text(), Some("notes-new.txt"));
    session.press("<Esc>");
    assert!(!root.join("notes-new.txt").exists(), "Esc cancels it");

    // cancelling ends the paste too: the item is not waiting anymore
    session.press("p");
    assert_eq!(
        session.editor().status(),
        Some("project: nothing copied or cut yet")
    );

    // copy again and paste into a free spot: once, and selected where it landed
    session.press("y");
    session.press("kp");
    assert!(root.join("docs/notes.txt").is_file());
    assert!(
        root.join("notes.txt").is_file(),
        "a copy keeps the original"
    );
    assert_eq!(
        session.editor().status(),
        Some("Copied notes.txt to docs/notes.txt")
    );
    assert_eq!(
        session.project().unwrap().selected_entry().unwrap().path,
        root.join("docs/notes.txt")
    );

    // pasted once: the item is not waiting anymore
    session.press("p");
    assert_eq!(
        session.editor().status(),
        Some("project: nothing copied or cut yet")
    );
}

#[test]
fn a_cut_pasted_onto_a_taken_name_moves_it_under_the_new_one() {
    let (mut session, root) = on_folder("cut-paste-new", "");
    session.press("jx");
    session.press("p");
    let Some(Popup::File(dialog)) = session.popup() else {
        panic!("the new-name dialog is open");
    };
    assert_eq!(dialog.text(), Some("notes-new.txt"));
    // typing another name is allowed
    session.press("<C-u>kept.txt<CR>");
    assert!(!root.join("notes.txt").exists(), "it moved");
    assert_eq!(
        std::fs::read_to_string(root.join("kept.txt")).unwrap(),
        "note\n"
    );
    assert_eq!(
        session.editor().status(),
        Some("Renamed notes.txt to kept.txt")
    );
    // the cut is gone: pasting again has nothing to paste
    session.press("p");
    assert_eq!(
        session.editor().status(),
        Some("project: nothing copied or cut yet")
    );
}

#[test]
fn a_cut_item_is_moved_and_not_left_behind() {
    let (mut session, root) = on_folder("cut-paste", "");
    session.press("jx");
    assert_eq!(session.editor().status(), Some("Cut notes.txt"));
    session.press("kp");
    assert!(!root.join("notes.txt").exists(), "moved, not copied");
    assert!(root.join("docs/notes.txt").is_file());
    assert_eq!(
        session.editor().status(),
        Some("Renamed notes.txt to docs/notes.txt")
    );
    // the cut is gone: pasting again has nothing to paste
    session.press("p");
    assert_eq!(
        session.editor().status(),
        Some("project: nothing copied or cut yet")
    );
}

/// The question a file dialog asks before it goes through a link out of the project: where
/// the new file or folder would really be.
fn asked_about(session: &Session) -> Option<std::path::PathBuf> {
    match session.popup() {
        Some(Popup::File(crate::file_dialog::FileDialog::Outside { real, .. })) => {
            Some(real.clone())
        }
        _ => None,
    }
}

#[test]
fn a_new_file_through_a_linked_folder_asks_before_it_lands_outside() {
    let (mut session, root) = on_folder("link-escape", "");
    let outside = crate::testing::TempDir::new("session-link-escape-outside");
    std::os::unix::fs::symlink(&*outside, root.join("docs/shared")).unwrap();
    // `a` on docs/: the link there leads out of the project
    session.press("ashared/new.txt<CR>");
    assert!(!outside.join("new.txt").exists(), "made without asking");
    assert_eq!(asked_about(&session), Some(outside.join("new.txt")));
    session.press("<Esc>");
    assert!(session.popup().is_none());
    assert!(!outside.join("new.txt").exists(), "made after a no");

    session.press("ashared/new.txt<CR><CR>");
    assert!(outside.join("new.txt").is_file());
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Project);
    assert_eq!(
        session.editor().status(),
        Some("Created docs/shared/new.txt")
    );
}

#[test]
fn a_rename_and_a_paste_through_a_linked_folder_ask_too() {
    let (mut session, root) = on_folder("link-move", "");
    let outside = crate::testing::TempDir::new("session-link-move-outside");
    std::os::unix::fs::symlink(&*outside, root.join("shared")).unwrap();
    // a link to a folder of the project is no way out
    std::os::unix::fs::symlink(root.join("docs"), root.join("inside")).unwrap();
    session.project_mut().unwrap().reload().unwrap();
    session
        .project_mut()
        .unwrap()
        .reveal(&root.join("notes.txt"));
    session.press("r<C-u>inside/kept.txt<CR>");
    assert!(root.join("docs/kept.txt").is_file(), "asked for nothing");

    // `y` on the guide, `p` on the linked folder
    session
        .project_mut()
        .unwrap()
        .reveal(&root.join("docs/guide.md"));
    session.press("y");
    session.project_mut().unwrap().reveal(&root.join("shared"));
    session.press("p");
    assert!(!outside.join("guide.md").exists(), "copied without asking");
    assert_eq!(asked_about(&session), Some(outside.join("guide.md")));
    session.press("<CR>");
    assert!(outside.join("guide.md").is_file());
    assert!(
        session.project().unwrap().clipboard().is_none(),
        "pasted once"
    );

    session
        .project_mut()
        .unwrap()
        .reveal(&root.join("docs/guide.md"));
    session.press("r<C-u>../shared/moved.md<CR>");
    assert!(root.join("docs/guide.md").exists(), "moved without asking");
    assert_eq!(asked_about(&session), Some(outside.join("moved.md")));
    session.press("<CR>");
    assert!(outside.join("moved.md").is_file());
    assert!(!root.join("docs/guide.md").exists());
}

#[test]
fn new_and_renamed_files_stay_inside_the_project() {
    let (mut session, root) = on_folder("file-escape", "");
    let outside = root.with_extension("escaped");
    let _ = std::fs::remove_file(&outside);
    let name = outside.file_name().unwrap().to_string_lossy().into_owned();
    // `a` on docs/: two folders up is beside the project, an absolute path anywhere
    for typed in [format!("../../{name}"), outside.display().to_string()] {
        session.press(&format!("a{typed}<CR>"));
        assert!(!outside.exists(), "made outside: {typed}");
        let status = session.editor().status().unwrap_or_default();
        assert!(status.contains("outside the project"), "{status}");
        assert!(
            session.popup().is_some(),
            "the dialog stays to type another"
        );
        session.handle_key(Key::plain(KeyCode::Esc));
    }
    // a rename can't move a file out either
    session.press(&format!("Gr<C-u>../{name}<CR>"));
    assert!(!outside.exists() && root.join("notes.txt").exists());
}

#[test]
fn the_tree_follows_the_current_file_and_u_reads_it_again() {
    let (mut session, root) = on_folder("follow", "");
    let selected = |session: &Session| {
        let tree = session.project().unwrap();
        tree.selected_entry().unwrap().path.clone()
    };
    let guide = root.join("docs/guide.md");
    session.press(&format!("<Esc>:e {}<CR>", guide.display()));
    assert_eq!(
        selected(&session),
        guide,
        "its folder opened, the file selected"
    );

    // hidden, it doesn't follow; shown again, it finds the file
    session.press(" e e");
    assert!(session.project().is_none());
    let notes = root.join("notes.txt");
    session.press(&format!(":e {}<CR>", notes.display()));
    session.press(" e");
    assert_eq!(selected(&session), notes);

    // `u`: files made outside show at once
    std::fs::write(root.join("fresh.txt"), "").unwrap();
    session.press("u");
    let tree = session.project().unwrap();
    assert!(tree.entries().iter().any(|entry| entry.name == "fresh.txt"));
}

#[test]
fn ctrl_z_in_the_tree_asks_to_suspend_and_keeps_the_tree_focused() {
    let (mut session, _root) = on_folder("suspend", "<C-z>");
    assert_eq!(session.focus(), Focus::Project);
    assert!(session.editor_mut().take_suspend());
}

#[test]
fn the_leader_shows_its_guide_after_a_pause() {
    let (mut session, _root) = on_folder("which-key", "<Esc> ");
    let later = Instant::now() + which_key::DELAY;
    assert_eq!(session.which_key(Instant::now()), None, "not at once");
    let wait = session.which_key_wait(Instant::now()).unwrap();
    assert!(wait <= which_key::DELAY);
    let guide = session.which_key(later).expect("after the pause");
    assert_eq!(guide.typed, "<Space>");
    assert_eq!(
        session.which_key_wait(later),
        None,
        "nothing left to wait for"
    );

    // a group shows what follows it; <Esc> drops the keys and the guide
    session.handle_key(Key::char('g'));
    assert_eq!(session.which_key(later).unwrap().typed, "<Space>g");
    session.handle_key(Key::plain(KeyCode::Esc));
    assert_eq!(session.which_key(later), None);
    assert_eq!(session.which_key_wait(Instant::now()), None);

    // other keys have no guide
    session.handle_key(Key::char('g'));
    assert_eq!(session.which_key(later), None);
}

#[test]
fn a_click_in_the_leaders_guide_types_its_key() {
    let (mut session, _root) = on_folder("which-key-click", "<Esc> ");
    assert_eq!(session.focus(), Focus::Editor);
    let later = Instant::now() + which_key::DELAY;
    let guide = session.which_key(later).unwrap();
    let project = guide
        .items
        .iter()
        .position(|item| item.label == "Project Tree")
        .unwrap();
    session.handle_mouse(MouseKind::Press, MouseTarget::WhichKey(project), later, 10);
    assert_eq!(session.focus(), Focus::Project, "<Space>e focuses the tree");
    assert!(session.pending().is_empty());

    // a click anywhere else drops the keys
    session.handle_key(Key::char(' '));
    let later = Instant::now() + which_key::DELAY;
    assert!(session.which_key(later).is_some());
    session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, later, 10);
    assert!(session.pending().is_empty());
    assert_eq!(session.which_key(later), None);
}

#[test]
fn files_added_outside_show_up_in_the_tree() {
    let (mut session, root) = on_folder("tree-watch", "");
    assert!(
        session.is_watching(),
        "the event loop wakes up for the tree"
    );
    std::fs::create_dir_all(root.join("docs/guides")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let has_it = |session: &Session| {
        let tree = session.project().unwrap();
        tree.entries().iter().any(|entry| entry.name == "docs")
    };
    while !has_it(&session) && Instant::now() < deadline {
        session.tick();
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(has_it(&session));
}

#[test]
fn a_folder_opens_with_the_tree_focused() {
    let (session, _root) = on_folder("start", "");
    assert_eq!(session.focus(), Focus::Project);
    assert_eq!(session.input_mode(), Mode::ProjectTree);
    assert_eq!(session.project().unwrap().entries().len(), 2);
}

#[test]
fn opening_a_file_from_the_tree_focuses_the_editor() {
    let (session, _root) = on_folder("open", "jl");
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
    assert_eq!(session.focus(), Focus::Editor);
    assert_eq!(session.editor().tabs().0.len(), 1);

    // into a folder and to the file inside it, which opens in a second tab
    let (session, _root) = on_folder("open", "jl<C-h>kll<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    assert_eq!(session.editor().tabs().0.len(), 2);
}

#[test]
fn tree_keys_do_not_reach_the_editor() {
    let (session, _root) = on_folder("keys", "jlx<C-h>dd");
    // `x` deleted in the editor; `dd` in the tree did nothing
    assert_eq!(session.editor().buffer().line(0).to_string(), "ote");
}

#[test]
fn leader_e_and_alt_1_show_hide_and_focus_the_tree() {
    let (session, _root) = on_folder("toggle", " e");
    assert!(session.project().is_none());
    assert_eq!(session.focus(), Focus::Editor);

    let (session, _root) = on_folder("toggle", " e e");
    assert!(session.project().is_some());
    assert_eq!(session.focus(), Focus::Project);

    // shown but unfocused: the toggle focuses it rather than hiding it
    let (session, _root) = on_folder("toggle", "<Esc> e");
    assert!(session.project().is_some());
    assert_eq!(session.focus(), Focus::Project);

    // Alt-1 is not a key for it any more
    let (session, _root) = on_folder("toggle", "<Esc><M-1>");
    assert_eq!(session.focus(), Focus::Editor);

    let (session, _root) = on_folder("toggle", "q");
    assert!(session.project().is_none());
}

#[test]
fn ctrl_h_moves_left_through_windows_then_into_the_tree() {
    let (session, _root) = on_folder("windows", "jl<C-w>v<C-h>");
    assert_eq!(session.focus(), Focus::Editor);
    let left = session.editor().layout().windows()[0];
    assert_eq!(session.editor().active_window(), left);

    let (session, _root) = on_folder("windows", "jl<C-w>v<C-h><C-h>");
    assert_eq!(session.focus(), Focus::Project);
}

#[test]
fn ctrl_v_and_ctrl_s_open_the_tree_file_in_a_split() {
    let (session, _root) = on_folder("split-open", "j<C-v>");
    let editor = session.editor();
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
    assert_eq!(session.focus(), Focus::Editor);
    assert!(matches!(
        editor.layout(),
        Layout::Split { vertical: true, .. }
    ));
    assert_eq!(editor.active_window(), editor.layout().windows()[1]);
    // only the opened file, not the tabs of the window it split from
    assert_eq!(editor.tabs().0.len(), 1);

    let (session, _root) = on_folder("split-open", "j<C-s>");
    let editor = session.editor();
    assert!(matches!(
        editor.layout(),
        Layout::Split {
            vertical: false,
            ..
        }
    ));

    // a folder just expands
    let (session, _root) = on_folder("split-open", "<C-v>");
    assert_eq!(session.editor().layout().windows().len(), 1);
    assert_eq!(session.project().unwrap().entries().len(), 3);
}

#[test]
fn the_gutter_follows_edits_and_bracket_h_jumps_between_changes() {
    let committed = "a\nb\nc\nd\ne\nf\n";
    let dir = crate::testing::git_repository("hunks", &[("f.txt", committed)]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
    // the first line changed, a line added after the fourth, the last one deleted
    session.press("<Esc>ccA<Esc>jjjoNEW<Esc>jjdd");
    session.update_line_changes();
    let path = dir.join("f.txt");
    let kinds: Vec<_> = session
        .line_changes()
        .unwrap()
        .of(&path)
        .iter()
        .map(|hunk| (hunk.lines.clone(), hunk.kind))
        .collect();
    use crate::git::HunkKind::*;
    assert_eq!(kinds, [(0..1, Modified), (4..5, Added), (6..6, Deleted)]);

    let line = |session: &Session| session.editor().cursor().pos.line;
    session.press("gg]h");
    assert_eq!(line(&session), 4);
    session.press("]h");
    assert_eq!(
        line(&session),
        5,
        "a deletion at the end lands on the last line"
    );
    session.press("[h[h");
    assert_eq!(line(&session), 0);
    session.press("[h");
    assert_eq!(line(&session), 5, "wraps around to the last change");
}

#[test]
fn hunk_keys_jump_to_the_ends_select_a_change_and_preview_it() {
    let committed = "a\nb\nc\nd\ne\nf\n";
    let dir = crate::testing::git_repository("hunk-keys", &[("f.txt", committed)]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
    // the second line changed, two lines added after the fourth
    session.press("<Esc>jccB<Esc>jjoX<CR>Y<Esc>");
    let line = |session: &Session| session.editor().cursor().pos.line;
    session.press("gg]H");
    assert_eq!(line(&session), 4, "]H: the last change");
    session.press("[H");
    assert_eq!(line(&session), 1, "[H: the first change");
    // ih: the changed lines, whole
    session.press("5Gdih");
    assert_eq!(session.editor().buffer().text(), "a\nB\nc\nd\ne\nf");
    session.press("u6Gvih");
    assert_eq!(session.editor().mode(), Mode::VisualLine);
    session.press("d");
    assert_eq!(session.editor().buffer().text(), "a\nB\nc\nd\ne\nf");
    session.press("u1Gdih");
    assert_eq!(
        session.editor().buffer().line_count(),
        8,
        "no change on the line"
    );
    // <Space>ghp: the diff, at the change under the cursor
    session.press("5G ghp");
    assert_eq!(session.input_mode(), Mode::DiffView);
    let view = session.diff_view().unwrap();
    assert_eq!(
        view.current_block().map(|block| block.new.clone()),
        Some(4..6)
    );
}

#[test]
fn the_commit_window_commits_ticked_files_with_the_typed_message() {
    let dir = crate::testing::git_repository("commit-window", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    std::fs::write(dir.join("new.txt"), "n\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());

    session.press(" gc");
    assert_eq!(session.input_mode(), Mode::CommitFiles);
    assert!(
        session.project().is_some(),
        "a dialog over the tree, which stays"
    );
    // Esc: the message's Normal mode, then the file list; Esc again closes the dialog,
    // keeping what was typed; focus goes back to the tree
    session.press("iAdd new<Esc><Esc><Esc>");
    assert!(session.commit_panel().is_none());
    assert_eq!(session.focus(), Focus::Project);
    // tick the unversioned file too, finish the message and commit with `c`
    session.press(" gcj i<CR><CR>With a body<C-c>");
    session.wait_for_background();
    assert_eq!(
        session.editor().status(),
        Some("Committed 2 files: Add new")
    );
    assert!(session.commit_panel().is_none(), "committing closes it");
    assert_eq!(git::status(&dir).unwrap().changes(), []);
    assert_eq!(
        git::last_message(&dir).as_deref(),
        Some("Add new\n\nWith a body")
    );

    // a click outside closes it
    session.press(" gc");
    session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, Instant::now(), 10);
    assert!(session.commit_panel().is_none());
}

#[test]
fn an_undone_commit_and_a_deleted_file_leave_the_commit_window() {
    let dir = crate::testing::git_repository("commit-undone-deleted", &[("a.txt", "a\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    let listed = |session: &Session| -> Vec<String> {
        session
            .commit_panel()
            .unwrap()
            .rows()
            .iter()
            .map(|change| {
                change
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    };

    // a new file made in the Project tree, committed, and that commit undone in the Git panel
    session.press("anew.txt<CR>");
    session.press(" gcj ithe bad one<C-c>");
    session.wait_for_background();
    assert_eq!(git::last_message(&dir).as_deref(), Some("the bad one"));
    session.press(" gg <CR><Esc>");
    session.wait_for_background();
    assert_eq!(git::last_message(&dir).as_deref(), Some("start"));

    // undone, its changes come back: the file is offered for a commit
    session.press(" gc");
    assert_eq!(listed(&session), ["new.txt"]);
    // deleted in the Project tree, so nothing of it is left
    session.press("<Esc> ed<CR>");
    assert!(!dir.join("new.txt").exists(), "the tree deleted it");
    session.wait_for_background();

    session.press(" gc");
    assert_eq!(
        listed(&session),
        Vec::<String>::new(),
        "a file that is not there is not offered"
    );
}

#[test]
fn the_diff_viewer_opens_from_the_editor_and_the_commit_dialog() {
    let dir = crate::testing::git_repository("diff-view", &[("a.txt", "one\ntwo\n")]);
    std::fs::write(dir.join("b.txt"), "new\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    let sides = |session: &Session| -> Vec<(Option<String>, Option<String>)> {
        let view = session.diff_view().unwrap();
        (0..view.rows().len())
            .map(|index| {
                let text = |side: Option<crate::diff_view::Side>| side.map(|s| s.text.to_string());
                (text(view.old_side(index)), text(view.new_side(index)))
            })
            .collect()
    };

    // the editor's unsaved text against the last commit
    session.press("<Esc>jccTWO<Esc> gd");
    assert_eq!(session.input_mode(), Mode::DiffView);
    assert_eq!(session.diff_view().unwrap().title, "a.txt");
    assert_eq!(
        sides(&session),
        [
            (Some("one".into()), Some("one".into())),
            (Some("two".into()), Some("TWO".into()))
        ]
    );
    session.press("q");
    assert!(session.diff_view().is_none());
    assert_eq!(session.focus(), Focus::Editor);

    // <CR> on a file in the Commit dialog; q goes back to the dialog
    session.press(" gc<CR>");
    assert_eq!(sides(&session), [(None, Some("new".into()))]);
    session.press("q");
    assert_eq!(session.focus(), Focus::Commit);
    assert!(session.commit_panel().is_some());
}

#[test]
fn the_git_panel_shows_the_log_and_opens_commits_branches_and_the_commit_dialog() {
    let dir = crate::testing::git_repository("git-panel", &[("a.txt", "one\n")]);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    crate::testing::commit_all(&dir, "second");
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    let selected = |session: &Session| {
        let panel = session.git_panel().unwrap();
        panel.selected_commit().unwrap().subject.clone()
    };

    session.press("<Esc> gg");
    assert_eq!(session.input_mode(), Mode::GitPanel);
    assert_eq!(selected(&session), "second");

    // a commit's file, then its diff in that commit; q comes back to the panel
    session.press("<Tab><CR>");
    let view = session.diff_view().unwrap();
    assert_eq!(view.title, "a.txt");
    assert_eq!(view.old_side(0).unwrap().text, "one");
    assert_eq!(view.new_side(0).unwrap().text, "two");
    session.press("q");
    assert_eq!(session.input_mode(), Mode::GitPanel);

    // the filter types; <Esc> clears it
    session.press("/sta");
    assert_eq!(session.input_mode(), Mode::GitFilter);
    assert_eq!(selected(&session), "start");
    session.press("<Esc>");
    assert_eq!(session.git_panel().unwrap().shown().count(), 2);

    // the Commit dialog over the panel, and back
    session.press("c");
    assert_eq!(session.focus(), Focus::Commit);
    session.press("<Esc>");
    assert_eq!(session.focus(), Focus::Git);

    // <Space> on a branch: its actions in the Git Branches popup; checking out a new
    // branch reads the panel again
    session.press("<Tab><Tab><Tab>");
    let branches = &session.git_panel().unwrap().branches;
    let main = branches
        .rows()
        .iter()
        .position(|row| matches!(row, crate::branches::Row::Branch(_)))
        .unwrap();
    let pickable_before = branches
        .rows()
        .iter()
        .take(main)
        .filter(|row| !matches!(row, crate::branches::Row::Title(_)))
        .count();
    session.press(&"j".repeat(pickable_before));
    session.press(" ");
    assert!(matches!(session.popup(), Some(Popup::Branches(_))));
    // the current branch's first action: New Branch from it
    session.press("<CR>topic<CR>");
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Git);
    let panel = session.git_panel().unwrap();
    let (newest, _) = panel.shown().next().unwrap();
    assert_eq!(newest.refs, ["topic", "main"]);

    session.press("q");
    assert!(session.git_panel().is_none());
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn blame_shows_each_lines_commit_and_follows_edits() {
    let dir = crate::testing::git_repository("blame-keys", &[("a.txt", "one\ntwo\n")]);
    std::fs::write(dir.join("a.txt"), "one\nTWO\n").unwrap();
    crate::testing::commit_all(&dir, "change two");
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());

    let card = |session: &Session| -> String {
        let Some(Popup::Blame(card)) = session.popup() else {
            panic!("the card is open: {:?}", session.editor().status());
        };
        match &card.content {
            blame_card::Content::Commit { message, .. } => message.clone(),
            blame_card::Content::Edited(_) => "edited".to_string(),
            blame_card::Content::Loading => "loading".to_string(),
        }
    };
    session.press("<Esc>j ghb");
    assert_eq!(card(&session), "loading");
    session.wait_for_background();
    assert_eq!(card(&session), "change two");
    // y copies the hash, <CR> goes to the commit
    session.press("y");
    let status = session.editor().status().unwrap_or_default();
    assert!(status.starts_with("Copied the hash of "), "{status}");
    session.press("<CR>");
    assert!(session.popup().is_none());
    let panel = session.git_panel().unwrap();
    assert_eq!(panel.selected_commit().unwrap().subject, "change two");
    session.press("q");

    // the column: a label for each run of lines, also those typed since
    session.press(" gaOnew<Esc>");
    session.wait_for_background();
    session.update_line_changes();
    let backend = ratatui::backend::TestBackend::new(100, 6);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let screen = crate::ui::Screen {
                annotations: Some(session.annotations()),
                ..crate::ui::Screen::of(session.editor())
            };
            crate::ui::render(frame, &screen);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let row = |y: u16| crate::testing::screen_row(buffer, y);
    assert!(row(1).starts_with("▎yked  just now"), "{}", row(1));
    assert!(row(2).starts_with("▎not committed "), "{}", row(2));
    assert!(row(3).starts_with("▎t     just now"), "{}", row(3));
    assert!(row(3).contains("TWO"), "{}", row(3));

    // the card now has its blame at hand, also for the line typed
    session.press(" ghb");
    assert_eq!(card(&session), "edited");
    session.press("<CR>");
    assert!(session.diff_view().is_some());
    session.press("q");

    session.press(" ghB");
    assert!(session.annotations().is_empty(), "again: hidden");
    // hidden while git still reads: it doesn't come back
    session.press(" ga ga");
    session.wait_for_background();
    assert!(session.annotations().is_empty());
}

#[test]
fn annotations_are_read_again_after_a_commit() {
    let dir = crate::testing::git_repository("blame-commit", &[("a.txt", "one\n")]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    session.press("<Esc> gaotwo<Esc>:w<CR>");
    session.wait_for_background();
    let summary = |session: &Session| {
        let blame = session.annotations().values().next().unwrap();
        blame.line(1).map(|commit| commit.summary.clone())
    };
    session.update_line_changes();
    assert_eq!(summary(&session), None);
    crate::testing::commit_all(&dir, "add two");
    let deadline = Instant::now() + Duration::from_secs(10);
    while summary(&session).is_none() && Instant::now() < deadline {
        session.tick();
        session.update_line_changes();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(summary(&session).as_deref(), Some("add two"));
}

#[test]
fn blame_says_why_there_is_none() {
    let dir = crate::testing::git_repository("blame-none", &[("a.txt", "one\n")]);
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&dir.join("new.txt")).unwrap());
    for keys in ["<Esc> ghb", " ga"] {
        session.press(keys);
        session.wait_for_background();
        assert!(session.popup().is_none() && session.annotations().is_empty());
        let status = session.editor().status().unwrap_or_default();
        assert!(status.starts_with("Blame: "), "{status}");
    }
}

#[test]
fn changes_roll_back_from_the_editor_and_the_diff_viewer() {
    let committed = "a\nb\nc\nd\ne\n";
    let dir = crate::testing::git_repository("roll-back", &[("f.txt", committed)]);
    let session_on = |keys_typed: &str| {
        let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
        session.press(&format!("<Esc>{keys_typed}"));
        session
    };
    let text = |session: &Session| session.editor().buffer().text();
    // B on line 2, a new line after d, e deleted
    let edits = "jccB<Esc>jjoNEW<Esc>jdd";
    assert_eq!(text(&session_on(edits)), "a\nB\nc\nd\nNEW");

    // the change under the cursor only, as one undo step
    let session = session_on(&format!("{edits}ggj ghr"));
    assert_eq!(text(&session), "a\nb\nc\nd\nNEW");
    let session = session_on(&format!("{edits}ggj ghru"));
    assert_eq!(text(&session), "a\nB\nc\nd\nNEW");
    // every change
    assert_eq!(text(&session_on(&format!("{edits} ghR"))), "a\nb\nc\nd\ne");
    let session = session_on("gg ghr");
    assert_eq!(session.editor().status(), Some("No change at the cursor"));

    // in the viewer: jump to the second change, roll it back, and the view follows
    let mut session = session_on(&format!("{edits} gd]c]c>>"));
    assert_eq!(text(&session), "a\nB\nc\nd\ne");
    assert_eq!(session.diff_view().unwrap().change_count(), 1);
    session.press("q");
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn x_rolls_a_change_back_and_asks_first_on_disk() {
    let dir = crate::testing::git_repository("x-roll-back", &[("f.txt", "1\n2\n")]);
    std::fs::write(dir.join("f.txt"), "ONE\n2\n").unwrap();
    let on_disk = || std::fs::read_to_string(dir.join("f.txt")).unwrap();
    // in the editor it can be undone: at once
    let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
    session.press("<Esc> gdjx");
    assert_eq!(session.editor().buffer().line(0).to_string(), "1");
    session.press("qu");
    // on disk: x asks, any key but x keeps the change
    session.press(" gc<CR>jx");
    assert!(session.diff_view().unwrap().is_asking);
    session.press("<Esc>");
    let view = session
        .diff_view()
        .expect("the question closes, not the diff");
    assert!(!view.is_asking);
    assert_eq!(on_disk(), "ONE\n2\n");
    session.press("xx");
    assert_eq!(on_disk(), "1\n2\n");
    // the keys along the bottom are clickable
    let close = MouseTarget::Key(Key::plain(KeyCode::Esc));
    session.handle_mouse(MouseKind::Press, close, Instant::now(), 10);
    assert!(session.diff_view().is_none());
}

#[test]
fn a_twice_aborts_a_merge() {
    let dir = crate::testing::git_repository("merge-abort", &[("a.txt", "a\n")]);
    git::branch::new_branch(&dir, "other", "main").unwrap();
    std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
    crate::testing::commit_all(&dir, "theirs");
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    std::fs::write(dir.join("a.txt"), "yours\n").unwrap();
    crate::testing::commit_all(&dir, "yours");
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gbother ma");
    let text = || std::fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(text().contains("<<<<<<<"), "not before the second a");
    session.press("a");
    assert!(session.popup().is_none());
    assert_eq!(text(), "yours\n");
}

#[test]
fn leaving_a_merge_with_choices_made_asks_first() {
    let dir =
        crate::testing::git_repository("merge-leave", &[("a.txt", "a\nb\nc\n"), ("b.txt", "b\n")]);
    git::branch::new_branch(&dir, "other", "main").unwrap();
    std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
    std::fs::write(dir.join("b.txt"), "theirs\n").unwrap();
    crate::testing::commit_all(&dir, "theirs");
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
    std::fs::write(dir.join("b.txt"), "yours\n").unwrap();
    crate::testing::commit_all(&dir, "yours");
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gbother m");
    let conflicts = |session: &Session| -> Vec<(String, Option<&'static str>)> {
        let Some(Popup::Conflicts(conflicts)) = session.popup() else {
            panic!("the Conflicts dialog is open");
        };
        assert_eq!(conflicts.sides.what, "merging other into main");
        let rows = conflicts.rows().iter();
        rows.map(|row| (row.detail.clone(), row.resolved)).collect()
    };
    let one = || "1 conflict".to_string();
    assert_eq!(conflicts(&session), [(one(), None), (one(), None)]);

    // nothing chosen yet: q just leaves
    session.press("<CR>q");
    assert!(session.merge_view().is_none());
    session.press("<CR>");
    let sides = &session.merge_view().unwrap().sides;
    assert_eq!(
        (sides.yours.as_str(), sides.theirs.as_str()),
        ("main", "other")
    );
    // the wheel scrolls it, not the list behind it
    session.handle_mouse(
        MouseKind::ScrollDown,
        MouseTarget::PopupRow(0),
        Instant::now(),
        10,
    );
    assert!(session.merge_view().unwrap().top.get() > 0);
    session.press("tq");
    assert!(session.merge_view().unwrap().is_leaving);
    session.press("<Esc>");
    let view = session.merge_view().expect("<Esc> stays");
    assert_eq!((view.is_leaving, view.unresolved_count()), (false, 0));
    session.press("q<CR>");
    assert!(session.merge_view().is_none(), "<CR> leaves");
    let marked = std::fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(marked.contains("<<<<<<<"), "nothing was saved");

    // u takes a choice back; <CR> saves once all are made
    session.press("<CR>yu<CR>");
    assert!(session.merge_view().is_some(), "a conflict is left");
    session.press("b<CR>");
    assert!(session.merge_view().is_none());
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "a\nYOURS\nTHEIRS\nc\n"
    );
    // `a` asks before it aborts; another key takes the question back
    let is_asking = |session: &Session| matches!(session.popup(), Some(Popup::Conflicts(list)) if list.is_aborting);
    session.press("a");
    assert!(is_asking(&session));
    session.press("<Esc>");
    assert!(!is_asking(&session) && session.popup().is_some());
    // the resolved file stays listed; the next one is selected
    assert_eq!(
        conflicts(&session),
        [(one(), Some("merged")), (one(), None)]
    );
    session.press("t");
    assert!(session.commit_panel().is_some(), "on to the commit");
    assert_eq!(
        std::fs::read_to_string(dir.join("b.txt")).unwrap(),
        "theirs\n"
    );
}

#[test]
fn only_the_ticked_changes_of_a_file_are_committed() {
    let committed = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
    let dir = crate::testing::git_repository("partial-commit", &[("f.txt", committed)]);
    let edited = "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n";
    std::fs::write(dir.join("f.txt"), edited).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    // second change out, then commit
    session.press(" gc<Tab>j <Tab>Change one<Esc><Esc>c");
    session.wait_for_background();
    assert_eq!(
        session.editor().status(),
        Some("Committed 1 file: Change one")
    );
    let at_head = git::run(&dir, &["show", "HEAD:f.txt"]).unwrap();
    assert_eq!(
        String::from_utf8(at_head).unwrap(),
        "ONE\n2\n3\n4\n5\n6\n7\n8\n9\n"
    );
    assert_eq!(std::fs::read_to_string(dir.join("f.txt")).unwrap(), edited);
}

#[test]
fn double_greater_in_the_commit_dialogs_diff_rolls_back_on_disk() {
    let committed = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
    let dir = crate::testing::git_repository("disk-roll-back", &[("f.txt", committed)]);
    std::fs::write(dir.join("f.txt"), "ONE\n2\n3\n4\n5\n6\n7\n8\nNINE\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&dir.join("f.txt")).unwrap());
    // the file's diff from the Commit dialog: the file on disk, not the editor's text
    session.press("<Esc> gc<CR>]c>>");
    let on_disk = std::fs::read_to_string(dir.join("f.txt")).unwrap();
    assert_eq!(on_disk, "1\n2\n3\n4\n5\n6\n7\n8\nNINE\n");
    assert_eq!(
        session.editor().buffer().line(0).to_string(),
        "1",
        "the tab reloaded"
    );
    assert!(
        session.diff_view().unwrap().shows(&on_disk),
        "the view follows"
    );
    // back in the dialog, one change is left
    session.handle_key(Key::char('q'));
    assert_eq!(
        session
            .commit_panel()
            .unwrap()
            .preview()
            .unwrap()
            .block_count,
        1
    );
}

#[test]
fn replacing_lines_keeps_the_line_endings() {
    let old = ["a".to_string()];
    assert_eq!(replace_lines("x\r\ny\r\n", 1..2, &old), "x\r\na\r\n");
    assert_eq!(
        replace_lines("x\ny", 1..2, &old),
        "x\na",
        "no final line break"
    );
    assert_eq!(
        replace_lines("x\n", 1..1, &old),
        "x\na\n",
        "a line put back"
    );
    assert_eq!(
        replace_lines("x\r\ny\nz\n", 2..3, &old),
        "x\r\ny\na\n",
        "the other lines keep theirs"
    );
    assert_eq!(replace_lines("x\n", 0..1, &[String::new()]), "\n");
    assert_eq!(replace_lines("x\ny", 2..2, &old), "x\ny\na");
}

#[test]
fn single_lines_of_a_change_are_committed() {
    let dir = crate::testing::git_repository("line-commit", &[("f.txt", "1\n2\n3\n")]);
    let edited = "1\nTWO\nnew\n3\n";
    std::fs::write(dir.join("f.txt"), edited).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    // the change: 2 removed, TWO and new added; line by line from the 2 down to "new"
    session.press(" gc<Tab>vjj ");
    let panel = session.commit_panel().unwrap();
    assert_eq!(
        panel.file_tick(&dir.join("f.txt")),
        crate::commit::Tick::Some
    );
    // a click on a line's tick column ticks it too: "new" in and out again
    let line = panel.diff.current_line().unwrap();
    let click = MouseTarget::CommitDiffLine {
        line,
        on_tick: true,
    };
    for _ in 0..2 {
        session.handle_mouse(MouseKind::Press, click, Instant::now(), 10);
    }
    session.press("iJust TWO<Esc><Esc>c");
    session.wait_for_background();
    let at_head = git::run(&dir, &["show", "HEAD:f.txt"]).unwrap();
    assert_eq!(String::from_utf8(at_head).unwrap(), "1\nTWO\n3\n");
    assert_eq!(std::fs::read_to_string(dir.join("f.txt")).unwrap(), edited);
}

#[test]
fn dragging_a_git_panel_divider_resizes_its_panes() {
    use MouseKind::*;
    let dir = crate::testing::git_repository("panel-drag", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg");
    let body = ratatui::layout::Rect::new(1, 3, 148, 32);
    let sizes = |session: &Session| {
        let areas = session.git_panel().unwrap().areas(body);
        (areas.branches.unwrap().width, areas.log.unwrap().height)
    };
    let mouse = |session: &mut Session, kind, divider, at| {
        let target = MouseTarget::GitEdge { divider, at };
        session.handle_mouse(kind, target, Instant::now(), 10);
    };
    assert_eq!(sizes(&session), (30, 14));
    for (divider, from, to) in [(Divider::Branches, 31, 45), (Divider::Commit, 17, 23)] {
        mouse(&mut session, Press, divider, from);
        assert_eq!(session.resizing_git(), Some(divider));
        mouse(&mut session, Drag, divider, to);
        mouse(&mut session, Release, divider, to);
        assert_eq!(session.resizing_git(), None);
    }
    assert_eq!(sizes(&session), (44, 20), "the panes follow the mouse");
    mouse(&mut session, Drag, Divider::Branches, 5);
    assert_eq!(
        sizes(&session),
        (44, 20),
        "a drag that did not start on a divider moves nothing"
    );
}

#[test]
fn force_push_from_the_panel_asks_first_and_then_sends_the_branch() {
    let (dir, _theirs) = crate::testing::git_repository_with_remote("panel-force-push");
    let bare = dir.with_extension("remote.git");
    std::fs::write(dir.join("a.txt"), "1\n2\n3\nmine\n").unwrap();
    crate::testing::commit_all(&dir, "mine");
    let mut session = on_repository(&dir, Buffer::default());
    let subjects = || {
        let said = crate::git::run(&bare, &["log", "--format=%s"]).unwrap();
        String::from_utf8(said).unwrap()
    };
    // `P` asks first, and <Esc> says no: the remote keeps what it has
    session.press(" ggP<Esc>");
    assert!(session.popup().is_none(), "one <Esc> is back at the panel");
    assert!(!subjects().contains("mine"), "nothing was sent");
    session.press("P<CR>");
    session.wait_for_background();
    assert!(subjects().contains("mine"), "{}", subjects());
}

#[test]
fn clicking_add_remote_in_the_panel_picks_it_and_opens_nothing() {
    use MouseKind::*;
    let dir = crate::testing::git_repository("panel-click-operation", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg<Tab><Tab><Tab>");
    session.handle_mouse(
        Press,
        MouseTarget::GitRow {
            pane: Pane::Branches,
            // after main under its title, and the tags' title and New Tag…
            line: 5,
        },
        Instant::now(),
        10,
    );
    assert!(session.popup().is_none(), "it waits for <Enter>");
    assert_eq!(
        session.git_panel().unwrap().branches.selected_row(),
        Some(Row::AddRemote),
        "the line under the mouse is picked all the same"
    );
}

#[test]
fn undoing_the_last_commit_from_the_log_keeps_its_changes() {
    let dir = crate::testing::git_repository("undo-from-log", &[("a.txt", "1\n")]);
    std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
    crate::testing::commit_all(&dir, "added a line");
    let mut session = on_repository(&dir, Buffer::default());
    // the panel opens on the Log; <Space> asks about the commit under its cursor, Enter
    // takes Undo
    session.press(" gg <CR>");
    let subject = subject_of_head(&dir);
    assert_eq!(subject, "start", "the commit is off the branch");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "1\n2\n",
        "its changes are here again"
    );
    assert!(session.git_panel().is_some(), "the panel stays open");
}

#[test]
fn reverting_a_commit_from_the_log_leaves_it_to_be_committed() {
    let dir = crate::testing::git_repository("revert-from-log", &[("a.txt", "1\n")]);
    std::fs::write(dir.join("a.txt"), "1\n2\n").unwrap();
    crate::testing::commit_all(&dir, "added a line");
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    crate::git::run(&dir, &["add", "b.txt"]).unwrap();
    crate::testing::commit_all(&dir, "and a file");
    let mut session = on_repository(&dir, Buffer::default());
    // one line down: the older commit, which can only be reverted
    session.press(" ggj <CR>");
    assert_eq!(subject_of_head(&dir), "and a file", "nothing was committed");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "1\n");
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b\n");
    // the Commit window is open with the change ticked and git's own message ready
    let panel = session.commit_panel().unwrap();
    assert_eq!(panel.rows().len(), 1, "the reverted file is offered");
    assert!(
        panel
            .message_box()
            .text()
            .starts_with("Revert \"added a line\""),
        "{}",
        panel.message_box().text()
    );
    // and it is the Commit window that makes the commit
    session.press("<C-c>");
    session.wait_for_background();
    assert_eq!(subject_of_head(&dir), "Revert \"added a line\"");
}

/// The last commit's subject, as git has it.
fn subject_of_head(dir: &std::path::Path) -> String {
    let one = crate::git::run(dir, &["log", "-1", "--format=%s"]).unwrap();
    String::from_utf8(one).unwrap().trim().to_string()
}

#[test]
fn one_esc_from_typing_a_new_name_is_back_at_the_panel() {
    let dir = crate::testing::git_repository("panel-new-names", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg<Tab><Tab><Tab>");
    // n on main, on New Tag… and on Add Remote… names one of its kind
    for (down, kind) in [("", "branch"), ("j", "tag"), ("jj", "remote")] {
        session.press(&format!("gg{down}n"));
        let Some(Popup::Branches(popup)) = session.popup() else {
            panic!("{kind}: a name is asked for");
        };
        let crate::branches::Stage::Name { naming, .. } = popup.stage() else {
            panic!("{kind}: a name is asked for");
        };
        let expected = match kind {
            "branch" => matches!(naming, crate::branches::Naming::NewBranch { .. }),
            "tag" => matches!(naming, crate::branches::Naming::NewTag { .. }),
            _ => matches!(naming, crate::branches::Naming::AddRemote),
        };
        assert!(expected, "{kind}: {naming:?}");
        session.press("na<Esc>");
        assert!(session.popup().is_none(), "{down}: one <Esc> is enough");
        assert!(
            session.git_panel().is_some(),
            "{down}: the panel stays open"
        );
        assert_eq!(session.focus(), Focus::Git, "{down}");
    }
    assert_eq!(
        crate::git::branch::branches(&dir).unwrap().len(),
        1,
        "nothing was created"
    );
}

#[test]
fn one_esc_from_a_refs_actions_view_is_back_at_the_panel() {
    let dir = crate::testing::git_repository("panel-one-esc", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    // the Branches pane, narrowed to the branch, then <Space> on it
    session.press(" gg<Tab><Tab><Tab>/main<CR> ");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the branch's actions opened");
    };
    assert!(matches!(
        popup.stage(),
        crate::branches::Stage::Commands { .. }
    ));
    session.press("<Esc>");
    assert!(session.popup().is_none(), "one <Esc> is enough");
    assert!(session.git_panel().is_some(), "the panel stays open");
    assert_eq!(session.focus(), Focus::Git);
}

#[test]
fn clicking_a_panel_commit_selects_it_and_a_double_click_asks_what_to_do_with_it() {
    use MouseKind::*;
    let dir = crate::testing::git_repository("panel-click-log", &[("a.txt", "1\n")]);
    std::fs::write(dir.join("a.txt"), "2\n").unwrap();
    crate::testing::commit_all(&dir, "later");
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg");
    let start = Instant::now();
    let commit = MouseTarget::GitRow {
        pane: Pane::Log,
        line: 1,
    };
    session.handle_mouse(Press, commit, start, 10);
    assert!(session.popup().is_none(), "the commit shows under the log");
    let panel = session.git_panel().unwrap();
    assert_eq!(
        (panel.selected(), panel.pane),
        (1, Pane::Log),
        "under the mouse"
    );
    session.handle_mouse(Press, commit, start + Duration::from_millis(50), 10);
    // the older commit: one line down, which can't be undone
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the double click asked what to do with the commit");
    };
    assert!(matches!(
        popup.stage(),
        crate::branches::Stage::Commands {
            target: crate::branches::Target::Commit,
            ..
        }
    ));
    let labels = popup.command_labels(crate::branches::Target::Commit);
    assert!(labels.iter().all(|label| !label.starts_with("Undo")));
}

#[test]
fn clicking_a_panel_ref_selects_it_and_a_double_click_shows_its_actions() {
    use MouseKind::*;
    let dir = crate::testing::git_repository("panel-click-ref", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg<Tab><Tab><Tab>");
    // the first branch line: after the Local group title
    let branch = MouseTarget::GitRow {
        pane: Pane::Branches,
        line: 1,
    };
    let start = Instant::now();
    session.handle_mouse(Press, branch, start, 10);
    let panel = session.git_panel().unwrap();
    assert_eq!(panel.branches.selected_row(), Some(Row::Branch(0)));
    session.handle_mouse(Press, branch, start + Duration::from_millis(50), 10);
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the double click opened its actions");
    };
    assert!(matches!(
        popup.stage(),
        crate::branches::Stage::Commands { .. }
    ));
}

#[test]
fn space_on_a_filtered_ref_opens_that_ref_and_not_the_line_it_fell_on() {
    let dir = crate::testing::git_repository("refs-filter-enter", &[("a.txt", "1\n")]);
    crate::git::tag::create(&dir, "v1", "HEAD").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    // filter to the tag (its first line, where main was) and open it
    session.press(" gg<Tab><Tab><Tab>/v1<CR> ");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the tag's actions opened");
    };
    let crate::branches::Stage::Commands { target, .. } = popup.stage() else {
        panic!("one <Space> reached the actions");
    };
    assert_eq!(*target, crate::branches::Target::Tag(0));
    assert_eq!(popup.name(*target), "v1");
}

#[test]
fn a_commit_is_picked_branched_from_and_looked_at_from_the_log() {
    let dir = crate::testing::git_repository("log-actions", &[("a.txt", "1\n")]);
    git::branch::new_branch(&dir, "other", "main").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git::run(&dir, &["add", "b.txt"]).unwrap();
    crate::testing::commit_all(&dir, "add b");
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    std::fs::write(dir.join("c.txt"), "c\n").unwrap();
    git::run(&dir, &["add", "c.txt"]).unwrap();
    crate::testing::commit_all(&dir, "add c");
    let mut session = on_repository(&dir, Buffer::default());
    // the filter finds the other branch's commit; <Space> p picks it
    session.press(" gg/add b<CR> p");
    assert!(session.popup().is_none());
    assert_eq!(subject_of_head(&dir), "add b");
    let status = session.editor().status().unwrap_or_default();
    assert!(status.starts_with("Cherry-picked '"), "{status}");
    // n: a branch from the commit under the cursor, checked out
    session.press("/<Esc>/start<CR>nfrom-start<CR>");
    assert_eq!(git::branch::branches(&dir).unwrap()[0].name, "from-start");
    assert_eq!(subject_of_head(&dir), "start");
}

#[test]
fn enter_and_esc_go_into_a_commit_and_back_out() {
    let dir = crate::testing::git_repository("panel-steps", &[("src/a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    let pane = |session: &Session| session.git_panel().unwrap().pane;
    session.press(" gg<CR>");
    assert_eq!(pane(&session), Pane::Files);
    // up on the folder: <CR> closes it; on the line summing up: to the whole message
    session.press("k<CR>");
    assert_eq!(
        session.git_panel().unwrap().details().unwrap().rows.len(),
        1
    );
    session.press("k<CR>");
    assert_eq!(pane(&session), Pane::Diff);
    session.press("<Esc><Esc>");
    assert_eq!(pane(&session), Pane::Log);
    session.press("<Esc>");
    assert!(session.git_panel().is_none());
    // q closes from anywhere
    session.press(" gg<CR>q");
    assert!(session.git_panel().is_none());
}

#[test]
fn typing_in_the_git_panel_filters_the_refs_of_the_branches_pane() {
    let dir = crate::testing::git_repository("refs-filter-keys", &[("a.txt", "1\n")]);
    crate::git::tag::create(&dir, "v1", "HEAD").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gg<Tab><Tab><Tab>/v1");
    assert_eq!(session.input_mode(), Mode::GitFilter, "keys type");
    let panel = session.git_panel().unwrap();
    assert_eq!(panel.filtering(), Some(Pane::Branches));
    assert_eq!(panel.branches.query(), "v1");
    assert_eq!(panel.branches.rows(), [Row::Title("Tags"), Row::Tag(0)]);
    assert_eq!(panel.filter(), "", "the log's filter stays empty");
    // <Esc> clears the filter, <Esc> again closes the panel
    session.press("<Esc><Esc>");
    assert!(session.git_panel().is_none());
}

#[test]
fn a_tag_marks_the_commit_under_the_cursor_of_the_git_log() {
    let dir = crate::testing::git_repository("log-tag", &[("a.txt", "1\n")]);
    std::fs::write(dir.join("a.txt"), "2\n").unwrap();
    crate::testing::commit_all(&dir, "later");
    let mut session = on_repository(&dir, Buffer::default());

    session.press(" ggj");
    let at = session
        .git_panel()
        .unwrap()
        .selected_commit()
        .unwrap()
        .hash
        .clone();
    session.press("tv1.0<CR>");
    assert!(session.popup().is_none(), "the popup closed");
    let expected = format!("Tagged '{}' 'v1.0'", &at[..8]);
    assert_eq!(session.editor().status(), Some(expected.as_str()));
    let tags = git::run(&dir, &["tag", "-l"]).unwrap();
    assert_eq!(String::from_utf8(tags).unwrap().trim(), "v1.0");
    let marked = git::run(&dir, &["rev-parse", "v1.0"]).unwrap();
    assert_eq!(String::from_utf8(marked).unwrap().trim(), at);
    let head = git::run(&dir, &["rev-parse", "HEAD"]).unwrap();
    assert_ne!(
        String::from_utf8(head).unwrap().trim(),
        at,
        "an older commit than the last one was marked"
    );
}

#[test]
fn a_tag_is_deleted_and_a_remote_readdressed_from_the_popup() {
    let dir = crate::testing::git_repository("tag-remote-popup", &[("a.txt", "1\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    let listed = |dir: &std::path::Path, args: &[&str]| {
        let out = git::run(dir, args).unwrap();
        String::from_utf8(out).unwrap().trim().to_string()
    };

    // New Tag, typed in the popup: the last commit gets the mark
    session.press(" gb<Tab>v2.0<CR>");
    assert_eq!(listed(&dir, &["tag", "-l"]), "v2.0");
    assert_eq!(
        session.editor().status(),
        Some("Tagged the last commit 'v2.0'")
    );

    // the tag's actions: Delete, which is asked about first
    session.press(" gb<Tab>v2.0<CR>d");
    assert_eq!(
        listed(&dir, &["tag", "-l"]),
        "v2.0",
        "the question is shown"
    );
    session.press("<CR>");
    assert_eq!(listed(&dir, &["tag", "-l"]), "");
    assert_eq!(session.editor().status(), Some("Deleted the tag 'v2.0'"));

    // Add Remote: its name, then where it is
    session.press(" gb<Tab><Tab>fork<CR>https://example.org/fork<CR>");
    assert_eq!(
        listed(&dir, &["remote"]),
        "fork",
        "{}",
        session.editor().status().unwrap_or_default()
    );
    assert_eq!(
        listed(&dir, &["config", "--get", "remote.fork.url"]),
        "https://example.org/fork"
    );
}

#[test]
fn fetching_one_named_remote_runs_in_the_background() {
    let (mine, theirs) = crate::testing::git_repository_with_remote("named-fetch");
    std::fs::write(theirs.join("a.txt"), "theirs\n").unwrap();
    git::run(
        &theirs,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qam",
            "theirs",
        ],
    )
    .unwrap();
    git::run(&theirs, &["push", "-q"]).unwrap();
    let mut session = on_repository(&mine, Buffer::default());

    // the Remotes tab, filtered to 'origin': its actions, Fetch first
    session.press(" gb<Tab><Tab>origin<CR><CR>");
    assert_eq!(session.progress().map(|(name, _)| name), Some("Fetch"));
    assert!(session.popup().is_none(), "the popup steps aside");
    assert_eq!(session.focus(), Focus::Project, "focus where it was");
    session.wait_for_background();
    assert_eq!(session.editor().status(), Some("Fetched from 'origin'"));
    let subject = git::run(&mine, &["log", "-1", "--format=%s", "origin/main"]).unwrap();
    assert_eq!(String::from_utf8(subject).unwrap().trim(), "theirs");

    // the same from the Git panel's Branches pane: the panel stays open under it
    session.press(" gg<Tab><Tab><Tab>");
    while !matches!(
        session.git_panel().unwrap().branches.selected_row(),
        Some(crate::branches::Row::Remote(_))
    ) {
        session.handle_key(Key::char('j'));
    }
    session.press("<CR><CR>");
    assert_eq!(session.progress().map(|(name, _)| name), Some("Fetch"));
    assert_eq!(session.focus(), Focus::Git, "back in the Git panel");
    session.wait_for_background();
    assert!(session.git_panel().is_some(), "the panel stays");
}

#[test]
fn branches_are_made_and_checked_out_from_the_popup() {
    let dir = crate::testing::git_repository("branch-popup", &[("a.txt", "main\n")]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    let current = |dir: &std::path::Path| {
        let head = git::run(dir, &["branch", "--show-current"]).unwrap();
        String::from_utf8(head).unwrap().trim().to_string()
    };

    // a name no branch has creates one
    session.press("<Esc> gbtopic<CR>");
    assert_eq!(current(&dir), "topic");
    assert_eq!(
        session.editor().status(),
        Some("Created and checked out 'topic'")
    );
    assert!(session.popup().is_none());

    // topic changes a.txt; the open file follows checkouts
    std::fs::write(dir.join("a.txt"), "topic\n").unwrap();
    git::run(
        &dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qam",
            "topic",
        ],
    )
    .unwrap();
    session.editor_mut().reload_changed_files();
    // Enter switches at once
    session.press(" gbmain<CR>");
    assert_eq!(current(&dir), "main");
    assert_eq!(
        session.editor().buffer().text(),
        "main",
        "the open file reloaded"
    );

    // local changes in the way: Smart Checkout is offered and carries them across
    std::fs::write(dir.join("a.txt"), "mine\n").unwrap();
    std::fs::write(dir.join("b.txt"), "new\n").unwrap();
    git::run(&dir, &["add", "b.txt"]).unwrap();
    session.press(" gbtopic<CR>");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the popup asks");
    };
    assert!(matches!(
        popup.stage(),
        crate::branches::Stage::Confirm { .. }
    ));
    session.press("<Esc>");
    assert_eq!(current(&dir), "main", "Esc says no");
}

#[test]
fn the_branches_open_at_once_and_are_compared_in_the_background() {
    let dir = crate::testing::git_repository("branch-behind", &[("a.txt", "a\n")]);
    git::branch::new_branch(&dir, "old", "main").unwrap();
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gb");
    assert!(
        session.is_busy(),
        "the screen is drawn again when it is told"
    );
    session.wait_for_background();
    assert!(!session.is_busy());
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the popup is open");
    };
    assert_eq!(popup.base(), Some("main"));
    assert_eq!(popup.distance(popup.branch(1)), Some((0, 0)));

    // pasted text is a name, whatever it has in it
    session.paste("old d");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the popup is open");
    };
    assert_eq!(popup.query(), "old d");
}

#[test]
fn j_and_k_move_among_a_branchs_actions_but_type_in_the_list() {
    let dir = crate::testing::git_repository("branch-jk", &[("a.txt", "a\n")]);
    git::branch::new_branch(&dir, "jk", "main").unwrap();
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gbjk jjk");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the popup is open");
    };
    let crate::branches::Stage::Commands { selected, .. } = popup.stage() else {
        panic!("jk was typed, and found the branch");
    };
    assert_eq!(*selected, 1);
}

#[test]
fn an_unmerged_branch_is_deleted_only_when_confirmed() {
    let dir = crate::testing::git_repository("branch-delete", &[("a.txt", "a\n")]);
    git::branch::new_branch(&dir, "work", "main").unwrap();
    std::fs::write(dir.join("a.txt"), "work\n").unwrap();
    git::run(
        &dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qam",
            "work",
        ],
    )
    .unwrap();
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    // Space on the work branch: its actions, `d` is Delete
    session.press("<Esc> gbwork d");
    let Some(Popup::Branches(popup)) = session.popup() else {
        panic!("the popup asks");
    };
    assert!(matches!(
        popup.stage(),
        crate::branches::Stage::Confirm { .. }
    ));
    session.press("<CR>");
    assert_eq!(session.editor().status(), Some("Deleted branch 'work'"));
    let left = git::run(&dir, &["branch", "--list", "work"]).unwrap();
    assert!(left.is_empty());
}

#[test]
fn update_project_brings_in_their_commits_and_reloads_the_file() {
    let (mine, theirs) = crate::testing::git_repository_with_remote("session-update");
    std::fs::write(theirs.join("a.txt"), "ONE\n2\n3\n").unwrap();
    let identity = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let mut commit = identity.to_vec();
    commit.extend(["commit", "-qam", "theirs"]);
    git::run(&theirs, &commit).unwrap();
    git::run(&theirs, &["push", "-q"]).unwrap();

    let mut session = on_repository(&mine, Buffer::open(&mine.join("a.txt")).unwrap());
    session.press("<Esc> gu");
    assert_eq!(
        session.progress().map(|(name, _)| name),
        Some("Update Project")
    );
    session.wait_for_background();
    assert_eq!(
        session.editor().status(),
        Some("Updated: 1 commit from origin/main")
    );
    assert_eq!(session.editor().buffer().line(0).to_string(), "ONE");
}

#[test]
fn a_file_outside_git_changed_by_another_program_is_read_again() {
    let dir = crate::testing::TempDir::new("reload-outside-git");
    let path = dir.join("a.txt");
    std::fs::write(&path, "a\n").unwrap();
    let mut session = Session::new(Editor::for_test(Buffer::open(&path).unwrap()));
    assert!(session.is_watching());
    let ticks = |session: &mut Session, text: &str, patience: u64| {
        let deadline = Instant::now() + Duration::from_millis(patience);
        while session.editor().buffer().text() != text && Instant::now() < deadline {
            session.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        session.editor().buffer().text()
    };
    ticks(&mut session, "never", 100); // watched from the first tick on
    std::fs::write(&path, "b\n").unwrap();
    assert_eq!(ticks(&mut session, "b", 5000), "b");
    // as editors save: a new file renamed over the old one
    std::fs::write(dir.join("new"), "c\n").unwrap();
    std::fs::rename(dir.join("new"), &path).unwrap();
    assert_eq!(ticks(&mut session, "c", 5000), "c");
    // the text of a file that went stays, to be saved again
    std::fs::remove_file(&path).unwrap();
    assert_eq!(ticks(&mut session, "", 500), "c");
}

#[test]
fn a_merge_stops_at_conflicts_which_are_resolved_and_committed() {
    let dir = crate::testing::git_repository("resolve", &[("a.txt", "a\nb\nc\n")]);
    let identity = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let commit_all = |message: &str| {
        let mut args = identity.to_vec();
        args.extend(["commit", "-qam", message]);
        git::run(&dir, &args).unwrap();
    };
    git::branch::new_branch(&dir, "other", "main").unwrap();
    std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
    commit_all("theirs");
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
    commit_all("yours");

    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    // Space on the other branch: its actions, `m` is Merge
    session.press("<Esc> gbother m");
    let Some(Popup::Conflicts(conflicts)) = session.popup() else {
        panic!("the Conflicts dialog opens by itself");
    };
    assert_eq!(conflicts.files(), [dir.join("a.txt")]);

    // merge window: the conflict is current; take yours, then theirs too, and save
    session.press("<CR>");
    assert_eq!(session.input_mode(), Mode::MergeView);
    assert_eq!(session.merge_view().unwrap().unresolved_count(), 1);
    session.press("<C-s>");
    assert!(
        session.merge_view().is_some(),
        "not saved while a conflict is left"
    );
    session.press(">><lt><lt><C-s>");
    assert!(session.merge_view().is_none());
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "a\nYOURS\nTHEIRS\nc\n"
    );
    assert_eq!(
        session.editor().buffer().line(2).to_string(),
        "THEIRS",
        "reloaded"
    );

    // nothing left: the Commit dialog, its message the merge's
    let panel = session.commit_panel().expect("the Commit dialog opens");
    assert!(
        panel
            .message_box()
            .text()
            .starts_with("Merge branch 'other'")
    );
    session.press("c");
    session.wait_for_background();
    let parents = git::run(&dir, &["rev-list", "--parents", "-n1", "HEAD"]).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&parents).split_whitespace().count(),
        3
    );
    assert_eq!(git::merge::operation(&dir), git::merge::Operation::Other);
}

#[test]
fn a_commit_runs_in_the_background_and_a_rejected_one_keeps_the_dialog() {
    use std::os::unix::fs::PermissionsExt;
    let dir = crate::testing::git_repository("commit-background", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    // a pre-commit hook that says no while .git/reject exists, and otherwise waits for
    // .git/go (5 s at most)
    let hooks = dir.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    let script = "#!/bin/sh\n\
            if [ -f .git/reject ]; then echo 'lint failed' >&2; exit 1; fi\n\
            i=0\n\
            while [ ! -f .git/go ] && [ $i -lt 100 ]; do sleep 0.05; i=$((i+1)); done\n";
    std::fs::write(&hook, script).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    git::run(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]).unwrap();
    std::fs::write(dir.join(".git/reject"), "").unwrap();
    let mut session = on_repository(&dir, Buffer::default());

    // the hook says no: the dialog stays, with its message, and tells why
    session.press(" gciFix<Esc><Esc>c");
    session.wait_for_background();
    let status = session.editor().status().unwrap_or_default().to_string();
    assert!(status.starts_with("Commit failed"), "{status}");
    assert!(status.contains("lint failed"), "{status}");
    let panel = session.commit_panel().expect("still open");
    assert_eq!(panel.message_box().text(), "Fix");

    // a slow hook: keys are taken while it runs, and a second commit waits its turn
    std::fs::remove_file(dir.join(".git/reject")).unwrap();
    session.press("c");
    assert_eq!(session.progress().map(|(name, _)| name), Some("Commit"));
    assert_eq!(git::last_message(&dir).as_deref(), Some("start"));
    session.press("c");
    assert_eq!(session.editor().status(), Some("Commit is still running"));
    std::fs::write(dir.join(".git/go"), "").unwrap();
    session.wait_for_background();
    assert_eq!(session.editor().status(), Some("Committed 1 file: Fix"));
    assert!(session.commit_panel().is_none(), "committing closes it");
    assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
}

#[test]
fn d_in_the_commit_dialog_rolls_a_file_back_once_confirmed() {
    let dir = crate::testing::git_repository("commit-roll-back", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    std::fs::write(dir.join("new.txt"), "n\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    // an unsaved edit in the editor goes too
    session.press("<Esc>Ax<Esc> gc");
    // Esc keeps the changes
    session.press("d");
    assert!(matches!(session.popup(), Some(Popup::File(_))));
    session.press("<Esc>");
    assert_eq!(session.focus(), Focus::Commit);
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a2\n");

    session.press("d<CR>");
    assert_eq!(session.editor().status(), Some("Rolled back a.txt"));
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
    assert_eq!(session.editor().buffer().line(0).to_string(), "a");
    assert!(!session.editor().buffer().is_dirty());
    assert_eq!(session.focus(), Focus::Commit, "back in the dialog");
    let panel = session.commit_panel().unwrap();
    let names: Vec<_> = panel
        .rows()
        .iter()
        .map(|change| change.path.clone())
        .collect();
    assert_eq!(names, [dir.join("new.txt")]);

    // an unversioned file has nothing to go back to
    session.press("d");
    assert!(session.popup().is_none());
    let status = session.editor().status().unwrap_or_default();
    assert!(status.contains("unversioned"), "{status}");
}

#[test]
fn clicking_an_annotation_shows_its_commit_in_the_git_panel() {
    let dir = crate::testing::git_repository("annotation-click", &[("a.txt", "one\n")]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    crate::testing::commit_all(&dir, "add two");
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    session.press("<Esc> ghB");
    session.wait_for_background();
    let tip = session.editor().status().unwrap_or_default();
    assert!(tip.contains("click a label for its commit"), "{tip}");
    let window = session.editor().active_window();
    let target = MouseTarget::Annotation(window, 0);
    session.handle_mouse(MouseKind::Press, target, Instant::now(), 10);
    assert_eq!(session.focus(), Focus::Git);
    let panel = session.git_panel().unwrap();
    assert_eq!(panel.selected_commit().unwrap().subject, "start");
}

#[test]
fn enter_on_a_branch_limits_the_git_log_to_it() {
    let dir = crate::testing::git_repository("log-branch", &[("a.txt", "a\n")]);
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gg<Tab><Tab><Tab>");
    // down the Branches pane to the first branch
    while !matches!(
        session.git_panel().unwrap().branches.selected_row(),
        Some(crate::branches::Row::Branch(_))
    ) {
        session.handle_key(Key::char('j'));
    }
    session.press("<CR>");
    assert_eq!(session.git_panel().unwrap().branch(), Some("main"));
    session.press("<CR>");
    assert_eq!(session.git_panel().unwrap().branch(), None);
}

thread_local! {
    static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Stands in for the browser: notes what it was asked to open.
fn record_url(url: &str) -> std::io::Result<()> {
    OPENED.with_borrow_mut(|opened| opened.push(url.to_string()));
    Ok(())
}

#[test]
fn links_open_only_web_pages_and_files_inside_the_project() {
    let base = crate::testing::TempDir::new("unsafe-links");
    std::fs::create_dir_all(base.join("project/docs")).unwrap();
    let dir = base.join("project");
    std::fs::write(base.join("outside.md"), "secret\n").unwrap();
    std::fs::write(dir.join("top.md"), "# Top\n").unwrap();
    // the absolute path outside the project is a file that exists on every system, so the
    // answer is "outside the project" and not "there is no such file"
    let outside = base.join("outside.md").display().to_string();
    let page = format!(
        "[a](evil://x) [b](file:///etc/hostname) [c]({outside}) [d](../../outside.md) [e](../top.md)\n"
    );
    std::fs::write(dir.join("docs/a.md"), page).unwrap();
    let editor = Editor::for_test(Buffer::open(&dir.join("docs/a.md")).unwrap());
    let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
    session.open_url = record_url;
    session.press("<Esc><Tab>");
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
        })
        .unwrap();
    let a = dir.join("docs/a.md");
    // a scheme other than http, https or mailto is not handed to the system
    session.press("gx");
    assert!(OPENED.with_borrow(Vec::is_empty));
    assert!(
        session
            .editor()
            .status()
            .unwrap_or_default()
            .contains("evil://x")
    );
    session.press("wgx");
    assert!(
        OPENED.with_borrow(Vec::is_empty),
        "file:// is not a web page"
    );
    // files outside the project stay closed, an absolute path too
    for _ in 0..2 {
        session.press("wgx");
        assert_eq!(session.editor().buffer().path(), Some(a.as_path()));
        let status = session.editor().status().unwrap_or_default();
        assert!(status.contains("outside the project"), "{status}");
    }
    // up a folder, still inside: opens
    session.press("wgx");
    let top = dir.join("top.md");
    assert_eq!(session.editor().buffer().path(), Some(top.as_path()));
}

#[test]
fn a_web_link_opens_only_when_confirmed() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("see https://x.dev/a")));
    session.open_url = record_url;
    session.press("wgx");
    assert!(OPENED.with_borrow(Vec::is_empty));
    assert!(
        session
            .editor()
            .status()
            .unwrap_or_default()
            .starts_with("Open https://x.dev/a?"),
        "{:?}",
        session.editor().status()
    );
    // any key but `y` declines it
    session.press("n");
    assert!(OPENED.with_borrow(Vec::is_empty));
    session.press("gxy");
    assert_eq!(OPENED.with_borrow(Clone::clone), ["https://x.dev/a"]);
}

/// A file on disk whose unsaved text from a previous session is kept, in an editor
/// about to open it.
fn offering_session(dir: &crate::testing::TempDir) -> Session {
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "on disk\n").unwrap();
    crate::recovery::Recovery::new(dir.path().join("kept")).store(&file, "kept text");
    let mut editor =
        Editor::for_test(Buffer::default()).with_recovery_folder(dir.path().join("kept"));
    editor.open_file(&file);
    Session::new(editor)
}

#[test]
fn y_loads_the_text_kept_from_a_previous_session() {
    let dir = crate::testing::TempDir::new("recovery-yes");
    let mut session = offering_session(&dir);
    assert!(session.editor().is_offering_recovery());
    session.press("y");
    assert!(!session.editor().is_offering_recovery());
    assert_eq!(session.editor().buffer().text(), "kept text");
    assert!(session.editor().buffer().is_dirty());
}

#[test]
fn n_drops_the_text_kept_from_a_previous_session() {
    let dir = crate::testing::TempDir::new("recovery-no");
    let mut session = offering_session(&dir);
    session.press("n");
    assert!(!session.editor().is_offering_recovery());
    assert_eq!(session.editor().buffer().text(), "on disk");
    let kept = crate::recovery::Recovery::new(dir.path().join("kept"));
    assert!(!kept.has(&dir.path().join("a.txt")));
}

#[test]
fn a_repository_that_can_run_programs_warns_when_it_opens() {
    let dir = crate::testing::git_repository("trust-warn", &[("a.txt", "a\n")]);
    crate::git::run(dir.path(), &["config", "core.sshCommand", "ssh"]).unwrap();
    let session = on_repository(dir.path(), Buffer::from_text("a\n"));
    let status = session.editor().status().unwrap_or_default();
    assert!(status.contains("can run programs"), "{status}");
}

#[test]
fn gx_opens_the_web_address_under_the_cursor() {
    let text = "see (https://x.dev/a). or ftp://y";
    let mut session = Session::new(Editor::for_test(Buffer::from_text(text)));
    session.open_url = record_url;
    session.press("wwgxy");
    assert_eq!(OPENED.with_borrow(Clone::clone), ["https://x.dev/a"]);
    session.press("$gx");
    assert_eq!(OPENED.with_borrow(Vec::len), 1);
    assert_eq!(
        session.editor().status(),
        Some("No web address under the cursor")
    );
}

#[test]
fn gf_opens_the_file_named_under_the_cursor() {
    let dir = crate::testing::TempDir::new("gf");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a.rs"), "mod b; // see src/b.rs, c.rs\n").unwrap();
    std::fs::write(dir.join("src/b.rs"), "b\n").unwrap();
    std::fs::write(dir.join("src/c.rs"), "c\n").unwrap();
    let open = |keys: &str| {
        let editor = Editor::for_test(Buffer::open(&dir.join("src/a.rs")).unwrap());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
        // the Project tool window has focus at first
        session.press("<Esc>");
        session.press(keys);
        session
    };
    // from the project's folder, and from the file's own
    let session = open("fsWgf");
    assert_eq!(
        session.editor().buffer().path(),
        Some(dir.join("src/b.rs").as_path())
    );
    let session = open("$gf");
    assert_eq!(
        session.editor().buffer().path(),
        Some(dir.join("src/c.rs").as_path())
    );
    let session = open("gf");
    assert_eq!(
        session.editor().status(),
        Some("E447: Can't find file \"mod\" in path")
    );
    let session = open("f;lgf");
    assert_eq!(
        session.editor().status(),
        Some("E446: No file name under cursor")
    );
}

#[test]
fn leader_keys_work_on_a_markdown_preview_at_the_page_s_cursor() {
    let text = "# Title\n\nfirst words\n\nsecond line\n";
    let dir = crate::testing::git_repository("preview-leader", &[("a.md", text)]);
    let changed = text.replace("second", "changed");
    std::fs::write(dir.join("a.md"), &changed).unwrap();
    let on_page = |keys: &str| {
        let mut session = on_repository(&dir, Buffer::open(&dir.join("a.md")).unwrap());
        let draw = |session: &Session| {
            let backend = ratatui::backend::TestBackend::new(60, 12);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| {
                    crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
                })
                .unwrap();
        };
        session.press("<Esc><Tab>");
        draw(&session);
        session.press(keys);
        draw(&session);
        session
    };

    // every leader key of the text is one of the page's too
    let keymap = crate::vim::default_keymap();
    let leader = |mode: Mode| {
        let mut keys: Vec<String> = keymap
            .sequences()
            .into_iter()
            .filter(|(of, keys)| *of == mode && keys[0] == Key::char(' '))
            .map(|(_, keys)| Key::sequence_notation(&keys))
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(leader(Mode::MarkdownPreview), leader(Mode::Normal));

    assert!(matches!(on_page("  ").popup(), Some(Popup::Everywhere(_))));
    assert_eq!(text_popup(&on_page(" /")).query(), "");
    assert_eq!(on_page(" gc").focus(), Focus::Commit);

    // the word, or the selection, on the page
    for (keys, word) in [("/first<CR> sw", "first"), ("/words<CR>vll sw", "wor")] {
        let session = on_page(keys);
        assert_eq!(text_popup(&session).query(), word, "{keys}");
    }

    // git keys act on the line the page's cursor came from
    let is_edited = |keys: &str| {
        let mut session = on_page(keys);
        session.wait_for_background();
        match session.popup() {
            Some(Popup::Blame(card)) => {
                assert!(!matches!(card.content, blame_card::Content::Loading));
                matches!(card.content, blame_card::Content::Edited(_))
            }
            _ => panic!("the blame card is open"),
        }
    };
    assert!(is_edited("/changed<CR> ghb"));
    assert!(!is_edited("/first<CR> ghb"));
    assert_eq!(on_page("/changed<CR> ghp").focus(), Focus::Diff);
    let rolled_back = on_page("/changed<CR> ghr");
    assert_eq!(rolled_back.editor().buffer().text(), text.trim_end());
    assert!(rolled_back.editor().is_previewing());
}

#[test]
fn a_place_opened_in_a_previewed_file_shows_on_its_page() {
    let dir = crate::testing::TempDir::new("preview-go-to");
    let text: String = (0..40).map(|n| format!("line {n}\n\n")).collect();
    std::fs::write(dir.join("a.md"), text).unwrap();
    let mut editor = Editor::for_test(Buffer::open(&dir.join("a.md")).unwrap());
    editor.apply(&Action::TogglePreview);
    let draw = |editor: &Editor| {
        let backend = ratatui::backend::TestBackend::new(60, 12);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                crate::ui::render(frame, &crate::ui::Screen::of(editor));
            })
            .unwrap();
        crate::testing::screen_rows(terminal.backend().buffer()).join("\n")
    };
    assert!(!draw(&editor).contains("line 30"));
    editor.go_to(Position::new(60, 0));
    assert!(draw(&editor).contains("line 30"));
    editor.apply(&Action::TogglePreview);
    assert_eq!(editor.cursor().pos, Position::new(60, 0));
}

#[test]
fn closing_the_last_tab_goes_to_the_project_tree() {
    let dir = crate::testing::TempDir::new("last-tab");
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    let opened = || {
        let mut editor = Editor::for_test(Buffer::open(&dir.join("a.txt")).unwrap());
        editor.open(Buffer::open(&dir.join("b.txt")).unwrap());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
        session.press("<Esc>");
        session
    };
    for close in [" bd", ":bd<CR>", ":q<CR>"] {
        let mut session = opened();
        session.press(close);
        assert_eq!(session.focus(), Focus::Editor, "{close}: a tab is left");
        session.press(close);
        assert_eq!(session.focus(), Focus::Project, "{close}");
        // and from there the tree's keys open a file again
        session.press("gg<CR>");
        assert_eq!(session.focus(), Focus::Editor, "{close}");
    }

    // a hidden tree shows again
    let mut session = opened();
    session.press(" e e bd bd");
    assert!(session.project().is_some(), "the tree shows");
    assert_eq!(session.focus(), Focus::Project);

    // a new file is for typing in, and a refused close changes nothing
    let mut session = opened();
    session.press(" bd fn");
    assert_eq!(session.focus(), Focus::Editor);
    let mut session = opened();
    session.press(" bdx bd");
    assert_eq!(session.focus(), Focus::Editor);

    // the keys left in a macro still go to the text, never to the tree
    let mut session = opened();
    session.press(" bd");
    session.editor.set_recording_macro(Some('a'), "");
    session.editor.set_recording_macro(None, " bdix<Esc>");
    session.press("@a");
    assert_eq!(session.editor().buffer().text(), "x");
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn windows_tabs_and_the_tree_are_reachable_from_a_markdown_preview() {
    let dir = crate::testing::TempDir::new("preview-windows");
    std::fs::write(dir.join("a.md"), "# A\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    let previewing = || {
        let mut editor = Editor::for_test(Buffer::open(&dir.join("b.txt")).unwrap());
        editor.open(Buffer::open(&dir.join("a.md")).unwrap());
        let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
        session.press("<Esc><Tab>");
        assert_eq!(session.input_mode(), Mode::MarkdownPreview);
        session
    };
    let shown = |session: &Session| {
        let path = session.editor().buffer().path().unwrap();
        path.file_name().unwrap().to_string_lossy().into_owned()
    };

    // a file beside the page: each key leaves the page, which stays rendered
    for (away, back) in [
        ("<C-l>", "<C-h>"),
        ("<C-w>l", "<C-w>h"),
        ("<C-w>w", "<C-w>w"),
    ] {
        let mut session = previewing();
        session.press(&format!(":vs {}<CR>", dir.join("b.txt").display()));
        session.press("<C-h>");
        assert_eq!(session.input_mode(), Mode::MarkdownPreview);
        session.press(away);
        assert_eq!(shown(&session), "b.txt", "{away}");
        assert_eq!(session.input_mode(), Mode::Normal, "{away}");
        session.press(back);
        assert_eq!(shown(&session), "a.md", "{back}");
        assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{back}");
    }

    // the tree, from the leftmost window
    for keys in ["<C-h>", " e"] {
        let mut session = previewing();
        session.press(keys);
        assert_eq!(session.focus(), Focus::Project, "{keys}");
        session.press("<C-l>");
        assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{keys}");
    }

    // the tabs of this window
    for (away, back) in [("H", "L"), ("[b", "]b")] {
        let mut session = previewing();
        session.press(away);
        assert_eq!(shown(&session), "b.txt", "{away}");
        session.press(back);
        assert_eq!(session.input_mode(), Mode::MarkdownPreview, "{back}");
    }
}

#[test]
fn links_on_a_markdown_preview_open_pages_headings_and_files() {
    let dir = crate::testing::TempDir::new("links");
    let page = "[site](https://x.dev) [b](b.md) [down](#usage)\n\n## Usage\n\ntext\n";
    std::fs::write(dir.join("a.md"), page).unwrap();
    std::fs::write(dir.join("b.md"), "# B\n").unwrap();
    let editor = Editor::for_test(Buffer::open(&dir.join("a.md")).unwrap());
    let mut session = Session::new(editor).with_project(ProjectTree::open(&dir).unwrap());
    session.open_url = record_url;
    // drawing lays the page out and notes where its links are
    let draw = |session: &Session| {
        let backend = ratatui::backend::TestBackend::new(60, 12);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                crate::ui::render(frame, &crate::ui::Screen::of(session.editor()));
            })
            .unwrap();
    };
    let page_cursor = |session: &Session| {
        let editor = session.editor();
        let content = editor.window(editor.active_window());
        content.view.preview.as_ref().unwrap().cursor.get()
    };
    session.press("<Esc><Tab>");
    draw(&session);

    session.press("gxy");
    assert_eq!(OPENED.with_borrow(Vec::clone), ["https://x.dev"]);
    assert_eq!(session.editor().status(), Some("Opened https://x.dev"));
    // a heading on the page
    session.press("ww<CR>");
    assert_eq!(page_cursor(&session).line, 2, "at 'Usage'");
    session.press("gx");
    assert_eq!(session.editor().status(), Some("No link at the cursor"));
    // a click (no drag) on a link follows it
    let window = session.editor().active_window();
    let on_site = MouseTarget::Text(window, Position::new(0, 1));
    let now = Instant::now();
    session.handle_mouse(MouseKind::Press, on_site, now, 10);
    session.handle_mouse(MouseKind::Release, on_site, now, 10);
    session.press("y");
    assert_eq!(OPENED.with_borrow(Vec::len), 2);
    // a file beside this one opens in a tab
    session.press("wgx");
    assert_eq!(
        session.editor().buffer().path(),
        Some(dir.join("b.md").as_path())
    );

    // a heading in another file: its page opens there; a wikilink names a .md file
    let page = "[part](c.md#second-part) [[c]]\n";
    std::fs::write(dir.join("d.md"), page).unwrap();
    std::fs::write(dir.join("c.md"), "# C\n\ntext\n\n## Second part\n").unwrap();
    let open_d = format!(":e {}<CR><Tab>", dir.join("d.md").display());
    session.press(&open_d);
    draw(&session);
    session.press("gx");
    let c = dir.join("c.md");
    assert_eq!(session.editor().buffer().path(), Some(c.as_path()));
    assert!(session.editor().is_previewing());
    draw(&session);
    assert_eq!(page_cursor(&session).line, 5, "at 'Second part'");
    // back to d.md's tab, which still shows its page: the wikilink at the end
    session.press(&format!("<Tab>:e {}<CR>", dir.join("d.md").display()));
    assert!(session.editor().is_previewing());
    draw(&session);
    session.press("$gx");
    assert_eq!(session.editor().buffer().path(), Some(c.as_path()));
}

#[test]
fn rolling_back_a_file_saves_no_other() {
    let dir =
        crate::testing::git_repository("roll-back-one", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    // b.txt edited in the editor, not saved
    let open_b = format!("<Esc>:e {}<CR>Ax<Esc>", dir.join("b.txt").display());
    session.press(&format!("{open_b} gcd<CR>"));
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("b.txt")).unwrap(),
        "b\n",
        "b.txt saved"
    );
    assert!(session.editor().buffer().is_dirty(), "b.txt still unsaved");
}

#[test]
fn commit_and_push_pushes_what_was_committed() {
    let (mine, _) = crate::testing::git_repository_with_remote("commit-push");
    let mut session = on_repository(&mine, Buffer::default());
    let pushed = |dir: &Path| {
        let subject = git::run(dir, &["log", "-1", "--format=%s", "origin/main"]).unwrap();
        String::from_utf8(subject).unwrap().trim().to_string()
    };
    // Ctrl+P while typing the message, P in the file list
    for (edit, notation, subject) in [
        ("ONE\n", " gciFirst<C-p>", "First"),
        ("TWO\n", " gciSecond<Esc><Esc>P", "Second"),
    ] {
        std::fs::write(mine.join("a.txt"), edit).unwrap();
        session.press(notation);
        session.wait_for_background();
        assert_eq!(
            session.editor().status(),
            Some("Pushed 1 commit to origin/main")
        );
        assert!(session.commit_panel().is_none());
        assert_eq!(pushed(&mine), subject);
    }
}

#[test]
fn clicking_files_in_the_commit_dialog_selects_ticks_and_shows_their_diff() {
    let dir = crate::testing::git_repository("commit-mouse", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gci");
    let start = Instant::now();
    let press = |session: &mut Session, row, on_tick, after_ms| {
        let target = MouseTarget::CommitFile { row, on_tick };
        let at = start + Duration::from_millis(after_ms);
        session.handle_mouse(MouseKind::Press, target, at, 10);
    };
    let panel = |session: &Session| session.commit_panel().unwrap().selected();

    // a click on a file selects it, its diff shows and keys go back to the list
    press(&mut session, 1, false, 0);
    assert_eq!(panel(&session), 1);
    assert_eq!(session.input_mode(), Mode::CommitFiles);
    let preview = session.commit_panel().unwrap().preview().unwrap();
    assert_eq!(preview.path, dir.join("b.txt"));
    // a click on its checkbox unticks it
    press(&mut session, 1, true, 1000);
    assert!(
        !session
            .commit_panel()
            .unwrap()
            .is_checked(&dir.join("b.txt"))
    );
    // the wheel moves through the files
    session.handle_mouse(
        MouseKind::ScrollUp,
        MouseTarget::CommitFile {
            row: 1,
            on_tick: false,
        },
        start,
        10,
    );
    assert_eq!(panel(&session), 0);
    // a double click shows the file's diff side by side
    press(&mut session, 0, false, 2000);
    assert!(session.diff_view().is_none());
    press(&mut session, 0, false, 2100);
    assert!(session.diff_view().is_some());
}

#[test]
fn c_without_a_message_goes_to_the_message() {
    let dir = crate::testing::git_repository("commit-no-message", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "b\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gcc");
    assert_eq!(session.input_mode(), Mode::CommitMessage);
    assert!(session.progress().is_none(), "nothing is committed");
    session.press("Fix<C-c>");
    session.wait_for_background();
    assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
}

#[test]
fn the_commit_windows_panes_message_and_keys_can_be_clicked() {
    let dir = crate::testing::git_repository("commit-clicks", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "b\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gc");
    assert!(session.is_busy(), "the lines are being counted");
    session.wait_for_background();
    assert_eq!(session.commit_panel().unwrap().ticked(), (1, 1, 1));
    let click = |session: &mut Session, target| {
        session.handle_mouse(MouseKind::Press, target, Instant::now(), 10);
    };
    let line = |line| MouseTarget::CommitDiffLine {
        line,
        on_tick: false,
    };
    click(&mut session, line(1));
    assert_eq!(session.input_mode(), Mode::CommitDiff);
    assert_eq!(session.commit_panel().unwrap().diff.current_line(), Some(1));
    click(&mut session, MouseTarget::CommitMessage);
    assert_eq!(session.input_mode(), Mode::CommitMessage);
    session.press("Fix");
    click(&mut session, MouseTarget::Key(Key::ctrl('c')));
    session.wait_for_background();
    assert_eq!(git::last_message(&dir).as_deref(), Some("Fix"));
}

#[test]
fn text_copied_in_the_commit_message_pastes_in_the_editor() {
    let dir = crate::testing::git_repository("message-copy", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "b\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    // from the editor, so closing the dialog goes back there
    session.press("<Esc> gciFix parser<Esc>");
    assert_eq!(session.cursor_mode(), Mode::Normal, "a block cursor");
    assert_eq!(session.input_mode(), Mode::CommitMessage);
    // copy "parser", leave the message and the dialog, paste in the editor
    session.press("bvey<Esc><Esc>P");
    assert!(session.commit_panel().is_none());
    assert_eq!(session.editor().buffer().text(), "parser");
}

#[test]
fn the_commit_window_needs_a_repository() {
    let mut session = Session::new(Editor::for_test(Buffer::default()));
    session.press(" gc");
    assert!(session.commit_panel().is_none());
    assert_eq!(
        session.editor().status(),
        Some("Commit: not in a git repository")
    );
}

#[test]
fn clicking_in_another_window_focuses_it() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("ab\ncd")));
    session.handle_key(Key::ctrl('w'));
    session.handle_key(Key::char('v'));
    let left = session.editor().layout().windows()[0];
    let at = MouseTarget::Text(left, crate::text::Position::new(1, 1));
    session.handle_mouse(MouseKind::Press, at, Instant::now(), 10);
    assert_eq!(session.editor().active_window(), left);
    assert_eq!(
        session.editor().cursor().pos,
        crate::text::Position::new(1, 1)
    );
}

#[test]
fn the_tree_keeps_its_state_while_hidden() {
    let (session, _root) = on_folder("keep", "l e e");
    assert_eq!(session.project().unwrap().entries().len(), 3);
}

fn text(line: usize, col: usize) -> MouseTarget {
    MouseTarget::Text(1, crate::text::Position::new(line, col))
}

/// A session on `text` after the mouse events, each `ms` milliseconds after the first.
fn after_mouse(text: &str, events: &[(MouseKind, MouseTarget, u64)]) -> Session {
    let mut session = Session::new(Editor::for_test(Buffer::from_text(text)));
    let start = Instant::now();
    for &(kind, target, ms) in events {
        session.handle_mouse(kind, target, start + Duration::from_millis(ms), 10);
    }
    session
}

#[test]
fn dragging_the_trees_edge_resizes_it() {
    use MouseKind::*;
    let (mut session, _root) = on_folder("resize", "");
    let width = |session: &Session| session.project().unwrap().width();
    let start = Instant::now();
    let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
    mouse(Press, MouseTarget::TreeEdge(31));
    mouse(Drag, MouseTarget::TreeEdge(44));
    mouse(Release, MouseTarget::TreeEdge(44));
    assert_eq!(width(&session), 45, "the edge follows the mouse");
    let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
    mouse(Press, MouseTarget::TreeEdge(44));
    mouse(Drag, MouseTarget::TreeEdge(2));
    mouse(Release, MouseTarget::TreeEdge(2));
    assert_eq!(width(&session), 16, "never narrower than that");
    let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
    mouse(Drag, MouseTarget::TreeEdge(30));
    assert_eq!(width(&session), 16, "a drag that didn't start on the edge");
}

#[test]
fn dragging_a_windows_edge_resizes_the_split() {
    use MouseKind::*;
    let mut session = Session::new(Editor::for_test(Buffer::from_text("a")));
    session.press("<C-w>v");
    let right = session.editor().active_window();
    let widths = |session: &Session| -> Vec<u16> {
        let editor = session.editor();
        let arranged = editor.layout().arrange(editor.windows_area.get());
        arranged.iter().map(|(_, area)| area.width).collect()
    };
    let edge = |at| MouseTarget::WindowEdge {
        window: right,
        vertical: true,
        at,
    };
    let start = Instant::now();
    let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
    // 80 columns: 40 | 39, the divider at column 40
    mouse(Press, edge(40));
    mouse(Drag, edge(25));
    mouse(Release, edge(25));
    assert_eq!(widths(&session), [25, 54], "the divider follows the mouse");
    let mut mouse = |kind, target| session.handle_mouse(kind, target, start, 10);
    mouse(Drag, edge(60));
    assert_eq!(
        widths(&session),
        [25, 54],
        "a drag that didn't start on the edge"
    );
}

#[test]
fn dragging_selects_text_in_visual_mode() {
    use MouseKind::*;
    let session = after_mouse(
        "hello world\nsecond",
        &[
            (Press, text(0, 2), 0),
            (Drag, text(0, 5), 10),
            (Drag, text(1, 3), 20),
            (Release, text(1, 3), 30),
        ],
    );
    assert_eq!(session.editor().mode(), Mode::Visual);
    assert_eq!(
        session.editor().selection(),
        Some(crate::vim::Range::Chars {
            start: crate::text::Position::new(0, 2),
            end: crate::text::Position::new(1, 4),
        })
    );
}

#[test]
fn a_click_moves_the_cursor_and_ends_a_selection() {
    use MouseKind::*;
    let session = after_mouse(
        "hello world",
        &[
            (Press, text(0, 0), 0),
            (Drag, text(0, 4), 10),
            (Release, text(0, 4), 20),
            (Press, text(0, 8), 1000),
        ],
    );
    assert_eq!(session.editor().mode(), Mode::Normal);
    assert_eq!(session.editor().cursor().pos.col, 8);
    // a press without a drag selects nothing
    assert!(
        after_mouse("ab", &[(Press, text(0, 1), 0), (Release, text(0, 1), 10)])
            .editor()
            .selection()
            .is_none()
    );
}

#[test]
fn a_double_click_selects_the_word() {
    use MouseKind::*;
    let events = [
        (Press, text(0, 7), 0),
        (Release, text(0, 7), 50),
        (Press, text(0, 7), 150),
    ];
    let session = after_mouse("hello world", &events);
    assert_eq!(
        session.editor().selection(),
        Some(crate::vim::Range::Chars {
            start: crate::text::Position::new(0, 6),
            end: crate::text::Position::new(0, 11),
        })
    );
    // too slow, or somewhere else: just two clicks
    let slow = [(Press, text(0, 7), 0), (Press, text(0, 7), 900)];
    assert!(
        after_mouse("hello world", &slow)
            .editor()
            .selection()
            .is_none()
    );
}

#[test]
fn the_wheel_scrolls_and_keeps_the_cursor_in_view() {
    let text: String = (0..30).map(|n| format!("line {n}\n")).collect();
    let session = after_mouse(&text, &[(MouseKind::ScrollDown, text_target(), 0); 2]);
    assert_eq!(session.editor().view().viewport.get().top, 6);
    // scrolloff: 4 lines above the cursor
    assert_eq!(session.editor().cursor().pos.line, 10);
    let session = after_mouse(&text, &[(MouseKind::ScrollUp, text_target(), 0)]);
    assert_eq!(session.editor().view().viewport.get().top, 0);
}

fn text_target() -> MouseTarget {
    text(0, 0)
}

#[test]
fn a_click_cancels_a_half_typed_command() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("abc")));
    session.handle_key(Key::char('d'));
    session.handle_mouse(MouseKind::Press, text(0, 2), Instant::now(), 10);
    session.handle_key(Key::char('l'));
    assert_eq!(session.editor().buffer().line(0).to_string(), "abc");
    assert_eq!(session.editor().cursor().pos.col, 2);
}

#[test]
fn clicking_the_tree_selects_and_double_clicking_opens() {
    let (mut session, _root) = on_folder("click", "<Esc>");
    let start = Instant::now();
    session.handle_mouse(MouseKind::Press, MouseTarget::TreeRow(1), start, 10);
    assert_eq!(session.focus(), Focus::Project);
    assert_eq!(session.project().unwrap().selected(), 1);
    assert!(session.editor().buffer().path().is_none());

    session.handle_mouse(
        MouseKind::Press,
        MouseTarget::TreeRow(1),
        start + Duration::from_millis(100),
        10,
    );
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn clicking_a_tab_switches_to_it() {
    let (mut session, _root) = on_folder("tabs", "jl<C-h>kll<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    session.handle_mouse(MouseKind::Press, MouseTarget::Tab(1, 0), Instant::now(), 10);
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
}

fn files_popup(session: &Session) -> &crate::search::FileSearch {
    match session.popup() {
        Some(Popup::Everywhere(everywhere)) => &everywhere.files,
        _ => panic!("Search Everywhere is not open"),
    }
}

#[test]
fn q_records_keys_and_at_plays_them_until_a_motion_fails() {
    assert_normal(&[
        (
            "|apple\nbanana\ncherry",
            "qaI-<Esc>A;<Esc>jq2@a",
            "-apple;\n-banana;\n-cherry|;",
        ),
        // a count stops early once j fails on the last line
        ("|a\nb\nc\nd", "qaxjq10@a", "\n\n\n|"),
        // @@ plays the last register again
        ("|a\na\na", "qqxjq@q@@", "\n\n|"),
        // a yanked line plays too, its line break as Enter
        ("|xx\nabcd\nz", "\"byyj@b", "xx\ncd\n|z"),
        // a macro playing another one
        ("|@b\nxx\nabcd", "\"ayyj\"bylj@a", "@b\nxx\n|bcd"),
    ]);
}

#[test]
fn q_ends_recording_only_in_normal_mode_and_capitals_add_to_a_register() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
    session.press("qa");
    assert_eq!(session.editor().recording_macro(), Some('a'));
    // q typed as text, then the q that ends the recording
    session.press("iq<Esc>q");
    assert_eq!(session.editor().recording_macro(), None);
    session.press("\"ap");
    assert_eq!(session.editor().buffer().text(), "qiq<Esc>");

    let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
    session.press("qaxqqAyyq\"ap");
    assert_eq!(session.editor().buffer().text(), "xyy");

    let mut session = Session::new(Editor::for_test(Buffer::from_text("")));
    session.press("q!");
    assert_eq!(session.editor().recording_macro(), None);
    assert_eq!(
        session.editor().status(),
        Some("E354: Invalid register name: '!'")
    );
    session.press("@@");
    assert_eq!(
        session.editor().status(),
        Some("E748: No previously used register")
    );
}

fn listed(session: &Session) -> Vec<String> {
    files_popup(session)
        .results()
        .iter()
        .map(|result| result.path.clone())
        .collect()
}

#[test]
fn leader_fr_lists_the_files_opened_lately_and_keeps_them_between_runs() {
    let (session, root) = on_folder("recent", "");
    let store = root.join("state/recent");
    let mut session = session.with_recent_files(store.clone());
    session.press("<Esc>  guide<CR>  notes<CR> fr");
    // the file shown now is left out
    assert_eq!(listed(&session), ["docs/guide.md"]);
    session.press("<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));

    let editor = Editor::for_test(Buffer::default());
    let mut again = Session::new(editor)
        .with_project(ProjectTree::open(&root).unwrap())
        .with_recent_files(store);
    again.press("<Esc> fr");
    assert_eq!(listed(&again), ["docs/guide.md", "notes.txt"]);
}

#[test]
fn search_everywhere_starts_with_the_files_shown_lately() {
    let (mut session, _root) = on_folder("everywhere-recent", "<Esc>  guide<CR>  notes<CR>");
    find_then(&mut session, "  ", "");
    // not the one shown now, which stays with the rest
    assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
    assert_eq!(
        files_popup(&session).rows()[0],
        crate::search::Row::Title("Recent")
    );
    session.press("<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
}

#[test]
fn leader_comma_lists_the_open_files_the_one_shown_before_first() {
    let (mut session, _root) = on_folder("switcher", "<Esc>  guide<CR>  notes<CR>");
    session.press(" ,");
    assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
    session.press("<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    // typing narrows the list, and Tab doesn't switch to searching text
    session.press(" ,not<Tab>");
    assert_eq!(listed(&session), ["notes.txt"]);
}

#[test]
fn leader_space_finds_and_opens_a_file() {
    let (session, _root) = on_folder("search", "<Esc>  guide<CR>");
    assert!(session.popup().is_none());
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    assert_eq!(session.focus(), Focus::Editor);

    let (mut session, _root) = on_folder("search", " ff");
    session.wait_for_background();
    assert_eq!(session.focus(), Focus::Popup);
    assert_eq!(session.input_mode(), Mode::Popup);
    assert_eq!(files_popup(&session).results().len(), 2);
}

#[test]
fn typing_in_the_popup_edits_the_query_not_the_text() {
    let (session, _root) = on_folder("query", "jl  notes<BS><BS>tq<C-n><C-p>");
    assert_eq!(files_popup(&session).query(), "nottq");
    assert_eq!(session.editor().buffer().line(0).to_string(), "note");
}

#[test]
fn search_everywhere_moves_its_cursor_like_a_popup_input() {
    let (mut session, _root) = on_folder("search-cursor", "");
    session.press("  notes");
    assert_eq!(files_popup(&session).query(), "notes");
    // Left twice, then typing: the letter goes where the cursor is
    session.press("<Left><Left>X");
    assert_eq!(files_popup(&session).query(), "notXes");
    session.press("<End><BS>");
    assert_eq!(files_popup(&session).query(), "notXe");
    session.press("<Home>M");
    assert_eq!(files_popup(&session).query(), "MnotXe");
}

#[test]
fn the_rename_dialog_moves_its_cursor_and_types_there() {
    let (mut session, _root) = on_folder("rename-cursor", "");
    fn typed(session: &Session) -> Option<&str> {
        match session.popup() {
            Some(Popup::File(dialog)) => dialog.text(),
            _ => panic!("the rename dialog is open"),
        }
    }
    session.press("jr");
    assert_eq!(typed(&session), Some("notes.txt"));
    // the cursor starts behind the name; Left moves through it, typing goes there
    session.press("<Left><Left><Left><Left>X");
    assert_eq!(typed(&session), Some("notesX.txt"));
    session.press("<BS>");
    assert_eq!(typed(&session), Some("notes.txt"));
    session.press("<Esc>");
}

#[test]
fn the_git_filter_moves_its_cursor_like_a_popup_input() {
    let dir = crate::testing::git_repository("filter-cursor", &[("a.txt", "start\n")]);
    let mut session = on_repository(&dir, Buffer::from_text(""));
    session.press(" gg/start");
    assert_eq!(session.input_mode(), Mode::GitFilter);
    // Left twice, then typing: the letter goes where the cursor is
    session.press("<Left><Left>X");
    assert_eq!(session.git_panel().unwrap().filter(), "staXrt");
    session.press("<Esc>");
}

#[test]
fn closing_the_popup_returns_focus_where_it_was() {
    let (session, _root) = on_folder("close", "  x<Esc>");
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Project);
    let (session, _root) = on_folder("close", "<Esc>  x<C-c>");
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn the_mouse_picks_results_and_a_click_outside_closes_the_popup() {
    let (mut session, _root) = on_folder("search-mouse", "  ");
    session.wait_for_background();
    let start = Instant::now();
    session.handle_mouse(MouseKind::Press, MouseTarget::PopupRow(1), start, 10);
    assert_eq!(files_popup(&session).selected(), 1);
    session.handle_mouse(
        MouseKind::Press,
        MouseTarget::PopupRow(1),
        start + Duration::from_millis(100),
        10,
    );
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));

    let (mut session, _) = on_folder("search-mouse", "  ");
    session.handle_mouse(MouseKind::Press, MouseTarget::Nothing, start, 10);
    assert!(session.popup().is_none());
}

fn text_popup(session: &Session) -> &FindInFiles {
    let find = session.popup().and_then(Popup::text_search);
    find.expect("no popup is searching text")
}

/// Types `before`, lets the search finish, then types `after`.
fn find_then(session: &mut Session, before: &str, after: &str) {
    session.press(before);
    session.wait_for_background();
    session.press(after);
}

#[test]
fn find_in_files_jumps_to_the_match() {
    let (mut session, _root) = on_folder("find", "<Esc>");
    find_then(&mut session, " /guide", "");
    let find = text_popup(&session);
    assert_eq!(find.matches().len(), 1);
    assert_eq!(find.matches()[0].relative, "docs/guide.md");

    find_then(&mut session, "", "<CR>");
    assert!(session.popup().is_none());
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    assert_eq!(session.editor().cursor().pos, Position::new(0, 2));
    assert!(session.editor().view().center_cursor.get());
}

#[test]
fn leader_sw_finds_the_word_under_the_cursor_or_the_selection_in_files() {
    let (mut session, _root) = on_folder("search-word", "<Esc>  guide<CR>");
    find_then(&mut session, "w sw", "");
    assert_eq!(text_popup(&session).query(), "Guide");
    assert_eq!(text_popup(&session).matches().len(), 1);
    find_then(&mut session, "<Esc>0vl sw", "");
    assert_eq!(text_popup(&session).query(), "# ");
    assert_eq!(session.editor().mode(), Mode::Normal);
}

#[test]
fn every_text_search_opens_search_everywhere_and_ctrl_d_keeps_to_the_folder() {
    let (mut session, root) = on_folder("one-search", "<Esc>  guide<CR>");
    std::fs::write(root.join("docs/other.txt"), "note\n").unwrap();
    for keys in [" /", " sg", "w sw", " sb"] {
        session.press(keys);
        let Some(Popup::Everywhere(everywhere)) = session.popup() else {
            panic!("{keys}: Search Everywhere opens");
        };
        assert_eq!(everywhere.tab, crate::popup::EverywhereTab::Text, "{keys}");
        session.press("<Esc>");
    }
    // however it was opened, Ctrl+D searches the file's folder, then the project again
    for keys in [" /note", "  note<Tab>"] {
        find_then(&mut session, keys, "");
        assert_eq!(text_popup(&session).matches().len(), 2, "{keys}");
        find_then(&mut session, "<C-d>", "");
        let find = text_popup(&session);
        assert_eq!(find.directory_scope().as_deref(), Some("docs"), "{keys}");
        assert_eq!(find.matches().len(), 1, "{keys}");
        find_then(&mut session, "<C-d>", "");
        assert_eq!(text_popup(&session).matches().len(), 2, "{keys}");
        // Tab goes on to the files' names with what was typed
        session.press("<Tab>");
        assert_eq!(files_popup(&session).query(), "note", "{keys}");
        session.press("<Esc>");
    }
}

#[test]
fn a_resumed_text_search_reads_the_files_again() {
    let (mut session, root) = on_folder("resume-anew", "<Esc>");
    find_then(&mut session, " /guide<Esc>", "");
    std::fs::write(root.join("docs/more.txt"), "guide\n").unwrap();
    find_then(&mut session, " sR", "");
    assert_eq!(text_popup(&session).matches().len(), 2);
}

#[test]
fn leader_sb_finds_lines_in_this_file_only() {
    let (mut session, root) = on_folder("search-buffer", "<Esc>  notes<CR>");
    std::fs::write(root.join("docs/other.txt"), "note\n").unwrap();
    find_then(&mut session, " sbnote", "");
    assert_eq!(
        text_popup(&session).directory_scope().as_deref(),
        Some("notes.txt")
    );
    assert!(text_popup(&session).is_file_scope());
    let files: Vec<_> = text_popup(&session)
        .matches()
        .iter()
        .map(|found| found.relative.clone())
        .collect();
    assert_eq!(files, ["notes.txt"]);
    // Ctrl+D: the whole project again
    find_then(&mut session, "<C-d>", "");
    assert_eq!(text_popup(&session).matches().len(), 2);
}

#[test]
fn leader_s_capital_r_brings_back_the_last_search() {
    let (mut session, _root) = on_folder("resume", "<Esc>");
    find_then(&mut session, " sgguide<Esc>", "");
    assert!(session.popup().is_none());
    find_then(&mut session, " sR", "");
    assert_eq!(text_popup(&session).query(), "guide");
    assert_eq!(text_popup(&session).matches().len(), 1);
    session.press("<Esc> ff");
    session.press("not<Esc> sR");
    assert_eq!(files_popup(&session).query(), "not");
    // nothing searched yet
    let (session, _root) = on_folder("resume-none", "<Esc> sR");
    assert!(session.popup().is_none());
    assert_eq!(session.editor().status(), Some("No search to resume"));
}

fn palette(session: &Session) -> &Palette {
    let Some(Popup::Palette(palette)) = session.popup() else {
        panic!("the command palette is not open");
    };
    palette
}

/// The palette's entry called `name`: its keys and its state.
fn palette_item(session: &Session, name: &str) -> Option<(String, Option<bool>)> {
    let mut shown = palette(session).shown();
    let (item, _) = shown.find(|(item, _)| item.entry.name == name)?;
    Some((item.keys.clone(), item.is_on))
}

#[test]
fn every_way_into_the_palette_opens_it_and_esc_goes_back() {
    for keys in ["<C-p>", "<C-P>", " sC"] {
        for (before, mode) in [
            ("<Esc>", Mode::Normal),
            ("<Esc>v", Mode::Visual),
            ("", Mode::ProjectTree),
            ("<Esc>  guide<CR><Tab>", Mode::MarkdownPreview),
        ] {
            let (mut session, _root) = on_folder("palette-open", before);
            assert_eq!(session.input_mode(), mode);
            session.press(keys);
            assert!(palette(&session).count() > 20, "{keys} in {mode:?}");
            session.press("<Esc>");
            assert!(session.popup().is_none());
            assert_eq!(session.input_mode(), mode);
        }
    }
}

#[test]
fn a_palette_toggle_flips_shows_its_state_and_leaves_the_list_open() {
    let (mut session, _root) = on_folder("palette-toggle", "<Esc><C-p>relative line");
    let name = "Relative line numbers";
    let keys = "<Space>uL".to_string();
    assert_eq!(
        palette_item(&session, name),
        Some((keys.clone(), Some(false)))
    );
    session.press("<CR>");
    assert!(session.editor().relative_numbers());
    assert_eq!(palette_item(&session, name), Some((keys, Some(true))));
    session.press("<CR>");
    assert!(!session.editor().relative_numbers());

    // hiding the tree the palette was opened from leaves the keys to the text
    let (mut session, _root) = on_folder("palette-tree", "<C-p>project tree");
    assert_eq!(
        palette_item(&session, "Project tree").unwrap().1,
        Some(true)
    );
    session.press("<CR>");
    assert_eq!(
        palette_item(&session, "Project tree").unwrap().1,
        Some(false)
    );
    session.press("<CR><CR><Esc>");
    assert_eq!(session.input_mode(), Mode::Normal);
    session.press("<C-p>hidden files<CR>");
    let state = palette_item(&session, "Show hidden files").unwrap().1;
    assert_eq!(state, Some(true));
    assert!(session.file_filter().shows_hidden);
}

#[test]
fn a_palette_command_runs_as_its_keys_do() {
    let (mut session, _root) = on_folder("palette-run", "<Esc>  notes<CR>");
    session.press("<C-p>split right<CR>");
    assert!(session.popup().is_none());
    assert_eq!(session.editor().layout().windows().len(), 2);
    session.press("<C-p>all keys<CR>");
    assert!(matches!(session.popup(), Some(Popup::Help(_))));
    session.press("<Esc><Esc>");
    // the selection is what is searched for
    session.press("0vl<C-p>word under<CR>");
    assert_eq!(text_popup(&session).query(), "no");
    // run last, listed first
    session.press("<Esc><C-p>");
    let chosen = palette(&session).chosen().unwrap();
    assert_eq!(chosen.name, "Find the word under the cursor");
    // the picker goes back to the text, not to the settings panel
    session.press("theme<CR>");
    assert!(matches!(session.popup(), Some(Popup::Theme { .. })));
    session.press("<Esc>");
    assert!(session.popup().is_none());
    // from the tree, the text takes the keys
    session.press(" e<C-p>split below<CR>");
    assert_eq!(session.input_mode(), Mode::Normal);
    // nothing found: nothing runs
    session.press("<C-p>zzzz<CR>");
    assert_eq!(palette(&session).chosen().map(|entry| entry.name), None);
}

#[test]
fn the_palette_leaves_out_what_cannot_run() {
    let (mut session, _root) = on_folder("palette-needs", "<Esc><C-p>");
    for name in ["Push", "Preview", "Reload from disk", "Resume search"] {
        assert_eq!(palette_item(&session, name), None, "{name}");
    }
    session.press("<Esc>  guide<CR><C-p>");
    for name in ["Preview", "Reload from disk", "Resume search"] {
        assert!(palette_item(&session, name).is_some(), "{name}");
    }
    session.press("preview<CR>");
    assert!(session.editor().is_previewing());
    assert_eq!(palette_item(&session, "Preview").unwrap().1, Some(true));
}

#[test]
fn the_palette_asks_before_it_drops_changes_and_dot_does_not_repeat_it() {
    let dir = crate::testing::git_repository("palette-git", &[("a.txt", "one\n")]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    let text = |session: &Session| session.editor().buffer().line(0).to_string();
    session.press("<Esc>x<C-p>roll back<CR>");
    assert!(palette(&session).is_asking);
    session.press("<Esc>");
    assert!(!palette(&session).is_asking);
    assert_eq!(text(&session), "ne");
    session.press("<CR><CR>");
    assert!(session.popup().is_none());
    assert_eq!(text(&session), "one");
    // still the x
    session.press("0.");
    assert_eq!(text(&session), "ne");
}

#[test]
fn the_palette_makes_merges_and_undoes() {
    let dir = crate::testing::git_repository("palette-merge", &[("a.txt", "one\n")]);
    let run = |args: &[&str]| {
        let output = git::run(&dir, args).unwrap();
        String::from_utf8(output).unwrap().trim().to_string()
    };
    let main = run(&["branch", "--show-current"]);
    let mut session = on_repository(&dir, Buffer::open(&dir.join("a.txt")).unwrap());
    session.press("<C-p>new branch<CR>topic<CR>");
    assert_eq!(run(&["branch", "--show-current"]), "topic");
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    run(&["add", "b.txt"]);
    run(&["commit", "-qm", "b"]);
    run(&["checkout", "-q", &main]);
    // only another branch can be picked, and a new name makes none
    session.press("<C-p>merge a<CR>");
    let Some(Popup::Branches(branches)) = session.popup() else {
        panic!("no branch to pick");
    };
    assert!(matches!(branches.selected_row(), Some(Row::Branch(_))));
    session.press("nothere<CR>");
    assert_eq!(run(&["branch", "--list", "nothere"]), "");
    session.press("<C-u>topic<CR>");
    assert!(session.popup().is_none());
    assert_eq!(run(&["branch", "--show-current"]), main);
    assert!(dir.join("b.txt").exists());
    let merged = run(&["rev-parse", "HEAD"]);
    session.press("<C-p>undo last<CR>");
    assert_eq!(run(&["rev-parse", "HEAD"]), merged, "asked first");
    session.press("<CR>");
    assert_ne!(run(&["rev-parse", "HEAD"]), merged);
    assert!(dir.join("b.txt").exists());
}

/// Runs the palette's entry found by `query`.
fn run_command(session: &mut Session, query: &str) {
    session.press("<C-p>");
    session.press(query);
    session.press("<CR>");
}

/// What is on the clipboard, put into an empty file.
fn copied(session: &mut Session) -> String {
    session.press(":enew<CR>p");
    let text = session.editor().buffer().line(0).to_string();
    session.press(":bd!<CR>");
    text
}

#[test]
fn the_palette_copies_the_names_of_the_file() {
    let (mut session, root) = on_folder("palette-copy", "<Esc>  guide<CR>");
    session.press("Go<Esc>");
    let line = session.editor().cursor().pos.line + 1;
    for (query, expected) in [
        ("copy relative", "docs/guide.md".to_string()),
        ("copy file name", "guide.md".to_string()),
        ("copy path and line", format!("docs/guide.md:{line}")),
        (
            "copy full",
            root.join("docs/guide.md").display().to_string(),
        ),
    ] {
        run_command(&mut session, query);
        assert_eq!(copied(&mut session), expected, "{query}");
    }
    // a file without a name has none to copy
    session.press(":enew<CR><C-p>");
    assert_eq!(palette_item(&session, "Copy full path"), None);
}

#[test]
fn the_palette_shows_renames_and_deletes_the_file_of_the_tab() {
    let (mut session, root) = on_folder("palette-file", "<Esc>  guide<CR>");
    run_command(&mut session, "reveal");
    assert_eq!(session.input_mode(), Mode::ProjectTree);
    let selected = session.project().unwrap().selected_entry().unwrap();
    assert_eq!(selected.path, root.join("docs/guide.md"));

    // unsaved text goes along with a new name
    session.press("<Esc>  notes<CR>ix<Esc>");
    run_command(&mut session, "rename this");
    session.press("<C-u>other.txt<CR>");
    assert!(session.popup().is_none());
    assert!(!root.join("notes.txt").exists());
    assert_eq!(
        session.editor().buffer().path(),
        Some(&*root.join("other.txt"))
    );
    assert!(session.editor().buffer().is_dirty());
    assert_eq!(session.input_mode(), Mode::Normal);

    run_command(&mut session, "delete this");
    assert!(root.join("other.txt").exists(), "asked first");
    session.press("<CR>");
    assert!(!root.join("other.txt").exists());
    assert_ne!(
        session.editor().buffer().path(),
        Some(&*root.join("other.txt"))
    );
}

#[test]
fn the_palette_edits_the_text_and_the_selection() {
    let dir = crate::testing::TempDir::new("palette-edit");
    let file = dir.join("a.rs");
    std::fs::write(&file, "a;  \nb;\n  \nc;\t\n").unwrap();
    let mut session = on_repository(&dir, Buffer::open(&file).unwrap());
    let text = |session: &Session| session.editor().buffer().text();
    session.press("<Esc>j");
    run_command(&mut session, "trim");
    assert_eq!(text(&session), "a;\nb;\n\nc;");
    assert_eq!(session.editor().cursor().pos.line, 1);
    assert_eq!(session.editor().status(), Some("Trimmed 3 lines"));
    run_command(&mut session, "trim");
    assert_eq!(session.editor().status(), Some("No trailing spaces"));
    // one change
    run_command(&mut session, "undo edit");
    assert_eq!(text(&session), "a;  \nb;\n  \nc;\t");
    run_command(&mut session, "redo");
    assert_eq!(text(&session), "a;\nb;\n\nc;");

    session.press("gg");
    run_command(&mut session, "toggle comment");
    assert_eq!(text(&session), "// a;\nb;\n\nc;");
    session.press("Vj");
    run_command(&mut session, "toggle comment");
    assert_eq!(text(&session), "// // a;\n// b;\n\nc;");
    assert_eq!(session.editor().mode(), Mode::Normal);
}

#[test]
fn the_palette_saves_and_closes_a_tab_and_drops_one_only_when_told() {
    let (mut session, root) = on_folder("palette-close", "<Esc>  guide<CR>  notes<CR>");
    session.press("ix<Esc>");
    run_command(&mut session, "save and close");
    assert_eq!(
        std::fs::read_to_string(root.join("notes.txt")).unwrap(),
        "xnote\n"
    );
    assert_eq!(session.editor().document().name(), "guide.md");
    session.press("  notes<CR>iy<Esc>");
    run_command(&mut session, "without saving");
    assert!(palette(&session).is_asking);
    session.press("<CR>");
    assert_eq!(
        std::fs::read_to_string(root.join("notes.txt")).unwrap(),
        "xnote\n"
    );
    assert_eq!(session.editor().document().name(), "guide.md");
    // what cannot be saved stays open
    session.press(":enew<CR>iz<Esc>");
    run_command(&mut session, "save and close");
    assert_eq!(session.editor().buffer().text(), "z");
}

#[test]
fn a_language_picked_for_a_file_colours_it_until_it_is_automatic_again() {
    let (mut session, root) = on_folder("palette-language", "<Esc>  notes<CR>");
    let language = |session: &Session| session.editor().language_name();
    assert_eq!(language(&session), None);
    run_command(&mut session, "change language");
    assert!(matches!(session.popup(), Some(Popup::Language(_))));
    // by another name it goes by
    session.press("rs<CR>");
    assert!(session.popup().is_none());
    assert_eq!(language(&session), Some("Rust"));
    session.press("gcc");
    assert_eq!(session.editor().buffer().line(0).to_string(), "// note");
    // it stays when the file is read again, and with a new name
    session.press(":e!<CR>");
    assert_eq!(language(&session), Some("Rust"));
    std::fs::write(root.join("notes.txt"), "changed\n").unwrap();
    session.editor_mut().reload_changed_files();
    assert_eq!(session.editor().buffer().line(0).to_string(), "changed");
    assert_eq!(language(&session), Some("Rust"));
    run_command(&mut session, "rename this");
    session.press("<C-u>b.py<CR>");
    assert_eq!(language(&session), Some("Rust"));
    run_command(&mut session, "change language");
    session.press("automatic<CR>");
    assert_eq!(language(&session), Some("Python"));
    run_command(&mut session, "change language");
    session.press("plain<CR>");
    assert_eq!(language(&session), None);
    // no choice is made by leaving
    run_command(&mut session, "change language");
    session.press("rust<Esc>");
    assert_eq!(language(&session), None);
    assert!(session.popup().is_none());
}

#[test]
fn the_palette_leaves_out_edits_of_a_text_that_is_not_shown() {
    let (mut session, _root) = on_folder("palette-page", "<Esc>  guide<CR><Tab><C-p>");
    assert!(session.editor().is_previewing());
    for name in ["Undo edit", "Toggle comment", "Trim trailing spaces"] {
        assert_eq!(palette_item(&session, name), None, "{name}");
    }
    session.press("<Esc><Tab><C-p>");
    let keys = |name: &str| palette_item(&session, name).unwrap().0;
    assert_eq!(keys("Undo edit"), "u");
    assert_eq!(keys("Toggle comment"), "gcc");
    assert_eq!(keys("Go back"), "Ctrl+O");
}

#[test]
fn leader_sc_runs_an_earlier_command_again() {
    let (mut session, _root) = on_folder("command-history", "<Esc>  notes<CR>");
    session.press(":s/note/a/<CR>u:noh<CR>");
    session.press(" sc");
    let Some(Popup::Commands(picker)) = session.popup() else {
        panic!("the command history is not open");
    };
    let shown: Vec<_> = picker.shown().map(|(command, _)| command).collect();
    assert_eq!(shown, ["noh", "s/note/a/"]);
    session.press("s/<CR>");
    assert!(session.popup().is_none());
    assert_eq!(session.editor().buffer().line(0).to_string(), "a");
    assert_eq!(session.editor().mode(), Mode::Normal);
    // the session's own commands are kept and work too
    session.press(":help<CR><Esc> sc");
    let Some(Popup::Commands(picker)) = session.popup() else {
        panic!("the command history is not open");
    };
    assert_eq!(picker.chosen(), Some("help"));
    session.press("<CR>");
    assert!(matches!(session.popup(), Some(Popup::Help(_))));
}

#[test]
fn tab_in_the_command_history_puts_the_command_on_the_line_to_change_it() {
    let (mut session, _root) = on_folder("command-edit", "<Esc>  notes<CR>");
    session.press(":s/note/a/<CR>u:noh<CR> scnotea<Tab>");
    assert!(session.popup().is_none());
    assert_eq!(session.editor().mode(), Mode::Command);
    assert_eq!(session.editor().command_line(), "s/note/a/");
    assert_eq!(session.editor().buffer().line(0).to_string(), "note");
    session.press("<BS>b/<CR>");
    assert_eq!(session.editor().buffer().line(0).to_string(), "ab");
    // with nothing found, neither key does anything
    session.press(" sczzz<Tab><CR>");
    assert!(matches!(session.popup(), Some(Popup::Commands(_))));
}

#[test]
fn leader_fb_lists_the_open_files() {
    let (mut session, _root) = on_folder("buffers", "<Esc>  guide<CR>  notes<CR>");
    session.press(" fb");
    assert_eq!(listed(&session), ["docs/guide.md", "notes.txt"]);
}

#[test]
fn find_in_files_options_and_closing() {
    let (mut session, _root) = on_folder("find-options", "<Esc>");
    find_then(&mut session, " sgGUIDE", "");
    assert_eq!(text_popup(&session).matches().len(), 0);
    find_then(&mut session, "<C-u>guide<M-c>", "");
    assert!(
        !text_popup(&session).options().match_case,
        "Alt is not a key"
    );
    find_then(&mut session, "<C-t>", "");
    assert!(text_popup(&session).options().match_case);
    assert_eq!(text_popup(&session).matches().len(), 0);
    find_then(&mut session, "<C-t>", "");
    assert_eq!(text_popup(&session).matches().len(), 1);
    find_then(&mut session, "<C-e>", "");
    assert!(text_popup(&session).options().whole_words);
    find_then(&mut session, "<C-g>", "");
    assert!(text_popup(&session).options().regex);

    find_then(&mut session, "", "<Esc>");
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Editor);
}

#[test]
fn find_in_files_typing_goes_to_the_query_not_the_text() {
    let (mut session, _root) = on_folder("find-typing", "jl");
    find_then(&mut session, " /xyz<BS>", "");
    assert_eq!(text_popup(&session).query(), "xy");
    assert_eq!(session.editor().buffer().line(0).to_string(), "note");
}

#[test]
fn replace_all_changes_open_tabs_and_files_on_disk() {
    let (mut session, root) = on_folder("replace-all", "jl");
    // notes.txt is open in a tab; docs/guide.md is only on disk
    std::fs::write(root.join("docs/guide.md"), "note one\nnote two\n").unwrap();
    find_then(&mut session, " srnote<Tab>memo", "<C-a>");
    // it asks first; another key takes the question back
    let is_asking = |session: &Session| text_popup(session).is_confirming;
    assert!(is_asking(&session));
    session.press("n");
    assert!(!is_asking(&session));
    assert_eq!(text_popup(&session).replacement(), Some("memo"));
    assert_eq!(text_popup(&session).matches().len(), 3);
    session.press("<C-a><CR>");
    session.wait_for_background();
    assert_eq!(
        std::fs::read_to_string(root.join("docs/guide.md")).unwrap(),
        "memo one\nmemo two\n"
    );
    let editor = session.editor();
    assert_eq!(editor.buffer().line(0).to_string(), "memo");
    assert!(editor.buffer().is_dirty());
    assert_eq!(editor.status(), Some("Replaced 3 occurrences in 2 files"));
    assert!(text_popup(&session).matches().is_empty());

    // the open tab's change is one undo step
    find_then(&mut session, "<Esc>u", "");
    assert_eq!(session.editor().buffer().line(0).to_string(), "note");
}

#[test]
fn replace_all_reaches_every_line_of_an_unsaved_tab() {
    let (mut session, root) = on_folder("replace-unsaved", "");
    std::fs::write(root.join("notes.txt"), "one\nnote\nx\na note\n").unwrap();
    session.press("Gl");
    // unsaved edits, one of them a line the disk does not have
    find_then(&mut session, "ggOnote<Esc> srnote<Tab>memo", "");
    let lines: Vec<_> = text_popup(&session)
        .matches()
        .iter()
        .map(|found| (found.line, found.start))
        .collect();
    assert_eq!(lines, [(0, 0), (2, 0), (4, 2)]);
    assert_eq!(
        text_popup(&session).preview().unwrap().buffer.line_count(),
        5,
        "the preview shows the unsaved text"
    );
    session.press("<C-a><CR>");
    let editor = session.editor();
    assert_eq!(editor.buffer().text(), "memo\none\nmemo\nx\na memo");
    assert_eq!(editor.status(), Some("Replaced 3 occurrences in 1 file"));
}

#[test]
fn replace_reaches_lines_added_to_an_open_file_outside() {
    let (mut session, root) = on_folder("replace-stale", "Gl");
    let text = format!("{}note\n", "x\n".repeat(50));
    std::fs::write(root.join("notes.txt"), text).unwrap();
    find_then(&mut session, " srnote<Tab>memo", "<C-r>");
    let editor = session.editor();
    assert_eq!(editor.buffer().line(50).to_string(), "memo");
    assert_eq!(editor.status(), Some("Replaced 1 occurrence in 1 file"));
}

#[test]
fn a_match_that_went_since_the_search_is_not_counted_as_replaced() {
    let (mut session, root) = on_folder("replace-gone", "");
    std::fs::write(root.join("notes.txt"), "x\nx\nnote\n").unwrap();
    session.press("Gl");
    find_then(&mut session, " srnote<Tab>memo", "");
    std::fs::write(root.join("notes.txt"), "x\n").unwrap();
    session.press("<C-r>");
    assert_eq!(session.editor().buffer().text(), "x");
    assert_eq!(
        session.editor().status(),
        Some("Replaced 0 occurrences in 0 files")
    );
}

#[test]
fn replace_all_in_a_line_with_more_matches_than_are_listed_replaces_the_listed_ones() {
    let (mut session, root) = on_folder("replace-many", "<Esc>");
    std::fs::write(root.join("docs/guide.md"), "a ".repeat(1500)).unwrap();
    find_then(&mut session, " sra<Tab>b", "");
    assert_eq!(text_popup(&session).matches().len(), 1000);
    session.press("<C-a><CR>");
    session.wait_for_background();
    assert_eq!(
        std::fs::read_to_string(root.join("docs/guide.md")).unwrap(),
        "b ".repeat(1000) + &"a ".repeat(500)
    );
    assert_eq!(
        session.editor().status(),
        Some("Replaced 1000 occurrences in 1 file")
    );
    assert_eq!(text_popup(&session).matches().len(), 500);
}

#[test]
fn replace_changes_only_the_selected_match() {
    let (mut session, root) = on_folder("replace-one", "<Esc>");
    std::fs::write(root.join("notes.txt"), "a a a\n").unwrap();
    find_then(&mut session, " sra<Tab>b", "<C-n><C-r>");
    session.wait_for_background();
    assert_eq!(
        std::fs::read_to_string(root.join("notes.txt")).unwrap(),
        "a b a\n"
    );
    assert_eq!(text_popup(&session).matches().len(), 2);
}

#[test]
fn enter_before_search_everywhere_has_its_files_opens_the_match_once_listed() {
    let (mut session, _root) = on_folder("everywhere-early", "<Esc>");
    let is_listing = |session: &Session| match session.popup() {
        Some(Popup::Everywhere(everywhere)) => everywhere.files.is_listing(),
        _ => panic!("Search Everywhere is not open"),
    };
    // open at once, and typing does not wait for the files
    session.press("  gui");
    assert!(is_listing(&session));
    assert!(session.is_busy(), "the list is asked for often");
    session.press("de<CR>");
    assert!(session.popup().is_none());
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));

    // the list comes in by itself, keeping what was typed, and an arrow means its files
    session.press("  t");
    session.wait_for_background();
    assert!(!is_listing(&session));
    assert_eq!(listed(&session), ["notes.txt"]);
    session.press("<Esc>  <C-n><CR>");
    assert_eq!(open_file(&session).as_deref(), Some("notes.txt"));
}

#[test]
fn files_listed_late_stay_out_of_another_popup() {
    let (mut session, root) = on_folder("everywhere-late", "<Esc>");
    let listed = |session: &Session| match session.popup() {
        Some(Popup::Everywhere(everywhere)) => everywhere.files.file_count(),
        _ => panic!("no list of files"),
    };
    // closed while its files are listed, and a list of other files opened
    let (notes, guide) = (root.join("notes.txt"), root.join("docs/guide.md"));
    session.press(&format!(
        "  <Esc>:e {}<CR>:e {}<CR> fr",
        notes.display(),
        guide.display()
    ));
    session.wait_for_background();
    std::thread::sleep(std::time::Duration::from_millis(50));
    session.tick();
    assert_eq!(listed(&session), 1, "only the recent file");
    // a search closed while listing has its files when it is back
    session.press("<Esc>  <Esc>");
    std::thread::sleep(std::time::Duration::from_millis(50));
    session.tick();
    session.press(" sR");
    session.wait_for_background();
    assert_eq!(listed(&session), 2);
}

#[test]
fn search_everywheres_text_tab_finds_and_opens_lines() {
    let (mut session, _root) = on_folder("everywhere-text", "<Esc>");
    find_then(&mut session, "  guide<Tab>", "");
    let Some(Popup::Everywhere(everywhere)) = session.popup() else {
        panic!("Search Everywhere is not open");
    };
    assert_eq!(everywhere.tab, crate::popup::EverywhereTab::Text);
    assert_eq!(everywhere.text.query(), "guide");
    assert_eq!(everywhere.text.matches().len(), 1);

    find_then(&mut session, "", "<CR>");
    assert_eq!(open_file(&session).as_deref(), Some("guide.md"));
    assert_eq!(session.editor().cursor().pos, Position::new(0, 2));

    // and back to Files with the query kept
    find_then(&mut session, "  guide<Tab><Tab>", "");
    assert_eq!(files_popup(&session).query(), "guide");
}

fn help_popup(session: &Session) -> &Help {
    match session.popup() {
        Some(Popup::Help(help)) => help,
        _ => panic!("the help is not open"),
    }
}

#[test]
fn help_opens_from_the_command_line_and_keys() {
    for keys in [":help<CR>", ":h<CR>", "<F1>", " sk"] {
        let mut session = Session::new(Editor::for_test(Buffer::from_text("text")));
        for key in crate::testing::keys(keys) {
            session.handle_key(key);
        }
        assert_eq!(session.focus(), Focus::Popup, "{keys}");
        assert_eq!(session.editor().mode(), Mode::Normal, "{keys}");
        assert!(help_popup(&session).rows().len() > 100, "{keys}");
    }
    let (session, _root) = on_folder("help", "<F1>");
    assert!(matches!(session.popup(), Some(Popup::Help(_))));
}

#[test]
fn help_opens_at_the_section_about_where_it_was_asked_from() {
    let section = |session: &Session| {
        let help = help_popup(session);
        help.sections()[help.current_section()].title
    };
    let (session, _root) = on_folder("help-tree", "<F1>");
    assert_eq!(section(&session), "Project tool window");
    let (session, _root) = on_folder("help-editor", "<Esc><F1>");
    assert_eq!(section(&session), "Start here");
    let (mut session, _root) = on_folder("help-tab", "<Esc><F1>");
    session.press("<Tab>");
    assert_eq!(section(&session), "How vim commands work");
}

#[test]
fn typing_in_the_help_filters_it_and_esc_goes_back() {
    let (mut session, _root) = on_folder("help-filter", "<F1>undo");
    assert_eq!(help_popup(&session).typed(), "undo");
    assert!(help_popup(&session).rows().len() < 20);
    session.press("<Esc>");
    assert!(session.popup().is_none());
    assert_eq!(session.focus(), Focus::Project);
}

#[test]
fn quitting_works_from_the_tree() {
    let (session, _root) = on_folder("quit", ":q<CR>");
    assert!(session.editor().should_quit());
}

#[test]
fn dot_repeats_the_last_change() {
    assert_normal(&[
        ("|a b c d", "dw.", "|c d"),
        ("|abcd", "x..", "|d"),
        ("|a\nb\nc", "dd.", "|c"),
        ("|foo bar", "ciwX<Esc>w.", "X |X"),
        ("|a\nb", "Ax<Esc>j.", "ax\nb|x"),
        ("|a\nb", ">>j.", "  a\n|  b"),
        ("|a\nb", "ox<Esc>.", "a\nx\n|x\nb"),
        ("|a b c d e f", "d2w.", "|e f"),
        ("|a b c d e f g h", "d2w3.", "|f g h"),
        ("|a b c d e f g h", "2d2w.", "|"),
        ("|a b c", "dwu.", "|b c"),
        ("|abc", ".", "|abc"),
        ("|abcdef", "xl.", "b|def"),
        ("|a\nb\nc\nd", "dd2.", "|d"),
        ("|a b c", "xwyw.", " | c"),
        ("|ab\ncd", "vldj.", "\n|"),
        ("|a1b1c", "df1.", "|c"),
    ]);
}

#[test]
fn counts_are_separated_from_the_keys() {
    let record = |notation: &str, counts: &[bool]| -> Vec<(Key, bool)> {
        keys(notation)
            .into_iter()
            .zip(counts.iter().copied())
            .collect()
    };
    assert_eq!(
        split_counts(&record("2d3w", &[true, false, true, false])),
        Change {
            keys: keys("dw"),
            count: Some(6),
            ..Change::default()
        }
    );
    assert_eq!(
        split_counts(&record("\"a12x", &[false, false, true, true, false])),
        Change {
            keys: keys("\"ax"),
            count: Some(12),
            ..Change::default()
        }
    );
    assert_eq!(
        split_counts(&record("x", &[false])),
        Change {
            keys: keys("x"),
            count: None,
            ..Change::default()
        }
    );
}

fn git_as_test(dir: &std::path::Path, args: &[&str]) {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend(["-c", "commit.gpgsign=false"]);
    all.extend(args);
    git::run(dir, &all).unwrap();
}

#[test]
fn a_rename_through_a_folder_that_is_not_there_never_replaces_a_file() {
    let (_session, root) = on_folder("rename-dots", "");
    let dialog = crate::file_dialog::FileDialog::Rename {
        path: root.join("notes.txt"),
        text: "missing/../docs/guide.md".to_string(),
        cursor: 0,
    };
    let request = dialog.open().unwrap();
    assert!(request.run().is_err());
    assert_eq!(
        std::fs::read_to_string(root.join("docs/guide.md")).unwrap(),
        "# Guide\n"
    );
    assert!(!root.join("missing").exists());
}

#[test]
fn a_diff_of_text_that_changed_is_shown_again_instead_of_rolled_back() {
    let text: String = (1..=100).map(|n| format!("{n}\n")).collect();
    let dir = crate::testing::git_repository("stale-diff", &[("a.txt", &text)]);
    let path = dir.join("a.txt");
    std::fs::write(&path, text.replace("90\n", "ninety\n")).unwrap();
    let mut session = on_repository(&dir, Buffer::open(&path).unwrap());
    session.press("<Esc> gd]c");
    std::fs::write(&path, "one line\n").unwrap();
    session.editor_mut().reload_changed_files();
    session.press(">>");
    assert_eq!(session.editor().buffer().text(), "one line");
    assert!(session.editor().status().unwrap().contains("changed"));
}

#[test]
fn a_link_is_compared_by_where_it_points_and_not_rolled_back_by_line() {
    let dir = crate::testing::git_repository("link-diff", &[("a.txt", "a\n")]);
    let outside = crate::testing::TempDir::new("link-diff-outside");
    let target = outside.join("precious.txt");
    std::fs::write(&target, "precious\n").unwrap();
    let link = dir.join("link");
    std::os::unix::fs::symlink("a.txt", &link).unwrap();
    git::run(&dir, &["add", "link"]).unwrap();
    git_as_test(&dir, &["commit", "-qm", "link"]);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press(" gc");
    let panel = session.commit_panel().unwrap();
    let lines = panel.preview().unwrap().lines.as_ref().unwrap();
    assert!(lines.iter().any(|line| line.text.contains("precious.txt")));
    session.press("<CR>]c>>");
    session.press("<CR>");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "precious\n");
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
}

#[test]
fn closing_the_commit_dialog_after_a_question_in_it_goes_back_to_the_editor() {
    let dir = crate::testing::git_repository("commit-focus", &[("a.txt", "a\n")]);
    std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gcd<Esc><Esc>");
    assert!(session.commit_panel().is_none());
    assert_eq!(session.input_mode(), Mode::Normal);
}

#[test]
fn a_branch_is_not_switched_while_git_is_busy() {
    let dir = crate::testing::git_repository("busy-checkout", &[("a.txt", "a\n")]);
    git::branch::new_branch(&dir, "other", "main").unwrap();
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.remote = Some(git::remote::Task::spawn("Update Project", |_| {
        std::thread::sleep(Duration::from_millis(300));
        git::remote::Outcome::Done("done".to_string())
    }));
    session.press("<Esc> gbother<CR>");
    assert_eq!(
        session.editor().status(),
        Some("Update Project is still running")
    );
    let branch = git::run(&dir, &["branch", "--show-current"]).unwrap();
    assert_eq!(String::from_utf8_lossy(&branch).trim(), "main");
}

/// A repository in the middle of a merge that changed `a.txt` on both sides.
fn in_a_merge(name: &str) -> crate::testing::TempDir {
    let dir = crate::testing::git_repository(name, &[("a.txt", "a\nb\nc\n")]);
    git::branch::new_branch(&dir, "other", "main").unwrap();
    std::fs::write(dir.join("a.txt"), "a\nTHEIRS\nc\n").unwrap();
    git_as_test(&dir, &["commit", "-qam", "theirs"]);
    git::run(&dir, &["checkout", "-q", "main"]).unwrap();
    std::fs::write(dir.join("a.txt"), "a\nYOURS\nc\n").unwrap();
    git_as_test(&dir, &["commit", "-qam", "yours"]);
    assert!(git::branch::merge(&dir, "other").is_err());
    dir
}

#[test]
fn a_merge_resolved_with_yours_only_is_committed() {
    let dir = in_a_merge("merge-yours");
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gmy");
    assert!(
        session.commit_panel().is_some(),
        "the merge is to be committed"
    );
    session.press("c");
    session.wait_for_background();
    assert_eq!(git::merge::operation(&dir), git::merge::Operation::Other);
}

#[test]
fn a_macro_played_a_huge_number_of_times_comes_to_an_end() {
    let mut session = Session::new(Editor::for_test(Buffer::from_text("a")));
    session.press("qarbrcq9999999999@a");
    assert!(
        session
            .editor()
            .status()
            .unwrap()
            .contains("a million keys")
    );
}

#[test]
fn a_replaced_match_is_gone_from_its_preview() {
    let (mut session, root) = on_folder("replace-preview", "");
    session.press(" srnote<Tab>memo");
    session.wait_for_background();
    let shown = |session: &Session| {
        let Some(Popup::Replace(find)) = session.popup() else {
            panic!("Replace in Files");
        };
        find.preview().map(|preview| preview.buffer.text())
    };
    assert_eq!(shown(&session).as_deref(), Some("note"));
    let Some(Popup::Replace(find)) = &mut session.popup else {
        panic!("Replace in Files");
    };
    find.set_open_texts([(root.join("notes.txt"), "another note".to_string())].into());
    find.refresh();
    session.wait_for_background();
    assert_eq!(shown(&session).as_deref(), Some("another note"));
}

#[test]
fn a_paste_answers_no_question() {
    // `:s///c` asks
    let pasted = after_paste("|foo bar\nb", ":%s/b.*/X/gc<CR>", "X\nY", "yq");
    assert_eq!(pasted.0, "|foo X\nb");
    // jump labels show
    let pasted = after_paste("|foo bar foo", "sfo", "new", "<Esc>");
    assert_eq!(pasted.0, "|foo bar foo");
}

#[test]
fn a_macro_that_plays_itself_first_comes_to_an_end() {
    // each round puts a million keys before those of the last one
    let mut session = Session::new(Editor::for_test(Buffer::from_text("999999999@a")));
    session.press("\"ayy@a");
    assert!(session.editor().status().unwrap().contains("macro stopped"));
    // the usual way, at the end, goes on to the last line
    let mut session = Session::new(Editor::for_test(Buffer::from_text(&"a\n".repeat(3000))));
    session.press("qaqqaxj@aq@a");
    assert_eq!(session.editor().buffer().text().trim_end_matches('\n'), "");
}

#[test]
fn rolling_back_a_link_leaves_the_file_it_points_to() {
    let dir = crate::testing::git_repository("roll-back-link", &[("b.txt", "b\n")]);
    let (link, target) = (dir.join("link"), dir.join("a.txt"));
    std::os::unix::fs::symlink("b.txt", &link).unwrap();
    git::run(&dir, &["add", "link"]).unwrap();
    git_as_test(&dir, &["commit", "-qm", "link"]);
    std::fs::write(&target, "a\n").unwrap();
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("a.txt", &link).unwrap();
    let mut session = on_repository(&dir, Buffer::open(&target).unwrap());
    session.press("<Esc>Ax<Esc> gcd<CR>");
    assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("b.txt"));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "a\n");
    assert!(session.editor().buffer().is_dirty());
}

/// Has `session` seem to update from a remote for a while.
fn keep_busy(session: &mut Session) {
    session.remote = Some(git::remote::Task::spawn("Update Project", |_| {
        std::thread::sleep(Duration::from_millis(1500));
        git::remote::Outcome::Done("done".to_string())
    }));
}

#[test]
fn no_file_changes_under_a_running_git() {
    let busy = Some("Update Project is still running");
    let dir = crate::testing::git_repository("busy-lines", &[("f.txt", "1\n2\n3\n")]);
    std::fs::write(dir.join("f.txt"), "ONE\n2\n3\n").unwrap();
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gc<CR>]c");
    keep_busy(&mut session);
    session.press(">>");
    assert_eq!(session.editor().status(), busy);
    let text = std::fs::read_to_string(dir.join("f.txt")).unwrap();
    assert_eq!(text, "ONE\n2\n3\n");

    let dir = in_a_merge("busy-merge");
    let marked = std::fs::read_to_string(dir.join("a.txt")).unwrap();
    for keys in ["<Esc> gmmy<C-s>", "<Esc> gmaa"] {
        let mut session = on_repository(&dir, Buffer::default());
        let (before, last) = match keys.strip_suffix("<C-s>") {
            Some(before) => (before, "<C-s>"),
            None => keys.split_at(keys.len() - 1),
        };
        session.press(before);
        keep_busy(&mut session);
        session.press(last);
        assert_eq!(session.editor().status(), busy, "{keys}");
        let text = std::fs::read_to_string(dir.join("a.txt")).unwrap();
        assert_eq!(text, marked, "{keys}");
    }
}

#[test]
fn a_merge_window_of_another_conflict_is_not_saved() {
    let dir = in_a_merge("merge-replaced");
    let mut session = on_repository(&dir, Buffer::default());
    session.press("<Esc> gmmy");
    // elsewhere that merge is undone, and another one stops at the same file
    git::run(&dir, &["merge", "--abort"]).unwrap();
    std::fs::write(dir.join("a.txt"), "a\nNEWER\nc\n").unwrap();
    git_as_test(&dir, &["commit", "-qam", "newer"]);
    assert!(git::branch::merge(&dir, "other").is_err());
    session.press("<C-s>");
    let text = std::fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(text.contains("NEWER"), "{text}");
    assert_eq!(git::conflicted_files(&dir), [dir.join("a.txt")]);
}

#[test]
fn the_projects_folder_is_known_while_its_tree_is_hidden() {
    let (mut session, root) = on_folder("hidden-tree", "");
    session.is_project_shown = false;
    assert_eq!(session.project_folder(), Some(root.path()));
}
