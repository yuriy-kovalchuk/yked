//! The popups over everything: Search Everywhere (with its Files and Text tabs) and
//! Find / Replace in Files. They share their keys; this is where those keys reach the right list.

use std::path::{Path, PathBuf};

use crate::blame_card::BlameCard;
use crate::branches::Branches;
use crate::command_picker::CommandPicker;
use crate::conflicts::Conflicts;
use crate::file_dialog::FileDialog;
use crate::find_in_files::{FindInFiles, Options};
use crate::help::Help;
use crate::language_picker::LanguagePicker;
use crate::palette::Palette;
use crate::project::FileFilter;
use crate::search::FileSearch;
use crate::settings_panel::SettingsPanel;
use crate::text::Position;
use crate::theme_picker::ThemePicker;

/// A popup's text input: what typing, `<BS>`, `Ctrl+W` and `Ctrl+U` change, and where the
/// cursor sits inside it.
pub trait QueryInput {
    /// The text being typed, for drawing and for the keys that work on it.
    fn typed(&self) -> &str;

    /// Changes the text keys type into now, if there is one.
    fn edit_query(&mut self, edit: impl FnOnce(&mut String));

    /// The cursor's char offset into the text, for drawing and for the keys that move it;
    /// never past its end.
    fn cursor(&self) -> usize;

    /// Puts the cursor at the char offset `at`, clamped into the text.
    fn set_cursor(&mut self, at: usize);

    /// Left / Right move the cursor by `chars`; Home / End come in as the two extremes.
    fn move_cursor(&mut self, chars: isize) {
        let at = self
            .cursor()
            .saturating_add_signed(chars)
            .min(self.typed().chars().count());
        self.set_cursor(at);
    }

    fn type_char(&mut self, c: char) {
        let at = self.cursor();
        self.edit_query(|text| insert_char_at(text, at, c));
        // straight behind the char typed; move_cursor would clamp against the text that
        // just grew
        self.set_cursor(at + 1);
    }

    fn backspace(&mut self) {
        let at = self.cursor();
        if at > 0 {
            self.edit_query(|text| delete_char_before(text, at));
            self.set_cursor(at - 1);
        }
    }

    fn delete_word(&mut self) {
        delete_word_before_cursor(self);
    }

    /// `Ctrl+U`: all of it.
    fn clear(&mut self) {
        self.edit_query(String::clear);
        self.set_cursor(0);
    }
}

/// The `Ctrl+W` default: the word before the cursor, and the spaces before it.
fn delete_word_before_cursor(input: &mut (impl QueryInput + ?Sized)) {
    let at = input.cursor();
    let mut gone = 0;
    input.edit_query(|text| gone = delete_word_before(text, at));
    if gone > 0 {
        // straight to where the text ends now; move_cursor would clamp the old cursor
        // against the shorter text and subtract again
        input.set_cursor(at - gone);
    }
}

/// The byte index of the char offset `at`, or the end when `at` is past it.
pub(crate) fn byte_at(text: &str, at: usize) -> usize {
    text.char_indices()
        .nth(at)
        .map_or(text.len(), |(index, _)| index)
}

/// Typing: `c` in at the char offset `at`.
fn insert_char_at(text: &mut String, at: usize, c: char) {
    let byte = byte_at(text, at);
    text.insert(byte, c);
}

/// `<BS>`: the char before the char offset `at`.
fn delete_char_before(text: &mut String, at: usize) {
    let start = byte_at(text, at.saturating_sub(1));
    let end = byte_at(text, at);
    text.replace_range(start..end, "");
}

/// `Ctrl+W`: the word before the char offset `at` and the spaces before it; how many chars
/// went.
fn delete_word_before(text: &mut String, at: usize) -> usize {
    let head_end = byte_at(text, at);
    let head = &text[..head_end];
    let kept = head.trim_end();
    let start = kept.rfind(' ').map_or(0, |space| space + 1);
    let gone = kept[start..].chars().count();
    text.replace_range(start..head_end, "");
    gone
}

pub enum Popup {
    /// Boxed, as a text search's state is much larger than a pointer.
    Everywhere(Box<Everywhere>),
    /// Replace in Files.
    Replace(Box<FindInFiles>),
    /// `:help`.
    Help(Help),
    /// Git Branches.
    Branches(Box<Branches>),
    /// The files with conflicts.
    Conflicts(Conflicts),
    /// A new file's name, a new name, or a question before deleting, for the Project tree.
    File(FileDialog),
    /// `<Space>sc`: the commands run before.
    Commands(CommandPicker),
    /// `Ctrl+P`: the command palette.
    Palette(Palette),
    /// `<Space>us`: the project's settings.
    Settings(SettingsPanel),
    /// `<Space>us` → the theme's row: every theme to take from.
    Theme {
        picker: ThemePicker,
        /// Whether closing it goes back to the settings panel, where it was opened from.
        is_from_settings: bool,
    },
    /// The command palette's "Change language": every language to take from.
    Language(LanguagePicker),
    /// `<Space>ghb`: who last changed the cursor's line, and how.
    Blame(Box<BlameCard>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EverywhereTab {
    Files,
    Text,
}

/// Search Everywhere: one query, shown against the project's files or their text.
pub struct Everywhere {
    pub tab: EverywhereTab,
    pub files: FileSearch,
    pub text: FindInFiles,
    /// Set for a fixed list of files (Recent Files, the open tabs): shown in place of the
    /// tabs, and there is no Text tab to switch to.
    pub title: Option<&'static str>,
}

impl Everywhere {
    /// `directory` is what the Text tab's Directory scope searches.
    pub fn new(root: &Path, directory: Option<PathBuf>, filter: FileFilter) -> Self {
        Self {
            tab: EverywhereTab::Files,
            files: FileSearch::open(root, filter),
            text: FindInFiles::open(root, directory, filter),
            title: None,
        }
    }

    /// Only `files` (full paths), under `title`; those under `root` are shown relative to it.
    pub fn listed(root: &Path, filter: FileFilter, title: &'static str, files: &[PathBuf]) -> Self {
        let shown = files
            .iter()
            .map(|path| {
                let path = path.strip_prefix(root).unwrap_or(path);
                path.to_string_lossy().into_owned()
            })
            .collect();
        Self {
            tab: EverywhereTab::Files,
            files: FileSearch::listed(root, shown),
            text: FindInFiles::open(root, None, filter),
            title: Some(title),
        }
    }

    pub fn query(&self) -> &str {
        match self.tab {
            EverywhereTab::Files => self.files.query(),
            EverywhereTab::Text => self.text.query(),
        }
    }

    /// Tab: the other tab, with the query carried over.
    fn switch_tab(&mut self) {
        if self.title.is_some() {
            return;
        }
        let query = self.query().to_string();
        self.tab = match self.tab {
            EverywhereTab::Files => EverywhereTab::Text,
            EverywhereTab::Text => EverywhereTab::Files,
        };
        match self.tab {
            EverywhereTab::Files => self.files.set_query(&query),
            EverywhereTab::Text => self.text.set_query(&query),
        }
    }
}

impl QueryInput for Everywhere {
    fn typed(&self) -> &str {
        match self.tab {
            EverywhereTab::Files => self.files.typed(),
            EverywhereTab::Text => self.text.typed(),
        }
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        match self.tab {
            EverywhereTab::Files => self.files.edit_query(edit),
            EverywhereTab::Text => self.text.edit_query(edit),
        }
    }

    fn cursor(&self) -> usize {
        match self.tab {
            EverywhereTab::Files => self.files.cursor(),
            EverywhereTab::Text => self.text.cursor(),
        }
    }

    fn set_cursor(&mut self, at: usize) {
        match self.tab {
            EverywhereTab::Files => self.files.set_cursor(at),
            EverywhereTab::Text => self.text.set_cursor(at),
        }
    }
}

impl QueryInput for Popup {
    fn typed(&self) -> &str {
        match self {
            Popup::Everywhere(everywhere) => everywhere.typed(),
            Popup::Replace(find) => find.typed(),
            Popup::Help(help) => help.typed(),
            Popup::Branches(branches) => branches.typed(),
            Popup::File(dialog) => dialog.typed(),
            Popup::Commands(picker) => picker.typed(),
            Popup::Palette(palette) => palette.typed(),
            Popup::Theme { picker, .. } => picker.typed(),
            Popup::Language(picker) => picker.typed(),
            // no text of its own
            Popup::Conflicts(_) | Popup::Settings(_) | Popup::Blame(_) => "",
        }
    }

    fn cursor(&self) -> usize {
        match self {
            Popup::Everywhere(everywhere) => everywhere.cursor(),
            Popup::Replace(find) => find.cursor(),
            Popup::Help(help) => help.cursor(),
            Popup::Branches(branches) => branches.cursor(),
            Popup::File(dialog) => dialog.cursor(),
            Popup::Commands(picker) => picker.cursor(),
            Popup::Palette(palette) => palette.cursor(),
            Popup::Theme { picker, .. } => picker.cursor(),
            Popup::Language(picker) => picker.cursor(),
            Popup::Conflicts(_) | Popup::Settings(_) | Popup::Blame(_) => 0,
        }
    }

    fn set_cursor(&mut self, at: usize) {
        match self {
            Popup::Everywhere(everywhere) => everywhere.set_cursor(at),
            Popup::Replace(find) => find.set_cursor(at),
            Popup::Help(help) => help.set_cursor(at),
            Popup::Branches(branches) => branches.set_cursor(at),
            Popup::File(dialog) => dialog.set_cursor(at),
            Popup::Commands(picker) => picker.set_cursor(at),
            Popup::Palette(palette) => palette.set_cursor(at),
            Popup::Theme { picker, .. } => picker.set_cursor(at),
            Popup::Language(picker) => picker.set_cursor(at),
            Popup::Conflicts(_) | Popup::Settings(_) | Popup::Blame(_) => {}
        }
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        match self {
            Popup::Everywhere(everywhere) => everywhere.edit_query(edit),
            Popup::Replace(find) => find.edit_query(edit),
            Popup::Help(help) => help.edit_query(edit),
            Popup::Branches(branches) => branches.edit_query(edit),
            Popup::File(dialog) => dialog.edit_query(edit),
            Popup::Commands(picker) => picker.edit_query(edit),
            Popup::Palette(palette) => palette.edit_query(edit),
            Popup::Theme { picker, .. } => picker.edit_query(edit),
            Popup::Language(picker) => picker.edit_query(edit),
            // the session gives its letters their meaning
            Popup::Conflicts(_) | Popup::Settings(_) | Popup::Blame(_) => {}
        }
    }

    fn delete_word(&mut self) {
        match self {
            Popup::Branches(branches) => branches.delete_word(),
            Popup::File(dialog) => dialog.delete_word(),
            _ => delete_word_before_cursor(self),
        }
    }
}

impl Popup {
    /// What the status bar calls it, in the mode's place.
    pub fn label(&self) -> &'static str {
        match self {
            Popup::Everywhere(_) => "SEARCH",
            Popup::Replace(_) => "REPLACE IN FILES",
            Popup::Help(_) => "HELP",
            Popup::Branches(_) => "BRANCHES",
            Popup::Conflicts(_) => "CONFLICTS",
            Popup::File(_) => "FILE",
            Popup::Commands(_) => "HISTORY",
            Popup::Palette(_) => "COMMANDS",
            Popup::Settings(_) => "SETTINGS",
            Popup::Theme { .. } => "THEMES",
            Popup::Language(_) => "LANGUAGES",
            Popup::Blame(_) => "BLAME",
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.move_by(rows),
                EverywhereTab::Text => everywhere.text.move_by(rows),
            },
            Popup::Replace(find) => find.move_by(rows),
            Popup::Help(help) => help.move_by(rows),
            Popup::Branches(branches) => branches.move_by(rows),
            Popup::Conflicts(conflicts) => conflicts.move_by(rows),
            Popup::Commands(picker) => picker.move_by(rows),
            Popup::Palette(palette) => palette.move_by(rows),
            Popup::Settings(panel) => panel.move_by(rows),
            Popup::Theme { picker, .. } => picker.move_by(rows),
            Popup::Language(picker) => picker.move_by(rows),
            Popup::File(_) | Popup::Blame(_) => {}
        }
    }

    pub fn select(&mut self, row: usize) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.select(row),
                EverywhereTab::Text => everywhere.text.select(row),
            },
            Popup::Replace(find) => find.select(row),
            Popup::Help(help) => help.select(row),
            Popup::Branches(branches) => branches.click(row),
            Popup::Conflicts(conflicts) => conflicts.select(row),
            Popup::Commands(picker) => picker.select(row),
            Popup::Palette(palette) => palette.select(row),
            Popup::Settings(panel) => panel.select(row),
            Popup::Theme { picker, .. } => picker.select(row),
            Popup::Language(picker) => picker.select(row),
            Popup::File(_) | Popup::Blame(_) => {}
        }
    }

    /// The text search being shown, if any: Replace in Files, or Search Everywhere's Text tab.
    pub fn text_search(&self) -> Option<&FindInFiles> {
        match self {
            Popup::Everywhere(everywhere) if everywhere.tab == EverywhereTab::Text => {
                Some(&everywhere.text)
            }
            Popup::Everywhere(_)
            | Popup::Help(_)
            | Popup::Branches(_)
            | Popup::Conflicts(_)
            | Popup::File(_)
            | Popup::Commands(_)
            | Popup::Palette(_)
            | Popup::Settings(_)
            | Popup::Theme { .. }
            | Popup::Language(_)
            | Popup::Blame(_) => None,
            Popup::Replace(find) => Some(find),
        }
    }

    pub fn text_search_mut(&mut self) -> Option<&mut FindInFiles> {
        match self {
            Popup::Everywhere(everywhere) if everywhere.tab == EverywhereTab::Text => {
                Some(&mut everywhere.text)
            }
            Popup::Everywhere(_)
            | Popup::Help(_)
            | Popup::Branches(_)
            | Popup::Conflicts(_)
            | Popup::File(_)
            | Popup::Commands(_)
            | Popup::Palette(_)
            | Popup::Settings(_)
            | Popup::Theme { .. }
            | Popup::Language(_)
            | Popup::Blame(_) => None,
            Popup::Replace(find) => Some(find),
        }
    }

    /// The Cc / W / .* buttons, wherever text is being searched.
    pub fn toggle(&mut self, change: impl FnOnce(&mut Options)) {
        if let Some(find) = self.text_search_mut() {
            find.toggle(change);
        }
    }

    /// Tab: Search Everywhere's other tab, or Replace in Files' other input.
    pub fn next_tab_or_field(&mut self) {
        match self {
            Popup::Everywhere(everywhere) => everywhere.switch_tab(),
            Popup::Replace(find) => find.next_field(),
            Popup::Help(help) => help.next_section(),
            Popup::Branches(branches) => branches.next_tab(),
            Popup::Conflicts(_)
            | Popup::File(_)
            | Popup::Commands(_)
            | Popup::Palette(_)
            | Popup::Settings(_)
            | Popup::Theme { .. }
            | Popup::Language(_)
            | Popup::Blame(_) => {}
        }
    }

    pub fn toggle_directory(&mut self) {
        if let Some(find) = self.text_search_mut() {
            find.toggle_directory();
        }
    }

    /// The file to open for the selection, and where in it for a text match.
    pub fn selection(&self) -> Option<(PathBuf, Option<Position>)> {
        if let Some(find) = self.text_search() {
            let found = find.selected_match()?;
            return Some((
                found.path.clone(),
                Some(Position::new(found.line, found.start)),
            ));
        }
        match self {
            Popup::Everywhere(everywhere) => Some((everywhere.files.selected_path()?, None)),
            Popup::Replace(_)
            | Popup::Help(_)
            | Popup::Branches(_)
            | Popup::Conflicts(_)
            | Popup::File(_)
            | Popup::Commands(_)
            | Popup::Palette(_)
            | Popup::Settings(_)
            | Popup::Theme { .. }
            | Popup::Language(_)
            | Popup::Blame(_) => None,
        }
    }
}
