//! The popups over everything: Search Everywhere (with its Files and Text tabs) and
//! Find / Replace in Files. They share their keys; this is where those keys reach the right list.

use std::path::{Path, PathBuf};

use crate::branches::Branches;
use crate::conflicts::Conflicts;
use crate::file_dialog::FileDialog;
use crate::find_in_files::{FindInFiles, Options};
use crate::help::Help;
use crate::project::FileFilter;
use crate::search::FileSearch;
use crate::text::Position;

/// A popup's text input: what typing, `<BS>`, `Ctrl+W` and `Ctrl+U` change.
pub trait QueryInput {
    /// Changes the text keys type into now, if there is one.
    fn edit_query(&mut self, edit: impl FnOnce(&mut String));

    fn type_char(&mut self, c: char) {
        self.edit_query(|text| text.push(c));
    }

    fn backspace(&mut self) {
        self.edit_query(|text| {
            text.pop();
        });
    }

    fn delete_word(&mut self) {
        self.edit_query(delete_last_word);
    }

    /// `Ctrl+U`: all of it.
    fn clear(&mut self) {
        self.edit_query(String::clear);
    }
}

/// `Ctrl+W`: the last word, and the spaces after it.
fn delete_last_word(text: &mut String) {
    let kept = text.trim_end().len();
    let word_start = text[..kept].rfind(' ').map_or(0, |space| space + 1);
    text.truncate(word_start);
}

pub enum Popup {
    /// Boxed, as Find in Files' state is much larger than a pointer.
    Everywhere(Box<Everywhere>),
    /// Find in Files, or Replace in Files.
    Text(Box<FindInFiles>),
    /// `:help`.
    Help(Help),
    /// Git Branches.
    Branches(Branches),
    /// The files with conflicts.
    Conflicts(Conflicts),
    /// A new file's name, a new name, or a question before deleting, for the Project tree.
    File(FileDialog),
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
}

impl Everywhere {
    pub fn new(root: &Path, filter: FileFilter) -> Self {
        Self {
            tab: EverywhereTab::Files,
            files: FileSearch::open(root, filter),
            text: FindInFiles::open(root, None, filter),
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

impl QueryInput for Popup {
    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.edit_query(edit),
                EverywhereTab::Text => everywhere.text.edit_query(edit),
            },
            Popup::Text(find) => find.edit_query(edit),
            Popup::Help(help) => help.edit_query(edit),
            Popup::Branches(branches) => branches.edit_query(edit),
            Popup::File(dialog) => dialog.edit_query(edit),
            // the session gives its letters their meaning
            Popup::Conflicts(_) => {}
        }
    }

    fn delete_word(&mut self) {
        match self {
            Popup::Branches(branches) => branches.delete_word(),
            Popup::File(dialog) => dialog.delete_word(),
            _ => self.edit_query(delete_last_word),
        }
    }
}

impl Popup {
    pub fn move_by(&mut self, rows: isize) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.move_by(rows),
                EverywhereTab::Text => everywhere.text.move_by(rows),
            },
            Popup::Text(find) => find.move_by(rows),
            Popup::Help(help) => help.scroll_by(rows),
            Popup::Branches(branches) => branches.move_by(rows),
            Popup::Conflicts(conflicts) => conflicts.move_by(rows),
            Popup::File(_) => {}
        }
    }

    pub fn select(&mut self, row: usize) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.select(row),
                EverywhereTab::Text => everywhere.text.select(row),
            },
            Popup::Text(find) => find.select(row),
            // the help has no selection, only scrolling
            Popup::Help(_) => {}
            Popup::Branches(branches) => branches.select(row),
            Popup::Conflicts(conflicts) => conflicts.select(row),
            Popup::File(_) => {}
        }
    }

    /// The text search being shown, if any: Find in Files, or Search Everywhere's Text tab.
    pub fn text_search(&self) -> Option<&FindInFiles> {
        match self {
            Popup::Everywhere(everywhere) if everywhere.tab == EverywhereTab::Text => {
                Some(&everywhere.text)
            }
            Popup::Everywhere(_)
            | Popup::Help(_)
            | Popup::Branches(_)
            | Popup::Conflicts(_)
            | Popup::File(_) => None,
            Popup::Text(find) => Some(find),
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
            | Popup::File(_) => None,
            Popup::Text(find) => Some(find),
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
            Popup::Text(find) => find.next_field(),
            Popup::Help(_) | Popup::Branches(_) | Popup::Conflicts(_) | Popup::File(_) => {}
        }
    }

    pub fn toggle_directory(&mut self) {
        if let Popup::Text(find) = self {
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
            Popup::Text(_)
            | Popup::Help(_)
            | Popup::Branches(_)
            | Popup::Conflicts(_)
            | Popup::File(_) => None,
        }
    }
}
