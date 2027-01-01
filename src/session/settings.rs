//! The settings panel and the theme picker.

use super::Session;
use super::tree::toggle_filter;
use crate::action::Action;
use crate::editor::Editor;
use crate::popup::Popup;
use crate::settings::Setting;
use crate::settings_panel::SettingsPanel;
use crate::theme_picker::ThemePicker;
use crate::ui::theme;

impl Session {
    /// While the theme picker shows, the screen is drawn with its selected theme.
    pub(super) fn preview_theme(&self) {
        if let Some(Popup::Theme { picker, .. }) = &self.popup {
            theme::set(picker.chosen().unwrap_or_else(|| self.kept_theme()));
        }
    }

    /// The theme the settings name.
    pub(super) fn kept_theme(&self) -> crate::ui::palettes::Palette {
        theme::named_or_default(self.settings.theme())
    }

    /// An editor view toggle (`<Space>uW`, `<Space>uL`, `<Space>up`): the editor flips it,
    /// the project's settings keep it.
    pub(super) fn toggle_view(
        &mut self,
        action: Action,
        setting: Setting,
        is_on: fn(&Editor) -> bool,
    ) {
        self.editor.apply(&action);
        self.settings.set(setting, is_on(&self.editor));
    }

    /// The tree's `H` / `I` filter, kept in the project's settings.
    pub(super) fn remember_tree_filter(&mut self) {
        let Some(tree) = self.project.as_ref() else {
            return;
        };
        let filter = tree.filter();
        self.settings.set(Setting::ShowsHidden, filter.shows_hidden);
        self.settings
            .set(Setting::ShowsIgnored, filter.shows_ignored);
    }

    /// `<Space>us` / `:settings`: the panel of the project's toggles.
    pub(super) fn open_settings(&mut self) {
        self.open_popup(Popup::Settings(SettingsPanel::new(&self.settings)));
    }

    /// The theme's row's `<CR>`, or the command palette's: every theme as a list to take from.
    pub(super) fn open_theme_picker(&mut self, is_from_settings: bool) {
        self.open_popup(Popup::Theme {
            picker: ThemePicker::new(self.settings.theme()),
            is_from_settings,
        });
    }

    /// Back to where the picker was opened from: the settings panel, or what is behind it.
    pub(super) fn leave_theme_picker(&mut self, is_from_settings: bool) {
        if is_from_settings {
            self.open_settings();
        } else {
            self.close_popup();
        }
    }

    /// Flips one setting from the panel: the editor or the tree takes it, the project keeps it.
    pub(super) fn toggle_setting(&mut self, setting: Setting) {
        match setting {
            Setting::RelativeNumbers => self.toggle_view(
                Action::ToggleRelativeNumbers,
                setting,
                Editor::relative_numbers,
            ),
            Setting::Whitespace => {
                self.toggle_view(Action::ToggleWhitespace, setting, Editor::shows_whitespace)
            }
            Setting::AutoPairs => {
                self.toggle_view(Action::ToggleAutoPairs, setting, Editor::auto_pairs)
            }
            Setting::ShowsHidden | Setting::ShowsIgnored => {
                let is_hidden = setting == Setting::ShowsHidden;
                if let Some(tree) = self.project.as_mut() {
                    let message = toggle_filter(tree, is_hidden);
                    self.editor.show_message(message);
                }
                self.remember_tree_filter();
            }
        }
        if let Some(Popup::Settings(panel)) = &mut self.popup {
            panel.refresh(&self.settings);
        }
    }
}
