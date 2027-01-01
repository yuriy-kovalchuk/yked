//! The command palette: what its entries need, show and do.

use std::path::PathBuf;

use super::blame::BlameFor;
use super::tree::is_inside;
use super::{Focus, Session, relative_name};
use crate::action::Action;
use crate::branches::{Branches, Request};
use crate::file_dialog::FileDialog;
use crate::git;
use crate::input::Key;
use crate::language_picker::LanguagePicker;
use crate::palette::{self, Needs, Palette, PathPart, Run, Toggle};
use crate::popup::Popup;
use crate::vim::ex::ExCommand;
use crate::vim::{Mode, Operator};

impl Session {
    /// `Ctrl+P` / `<Space>sC`: the command palette, with what can run now.
    pub(super) fn open_palette(&mut self) {
        let keymap = self.dispatcher.keymap();
        let items = palette::ENTRIES
            .iter()
            .filter(|entry| self.has(entry.needs))
            .map(|entry| {
                let action = entry.action();
                let keys = action.and_then(|action| keymap.keys_for(Mode::Normal, &action));
                palette::Item {
                    entry,
                    keys: keys.map_or(entry.elsewhere.to_string(), Key::sequence_notation),
                    is_on: self.entry_state(entry),
                }
            })
            .collect();
        let palette = Palette::new(items, self.palette_history.entries());
        self.open_popup(Popup::Palette(palette));
    }

    pub(super) fn has(&self, needs: Needs) -> bool {
        let has_file = self.editor.buffer().path().is_some();
        match needs {
            Needs::Nothing => true,
            Needs::Project => self.project.is_some(),
            Needs::File => has_file,
            Needs::FileInProject => self.file_of_tab().is_some_and(|path| {
                path.symlink_metadata().is_ok() && is_inside(&self.project_root(), &path)
            }),
            Needs::Text => self.editor.preview_state() != Some(true),
            Needs::Preview => self.editor.preview_state().is_some(),
            Needs::Repository => self.git_root().is_some(),
            Needs::FileInRepository => has_file && self.git_root().is_some(),
            Needs::TextInRepository => self.has(Needs::Text) && self.has(Needs::FileInRepository),
            Needs::Search => self.last_search.is_some(),
        }
    }

    /// Whether a toggle of the palette is on; none for the other entries.
    fn entry_state(&self, entry: &palette::Entry) -> Option<bool> {
        let Run::Flip(toggle) = entry.run else {
            return None;
        };
        Some(match toggle {
            Toggle::Setting(setting) => self.settings.get(setting),
            Toggle::Tree => self.is_project_shown,
            Toggle::Preview => self.editor.preview_state() == Some(true),
            Toggle::Blame => self.editor.buffer().path().is_some_and(|path| {
                let mut reads = self.annotations.reads.iter();
                self.annotations.files.contains_key(path)
                    || reads
                        .any(|read| read.path == path && matches!(read.purpose, BlameFor::Column))
            }),
        })
    }

    /// Runs an entry of the palette. A toggle leaves it open, to flip another.
    pub(super) fn run_entry(&mut self, entry: &'static palette::Entry) {
        // `.` never repeats what was picked in a list
        self.repeat.is_allowed = false;
        self.palette_history.add(entry.name);
        if let Run::Flip(toggle) = entry.run {
            self.flip(toggle);
            if let Some(Popup::Palette(mut palette)) = self.popup.take() {
                palette.set_states(|entry| self.entry_state(entry));
                self.popup = Some(Popup::Palette(palette));
            }
            return;
        }
        self.close_popup();
        // these work on the selection
        let takes_selection = matches!(
            entry.run,
            Run::Do(Action::SearchWordInFiles) | Run::ToggleComment
        );
        if self.editor.mode() != Mode::Normal && !takes_selection {
            self.editor.apply(&Action::SetMode(Mode::Normal));
        }
        match &entry.run {
            Run::Do(action) => {
                // what changes the tabs or windows goes on there, also from the tree
                if matches!(
                    action,
                    Action::Command(_)
                        | Action::CloseOtherTabs
                        | Action::SplitWindow { .. }
                        | Action::OnlyWindow
                        | Action::EqualizeWindows
                        | Action::CloseWindow
                        | Action::MaximizeWindow { .. }
                        | Action::ExchangeWindow
                        | Action::AlternateFile
                        | Action::Fold(_)
                        | Action::Undo
                        | Action::Redo
                        | Action::TrimTrailingSpaces
                        | Action::JumpBack
                        | Action::JumpForward
                        | Action::ChangeListJump { .. }
                        | Action::NextHunk { .. }
                ) {
                    self.focus = Focus::Editor;
                }
                self.perform(action.clone());
            }
            Run::NewBranch => self.open_branches_as(|mut branches| {
                branches.opened_over_a_list();
                let current = branches.current().to_string();
                branches.name_branch(&current);
                branches
            }),
            Run::Merge => self.open_branches_as(Branches::for_merge),
            Run::Rebase => self.open_branches_as(Branches::for_rebase),
            Run::UndoCommit => {
                let Some(root) = self.git_root() else {
                    return;
                };
                match git::head(root) {
                    Ok(hash) => self.run_branch_request(Request::UndoCommit { hash }),
                    Err(error) => self.editor.show_message(format!("Undo: {error}")),
                }
            }
            Run::ChooseTheme => self.open_theme_picker(false),
            Run::ChooseLanguage => {
                let picker = LanguagePicker::new(self.editor.language_choice());
                self.open_popup(Popup::Language(picker));
            }
            Run::Copy(part) => self.copy_path(*part),
            Run::RevealFile => self.reveal_file(),
            Run::RenameFile => {
                if let Some(path) = self.file_of_tab() {
                    self.open_popup(Popup::File(FileDialog::rename(&path)));
                }
            }
            Run::DeleteFile => {
                if let Some(path) = self.file_of_tab() {
                    let dialog = FileDialog::delete(&path, &self.project_root());
                    self.open_popup(Popup::File(dialog));
                }
            }
            Run::SaveAndClose => {
                self.focus = Focus::Editor;
                self.perform(Action::Save);
                // what could not be saved stays, and the message says why
                if !self.editor.buffer().is_dirty() {
                    self.perform(Action::Command(ExCommand::CloseTab { force: false }));
                }
            }
            Run::ToggleComment => {
                self.focus = Focus::Editor;
                let (operator, register) = (Operator::Comment, None);
                self.perform(if self.editor.mode().is_visual() {
                    Action::OperateSelection {
                        operator,
                        register,
                        linewise: false,
                    }
                } else {
                    Action::OperateLines {
                        operator,
                        count: None,
                        register,
                    }
                });
            }
            Run::Flip(_) => unreachable!("flipped above"),
        }
    }

    /// The full path of the tab's file, as the tree has it: a link stays one.
    fn file_of_tab(&self) -> Option<PathBuf> {
        let path = std::path::absolute(self.editor.buffer().path()?).ok()?;
        let folder = path.parent()?;
        let folder = folder
            .canonicalize()
            .unwrap_or_else(|_| folder.to_path_buf());
        Some(folder.join(path.file_name()?))
    }

    fn copy_path(&mut self, part: PathPart) {
        let Some(path) = self.file_of_tab() else {
            return;
        };
        let relative = relative_name(&self.project_root(), &path);
        let text = match part {
            PathPart::Full => path.display().to_string(),
            PathPart::Relative => relative,
            PathPart::Name => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            PathPart::WithLine => format!("{relative}:{}", self.editor.cursor().pos.line + 1),
        };
        let what = text.clone();
        self.editor.copy(text, &what);
    }

    /// The tab's file selected in the Project tool window, which gets the keys.
    fn reveal_file(&mut self) {
        let Some(path) = self.file_of_tab() else {
            return;
        };
        self.is_commit_shown = false;
        self.show_project();
        let is_there = self.project_mut().is_some_and(|tree| tree.reveal(&path));
        if !is_there {
            let name = relative_name(&self.project_root(), &path);
            self.editor.show_message(format!(
                "{name} is not in the tree: hidden and ignored files are left out (H, I)"
            ));
        }
    }

    /// Flips a toggle of the palette, which stays open and keeps the keys.
    fn flip(&mut self, toggle: Toggle) {
        match toggle {
            Toggle::Setting(setting) => self.toggle_setting(setting),
            Toggle::Tree if self.is_project_shown => {
                self.is_project_shown = false;
                if self.focus_before_popup == Focus::Project {
                    self.focus_before_popup = Focus::Editor;
                }
            }
            Toggle::Tree => {
                self.show_project();
                self.focus = Focus::Popup;
            }
            Toggle::Preview => self.perform(Action::TogglePreview),
            Toggle::Blame => self.perform(Action::Blame {
                is_whole_file: true,
            }),
        }
    }
}
