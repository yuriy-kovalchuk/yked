//! Settings: a global file in yked's home (`~/.yked/settings`, or
//! `$YKED_HOME`), and one per project (`<root>/.yked/settings`). A project's key wins; a
//! key left out keeps the global value; a key in neither keeps yked's default. The panel
//! edits the project's file, creating it at the first change; without a project open the
//! toggles work but nothing is saved.

use std::path::{Path, PathBuf};

/// The theme used when no file names one: yked's own look.
pub const DEFAULT_THEME: &str = "graphite";

/// The toggles with no file to read them from.
const DEFAULTS: [bool; 5] = [false, false, true, false, false];

/// One setting: a toggle the `<Space>us` panel shows and a key flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    RelativeNumbers,
    Whitespace,
    AutoPairs,
    ShowsHidden,
    ShowsIgnored,
}

impl Setting {
    /// In the order the panel lists them.
    pub const ALL: [Setting; 5] = [
        Setting::RelativeNumbers,
        Setting::Whitespace,
        Setting::AutoPairs,
        Setting::ShowsHidden,
        Setting::ShowsIgnored,
    ];

    /// The name the panel shows.
    pub fn name(self) -> &'static str {
        match self {
            Setting::RelativeNumbers => "Relative line numbers",
            Setting::Whitespace => "Show whitespace",
            Setting::AutoPairs => "Auto-pairs",
            Setting::ShowsHidden => "Show hidden files",
            Setting::ShowsIgnored => "Show ignored files",
        }
    }

    /// The key in the settings files.
    fn key(self) -> &'static str {
        match self {
            Setting::RelativeNumbers => "relative_numbers",
            Setting::Whitespace => "whitespace",
            Setting::AutoPairs => "auto_pairs",
            Setting::ShowsHidden => "shows_hidden",
            Setting::ShowsIgnored => "shows_ignored",
        }
    }

    fn from_key(key: &str) -> Option<Setting> {
        Setting::ALL
            .into_iter()
            .find(|setting| setting.key() == key)
    }
}

/// One file's settings: the keys it holds. A key the file says nothing about is None, and
/// falls back to the layer below.
#[derive(Debug, Default, Clone)]
struct Layer {
    values: [Option<bool>; Setting::ALL.len()],
    theme: Option<String>,
}

impl Layer {
    /// What `text` holds: a comment, a line without `=`, a key yked does not know or a
    /// value that does not fit it is left out, so a hand-edited file only loses its
    /// mistakes.
    fn read(text: &str) -> Self {
        let mut layer = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key.is_empty() || key.starts_with('#') || key.starts_with(';') {
                continue;
            }
            if key == "theme" {
                if !value.is_empty() {
                    layer.theme = Some(value.to_string());
                }
                continue;
            }
            let Some(setting) = Setting::from_key(key) else {
                continue;
            };
            match value {
                "true" => layer.values[setting as usize] = Some(true),
                "false" => layer.values[setting as usize] = Some(false),
                _ => {}
            }
        }
        layer
    }

    /// The file's text: only the keys this layer holds.
    fn write(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for setting in Setting::ALL {
            if let Some(on) = self.values[setting as usize] {
                lines.push(format!("{} = {}", setting.key(), on));
            }
        }
        if let Some(theme) = &self.theme {
            lines.push(format!("theme = {theme}"));
        }
        lines.join("\n") + "\n"
    }
}

/// The settings in force: the global file under the project's, both over the defaults.
#[derive(Debug, Default)]
pub struct Settings {
    global: Layer,
    project: Layer,
    /// Where the project's settings are saved; None keeps changes to this run only.
    store: Option<PathBuf>,
}

impl Settings {
    /// The settings of the project at `root`, under the global file `global` when given;
    /// each read from disk, the defaults where a file says nothing. Nothing is written
    /// until a setting changes.
    pub fn for_root(root: &Path, global: Option<&Path>) -> Self {
        let store = root.join(".yked").join("settings");
        Self {
            global: global.map_or_else(Layer::default, Self::read_file),
            project: Self::read_file(&store),
            store: Some(store),
        }
    }

    /// The global file's settings, with no project open: the toggles work, changes are
    /// kept to this run (there is no project file to keep them in).
    pub fn new(global: Option<&Path>) -> Self {
        Self {
            global: global.map_or_else(Layer::default, Self::read_file),
            project: Layer::default(),
            store: None,
        }
    }

    fn read_file(path: &Path) -> Layer {
        std::fs::read_to_string(path)
            .map(|text| Layer::read(&text))
            .unwrap_or_default()
    }

    /// Whether `setting` is on: the project's key, else the global one, else the default.
    pub fn get(&self, setting: Setting) -> bool {
        let at = setting as usize;
        self.project.values[at]
            .or(self.global.values[at])
            .unwrap_or(DEFAULTS[at])
    }

    /// `setting` takes `on` in the project's file, kept at once.
    pub fn set(&mut self, setting: Setting, on: bool) {
        self.project.values[setting as usize] = Some(on);
        self.save();
    }

    /// The theme in force: the project's, else the global one, else the default.
    pub fn theme(&self) -> &str {
        self.project
            .theme
            .as_deref()
            .or(self.global.theme.as_deref())
            .unwrap_or(DEFAULT_THEME)
    }

    /// The theme takes `name` in the project's file, kept at once.
    pub fn set_theme(&mut self, name: &str) {
        self.project.theme = Some(name.to_string());
        self.save();
    }

    /// Best effort: a settings file that can't be written is only lost when yked quits.
    fn save(&self) {
        let Some(store) = &self.store else {
            return;
        };
        let is_link = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|it| it.is_symlink());
        let folder = store.parent().unwrap_or(store);
        // a cloned project could point them at any of the user's files
        if is_link(folder) || is_link(store) {
            return;
        }
        let _ = std::fs::create_dir_all(folder);
        let _ = std::fs::write(store, self.project.write());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    /// A folder with a global settings file holding `global` and a project file holding
    /// `project` (both may be empty); returns the temp dir, the project root and the
    /// global file.
    fn layers(name: &str, global: &str, project: &str) -> (TempDir, PathBuf, PathBuf) {
        let dir = TempDir::new(name);
        let global_path = dir.path().join("global-settings");
        std::fs::write(&global_path, global).unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(root.join(".yked")).unwrap();
        std::fs::write(root.join(".yked/settings"), project).unwrap();
        (dir, root, global_path)
    }

    #[test]
    fn a_setting_survives_the_next_run() {
        let dir = TempDir::new("settings-keep");
        let root = dir.path();
        let mut settings = Settings::for_root(root, None);
        assert!(!settings.get(Setting::RelativeNumbers));
        settings.set(Setting::RelativeNumbers, true);
        settings.set(Setting::ShowsHidden, true);
        let again = Settings::for_root(root, None);
        assert!(again.get(Setting::RelativeNumbers));
        assert!(again.get(Setting::ShowsHidden));
        // the ones not touched keep their defaults
        assert!(again.get(Setting::AutoPairs));
        assert!(!again.get(Setting::Whitespace));
    }

    #[test]
    fn without_a_file_the_defaults_hold_and_nothing_is_written() {
        let dir = TempDir::new("settings-fresh");
        let settings = Settings::for_root(dir.path(), None);
        assert_eq!(
            Setting::ALL.map(|setting| settings.get(setting)),
            [false, false, true, false, false]
        );
        assert!(!dir.path().join(".yked").exists());
    }

    #[test]
    fn lines_yked_does_not_understand_are_left_out() {
        let dir = TempDir::new("settings-messy");
        std::fs::create_dir_all(dir.path().join(".yked")).unwrap();
        std::fs::write(
            dir.path().join(".yked/settings"),
            "# a note\n\nnot a line\nunknown = true\nwhitespace = maybe\nauto_pairs = false\n",
        )
        .unwrap();
        let settings = Settings::for_root(dir.path(), None);
        assert!(!settings.get(Setting::AutoPairs));
        assert!(!settings.get(Setting::Whitespace));
    }

    #[test]
    fn settings_without_a_project_keep_nothing() {
        let dir = TempDir::new("settings-transient");
        let mut settings = Settings::new(None);
        settings.set(Setting::Whitespace, true);
        assert!(settings.get(Setting::Whitespace));
        assert!(!dir.path().join(".yked").exists());
    }

    #[test]
    fn a_project_key_wins_and_a_key_left_out_keeps_the_global_value() {
        let (_dir, root, global) = layers(
            "settings-layers",
            "whitespace = true\nshows_hidden = true\n",
            "whitespace = false\n",
        );
        let settings = Settings::for_root(&root, Some(&global));
        // the project turns whitespace off over the global on...
        assert!(!settings.get(Setting::Whitespace));
        // ...and a key only the global holds still comes from it
        assert!(settings.get(Setting::ShowsHidden));
        // and one neither holds is the default
        assert!(settings.get(Setting::AutoPairs));
        assert!(!settings.get(Setting::RelativeNumbers));
    }

    #[test]
    fn a_change_is_kept_in_the_project_file_alone() {
        let (_dir, root, global) = layers("settings-only-project", "whitespace = true\n", "");
        let mut settings = Settings::for_root(&root, Some(&global));
        settings.set(Setting::ShowsIgnored, true);
        let kept = std::fs::read_to_string(root.join(".yked/settings")).unwrap();
        // only the key changed in the project lands there; the global file is untouched
        assert_eq!(kept, "shows_ignored = true\n");
        assert_eq!(
            std::fs::read_to_string(&global).unwrap(),
            "whitespace = true\n"
        );
    }

    #[test]
    fn the_theme_comes_from_the_project_over_the_global_over_the_default() {
        let (_dir, root, global) = layers("settings-theme", "theme = dracula\n", "");
        let settings = Settings::for_root(&root, Some(&global));
        assert_eq!(settings.theme(), "dracula");
        let mut settings = settings;
        settings.set_theme("nord");
        assert_eq!(settings.theme(), "nord");
        let kept = std::fs::read_to_string(root.join(".yked/settings")).unwrap();
        assert_eq!(kept, "theme = nord\n");
        // with no file anywhere, yked's own look
        assert_eq!(Settings::new(None).theme(), DEFAULT_THEME);
    }

    #[test]
    fn a_settings_file_that_is_a_link_is_not_written_through() {
        let (dir, root, global) = layers("settings-link", "", "");
        let outside = dir.path().join("outside");
        std::fs::write(&outside, "precious\n").unwrap();
        let store = root.join(".yked/settings");
        std::fs::remove_file(&store).unwrap();
        std::os::unix::fs::symlink(&outside, &store).unwrap();
        let mut settings = Settings::for_root(&root, Some(&global));
        settings.set_theme("dracula");
        assert_eq!(settings.theme(), "dracula");
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "precious\n");
        // nor a folder that is one
        let elsewhere = dir.path().join("elsewhere");
        std::fs::rename(root.join(".yked"), &elsewhere).unwrap();
        std::fs::remove_file(elsewhere.join("settings")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, root.join(".yked")).unwrap();
        settings.set_theme("graphite");
        assert!(!elsewhere.join("settings").exists());
    }
}
