//! The command palette: what its entries need, show and do.

use super::blame::BlameFor;
use super::{Focus, Session};
use crate::action::Action;
use crate::branches::{Branches, Request};
use crate::git;
use crate::input::Key;
use crate::palette::{self, Needs, Palette, Run, Toggle};
use crate::popup::Popup;
use crate::theme_picker::ThemePicker;
use crate::vim::Mode;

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
            Needs::Preview => self.editor.preview_state().is_some(),
            Needs::Repository => self.git_root().is_some(),
            Needs::FileInRepository => has_file && self.git_root().is_some(),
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
        // the selection is what this one searches for
        let takes_selection = matches!(entry.run, Run::Do(Action::SearchWordInFiles));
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
                        | Action::Fold(_)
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
            Run::ChooseTheme => {
                let mut picker = ThemePicker::new(self.settings.theme());
                picker.is_from_settings = false;
                self.open_popup(Popup::Theme(picker));
            }
            Run::Flip(_) => unreachable!("flipped above"),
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
