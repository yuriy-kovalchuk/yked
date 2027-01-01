//! Popups: opening, closing and the keys they all take.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::KeyCode;

use super::tree::is_inside;
use super::{Focus, Session, relative_name};
use crate::action::{Action, PopupAction};
use crate::file_dialog::{FileDialog, Request as FileRequest};
use crate::git;
use crate::help::Help;
use crate::input::Key;
use crate::popup::{EverywhereTab, Popup, QueryInput};
use crate::ui::theme;
use crate::vim::Mode;

/// Lines `<C-d>` / `<C-u>` move the Commit dialog's diff, about half of it.
pub(super) const PREVIEW_SCROLL: usize = 10;

impl Session {
    /// `:help`, opened at the section about where it was asked from.
    pub(super) fn open_help(&mut self) {
        let section = match self.focus {
            Focus::Project => "Project tool window",
            Focus::Git => "Git panel",
            Focus::Diff => "Diff viewer",
            Focus::Merge => "Conflicts and merging",
            Focus::Commit => "Commit dialog",
            Focus::Editor if self.editor.is_previewing() => "Markdown preview",
            Focus::Editor | Focus::Popup => "Start here",
        };
        self.open_popup(Popup::Help(Help::open_at(section)));
    }

    /// The key that answers a popup's question (replace everything? abort the merge?): the one
    /// that says yes, or any other to take it back. False when nothing is asked.
    pub(super) fn answer_popup_question(&mut self, key: Key) -> bool {
        if self.merge_view.is_some() {
            return false;
        }
        match &mut self.popup {
            Some(Popup::Replace(find)) if find.is_confirming => {
                find.is_confirming = false;
                if key == Key::plain(KeyCode::Enter) || key == Key::ctrl('a') {
                    self.replace(true);
                }
            }
            Some(Popup::Conflicts(conflicts)) if conflicts.is_aborting => {
                conflicts.is_aborting = false;
                if key == Key::char('a') {
                    self.abort_operation();
                }
            }
            Some(Popup::Palette(palette)) if palette.is_asking => {
                palette.is_asking = false;
                if key == Key::plain(KeyCode::Enter)
                    && let Some(entry) = palette.chosen()
                {
                    self.run_entry(entry);
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn open_popup(&mut self, popup: Popup) {
        self.popup = Some(popup);
        if self.focus != Focus::Popup {
            self.focus_before_popup = self.focus;
        }
        self.focus = Focus::Popup;
    }

    pub(super) fn popup_action(&mut self, action: PopupAction) {
        // a key that picks a file of Search Everywhere needs its files; typing does not
        if let Some(Popup::Everywhere(everywhere)) = &mut self.popup
            && everywhere.tab == EverywhereTab::Files
            && matches!(
                action,
                PopupAction::Open | PopupAction::Down | PopupAction::Up
            )
        {
            everywhere.files.wait();
        }
        if let Some(Popup::File(dialog)) = &self.popup {
            let is_paste = matches!(dialog, FileDialog::Paste { .. });
            match action {
                PopupAction::Open => {
                    // a yes to going out of the project through a link: asked once
                    if let FileDialog::Outside { request, .. } = dialog {
                        let request = request.clone();
                        self.close_popup();
                        self.carry_out_file_request(&request);
                        return;
                    }
                    // a name already taken keeps the dialog open, to type another
                    if let Some(request) = dialog.open()
                        && self.run_file_request(&request)
                    {
                        self.close_popup();
                    }
                    return;
                }
                PopupAction::Close => {
                    self.close_popup();
                    // cancelling ends the paste too: the item is not waiting anymore
                    if is_paste && let Some(tree) = self.project_mut() {
                        tree.set_clipboard(None);
                    }
                    return;
                }
                _ => {}
            }
        }
        if let Some(Popup::Conflicts(conflicts)) = &self.popup {
            match action {
                PopupAction::Open => {
                    if let Some(file) = conflicts.selected_file().map(Path::to_path_buf) {
                        self.open_merge(&file);
                    }
                    return;
                }
                PopupAction::Close => {
                    self.close_popup();
                    return;
                }
                _ => {}
            }
        }
        if let (Some(Popup::Commands(picker)), PopupAction::Open | PopupAction::NextTab) =
            (&self.popup, action)
        {
            let Some(command) = picker.chosen().map(str::to_string) else {
                return;
            };
            self.close_popup();
            // as if typed, so the commands the session runs (`:help`) work too
            self.editor.apply(&Action::SetMode(Mode::Command));
            self.editor.apply(&Action::Paste(command));
            if action == PopupAction::Open {
                self.handle_key(Key::plain(KeyCode::Enter));
            }
            return;
        }
        if let (Some(Popup::Palette(palette)), PopupAction::Open) = (&mut self.popup, action) {
            if let Some(entry) = palette.chosen() {
                if entry.asks.is_some() {
                    palette.is_asking = true;
                } else {
                    self.run_entry(entry);
                }
            }
            return;
        }
        if let (Some(Popup::Settings(panel)), PopupAction::Open) = (&self.popup, action) {
            match panel.selected() {
                Some(setting) => self.toggle_setting(setting),
                // the theme's row opens the picker of every theme
                None => self.open_theme_picker(true),
            }
            return;
        }
        if let (
            Some(Popup::Theme {
                picker,
                is_from_settings,
            }),
            PopupAction::Open,
        ) = (&self.popup, action)
        {
            let is_from_settings = *is_from_settings;
            if let Some(chosen) = picker.chosen() {
                self.settings.set_theme(chosen.name);
                theme::set(chosen);
            }
            self.leave_theme_picker(is_from_settings);
            return;
        }
        if let (Some(Popup::Language(picker)), PopupAction::Open) = (&self.popup, action) {
            if let Some(choice) = picker.chosen() {
                self.close_popup();
                self.editor.set_language(choice);
            }
            return;
        }
        if let (Some(Popup::Blame(_)), PopupAction::Open) = (&self.popup, action) {
            self.open_blamed();
            return;
        }
        if let (
            Some(Popup::Theme {
                is_from_settings, ..
            }),
            PopupAction::Close,
        ) = (&self.popup, action)
        {
            let is_from_settings = *is_from_settings;
            theme::set(self.kept_theme());
            self.leave_theme_picker(is_from_settings);
            return;
        }
        if let Some(Popup::Branches(branches)) = &mut self.popup {
            match action {
                PopupAction::Open => {
                    if let Some(request) = branches.open() {
                        self.run_branch_request(request);
                    }
                    return;
                }
                PopupAction::Close => {
                    if branches.back() {
                        self.close_popup();
                    }
                    return;
                }
                _ => {}
            }
        }
        let Some(popup) = &mut self.popup else {
            return;
        };
        match action {
            PopupAction::Down => popup.move_by(1),
            PopupAction::Up => popup.move_by(-1),
            PopupAction::Backspace => popup.backspace(),
            PopupAction::DeleteWord => popup.delete_word(),
            PopupAction::Clear => popup.clear(),
            PopupAction::MoveCursor { chars } => popup.move_cursor(chars),
            PopupAction::ToggleMatchCase => popup.toggle(|options| options.match_case ^= true),
            PopupAction::ToggleWholeWords => popup.toggle(|options| options.whole_words ^= true),
            PopupAction::ToggleRegex => popup.toggle(|options| options.regex ^= true),
            PopupAction::ToggleDirectory => popup.toggle_directory(),
            PopupAction::NextTab => popup.next_tab_or_field(),
            PopupAction::ReplaceSelected => self.replace(false),
            PopupAction::ReplaceAll => {
                if let Popup::Replace(find) = popup {
                    find.is_confirming = !find.matches().is_empty();
                }
            }
            PopupAction::Close => self.close_popup(),
            PopupAction::Open => {
                let Some((path, at)) = popup.selection() else {
                    return;
                };
                self.close_popup();
                self.editor.open_file(&path);
                if let Some(at) = at {
                    self.editor.go_to(at);
                }
                self.focus = Focus::Editor;
            }
        }
    }

    /// Creates, renames or deletes a file or folder from the Project tool window, when it may:
    /// what it makes must be in the project, and where a linked folder takes it out, a dialog
    /// asks first. Returns whether it was done; if not, the message line or that dialog says
    /// why.
    pub(super) fn run_file_request(&mut self, request: &FileRequest) -> bool {
        if matches!(request, FileRequest::RollBack { .. }) && self.says_busy() {
            return false;
        }
        let root = self.project_root();
        // a typed name can climb out (`../../x`) or be absolute: it must land in the project
        let target = match request {
            FileRequest::Create { path, .. }
            | FileRequest::Rename { to: path, .. }
            | FileRequest::Copy { to: path, .. } => Some(path),
            FileRequest::Delete(_) | FileRequest::RollBack { .. } => None,
        };
        if let Some(target) = target.filter(|target| !is_inside(&root, target)) {
            let name = target.display();
            self.editor
                .show_message(format!("project: {name} is outside the project"));
            return false;
        }
        // the folder may be linked on purpose, but not every name through it is meant to be
        if let Some(real) = request.lands_outside(&root) {
            let request = request.clone();
            self.open_popup(Popup::File(FileDialog::Outside { request, real }));
            return false;
        }
        self.carry_out_file_request(request)
    }

    /// Carries `request` out on disk; open tabs of a moved file follow it, those of a deleted
    /// one close, and an item pasted is not waiting anymore. The tree shows what is new.
    /// Returns whether it worked; if not, the message line says why.
    fn carry_out_file_request(&mut self, request: &FileRequest) -> bool {
        let root = self.project_root();
        // the open files it moves or deletes, found while they are still there
        let affected = match request {
            FileRequest::Rename { from: path, .. } | FileRequest::Delete(path) => {
                self.editor.open_files_under(path)
            }
            FileRequest::Create { .. } | FileRequest::Copy { .. } => Vec::new(),
            FileRequest::RollBack { change, .. } => {
                // git works on files: the file's unsaved edits are saved first, then rolled
                // back too; those of a file that a link points to are not the link's
                let is_link = change
                    .path
                    .symlink_metadata()
                    .is_ok_and(|it| it.is_symlink());
                if !is_link {
                    self.editor.save_file(&change.path, true);
                }
                Vec::new()
            }
        };
        if let Err(error) = request.run() {
            self.editor.show_message(format!("project: {error}"));
            return false;
        }
        let name = |path: &Path| relative_name(&root, path);
        let (message, selected) = match request {
            FileRequest::Create { path, is_folder } => {
                let slash = if *is_folder { "/" } else { "" };
                (format!("Created {}{slash}", name(path)), Some(path))
            }
            FileRequest::Rename { from, to } => {
                for (opened, full) in &affected {
                    let inside = full.strip_prefix(from).unwrap_or(Path::new(""));
                    let moved = if inside.as_os_str().is_empty() {
                        to.clone()
                    } else {
                        to.join(inside)
                    };
                    self.editor.rename_open_file(opened, &moved);
                }
                (format!("Renamed {} to {}", name(from), name(to)), Some(to))
            }
            FileRequest::Copy { from, to } => {
                (format!("Copied {} to {}", name(from), name(to)), Some(to))
            }
            FileRequest::Delete(path) => {
                for (opened, _) in &affected {
                    self.editor.close_open_file(opened);
                }
                (format!("Deleted {}", name(path)), None)
            }
            FileRequest::RollBack { root, change } => {
                self.editor.reload_changed_files();
                if let Ok(status) = git::status(root) {
                    self.commit.update(root, &status);
                }
                self.commit.refresh_preview(root, true);
                self.commit.count_in_background();
                (format!("Rolled back {}", name(&change.path)), None)
            }
        };
        if let Some(tree) = &mut self.project {
            // pasted once: the item is not waiting anymore
            let pasted = match request {
                FileRequest::Rename { from, .. } | FileRequest::Copy { from, .. } => Some(from),
                _ => None,
            };
            if tree.clipboard().map(|(item, _)| item) == pasted.map(PathBuf::as_path) {
                tree.set_clipboard(None);
            }
            // the watcher would catch up too, but the new name is to be selected now
            let _ = tree.reload();
            if let Some(path) = selected {
                tree.reveal(path);
            }
        }
        self.editor.show_message(message);
        true
    }

    pub(super) fn close_popup(&mut self) {
        // Search Everywhere and Replace in Files are kept for `<Space>sR`
        if let Some(popup @ (Popup::Everywhere(_) | Popup::Replace(_))) = self.popup.take() {
            self.last_search = Some(popup);
        }
        self.focus = self.focus_before_popup;
    }
}
