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

impl Popup {
    pub fn type_char(&mut self, c: char) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.type_char(c),
                EverywhereTab::Text => everywhere.text.type_char(c),
            },
            Popup::Text(find) => find.type_char(c),
            Popup::Help(help) => help.type_char(c),
            Popup::Branches(branches) => branches.type_char(c),
            Popup::File(dialog) => dialog.type_char(c),
            // the session gives its letters their meaning
            Popup::Conflicts(_) => {}
        }
    }

    pub fn backspace(&mut self) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.backspace(),
                EverywhereTab::Text => everywhere.text.backspace(),
            },
            Popup::Text(find) => find.backspace(),
            Popup::Help(help) => help.backspace(),
            Popup::Branches(branches) => branches.backspace(),
            Popup::File(dialog) => dialog.backspace(),
            Popup::Conflicts(_) => {}
        }
    }

    pub fn delete_word(&mut self) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.delete_word(),
                EverywhereTab::Text => everywhere.text.delete_word(),
            },
            Popup::Text(find) => find.delete_word(),
            Popup::Help(help) => help.delete_word(),
            Popup::Branches(branches) => branches.clear(),
            Popup::File(dialog) => dialog.delete_word(),
            Popup::Conflicts(_) => {}
        }
    }

    pub fn clear(&mut self) {
        match self {
            Popup::Everywhere(everywhere) => match everywhere.tab {
                EverywhereTab::Files => everywhere.files.clear(),
                EverywhereTab::Text => everywhere.text.clear(),
            },
            Popup::Text(find) => find.clear(),
            Popup::Help(help) => help.clear(),
            Popup::Branches(branches) => branches.clear(),
            Popup::File(dialog) => dialog.clear(),
            Popup::Conflicts(_) => {}
        }
    }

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
