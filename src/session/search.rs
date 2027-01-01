//! Search Everywhere and Replace in Files.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{Session, canonical};
use crate::action::Action;
use crate::find_in_files::{self, FindInFiles};
use crate::popup::{Everywhere, EverywhereTab, Popup};
use crate::text::counted;
use crate::vim::{Mode, Range};

impl Session {
    /// Replace in Files: the selected match, or every match. Files open in a tab change there
    /// (one undo step, unsaved); others are rewritten on disk. Then the search runs again.
    pub(super) fn replace(&mut self, all: bool) {
        let Some(Popup::Replace(find)) = &mut self.popup else {
            return;
        };
        if find.replacement().is_none() {
            return;
        }
        let targets: Vec<_> = if all {
            find.matches().to_vec()
        } else {
            find.selected_match().cloned().into_iter().collect()
        };
        // which lines of which files, and on each, every match or just one
        let mut by_file: BTreeMap<PathBuf, BTreeMap<usize, Option<usize>>> = BTreeMap::new();
        for found in &targets {
            let only_at = (!all).then_some(found.start);
            by_file
                .entry(found.path.clone())
                .or_default()
                .insert(found.line, only_at);
        }
        // the search read files without unsaved changes from the disk: their tabs must have
        // the same text
        self.editor.reload_changed_files();
        let (mut count, mut files, mut failures) = (0, 0, Vec::new());
        for (path, lines) in by_file {
            let current: Vec<String> = match self.editor.open_document(&path) {
                Some(doc) => lines
                    .keys()
                    .map(|&line| {
                        let buffer = doc.buffer();
                        // a line that went since the search has no match any more
                        if line < buffer.line_count() {
                            buffer.line(line).to_string()
                        } else {
                            String::new()
                        }
                    })
                    .collect(),
                None => match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        let all_lines: Vec<&str> = text.lines().collect();
                        lines
                            .keys()
                            .map(|&line| all_lines.get(line).copied().unwrap_or("").to_string())
                            .collect()
                    }
                    Err(error) => {
                        failures.push(format!("{}: {error}", path.display()));
                        continue;
                    }
                },
            };
            let changes: Vec<(usize, String)> = lines
                .iter()
                .zip(current.iter())
                .filter_map(|((&line, &only_at), text)| {
                    find.replace_line(text, only_at).map(|new| (line, new))
                })
                .collect();
            if changes.is_empty() {
                continue;
            }
            if !self.editor.replace_lines(&path, &changes)
                && let Err(error) = find_in_files::rewrite_lines(&path, &changes)
            {
                failures.push(format!("{}: {error}", path.display()));
                continue;
            }
            files += 1;
            let is_changed = |line| changes.iter().any(|(changed, _)| *changed == line);
            count += targets
                .iter()
                .filter(|found| found.path == path && is_changed(found.line))
                .count();
        }
        self.editor.show_message(if failures.is_empty() {
            format!(
                "Replaced {} in {}",
                counted(count, "occurrence"),
                counted(files, "file")
            )
        } else {
            format!("Replace failed: {}", failures.join(", "))
        });
        find.set_open_texts(self.editor.unsaved_texts());
        find.refresh();
    }

    /// Search Everywhere on its Files tab, knowing what open files hold; `Ctrl+D` limits its
    /// Text tab to `directory`.
    pub(super) fn everywhere(&self, directory: Option<PathBuf>) -> Everywhere {
        let mut everywhere = Everywhere::new(&self.project_root(), directory, self.file_filter());
        everywhere.text.set_open_texts(self.editor.unsaved_texts());
        everywhere.files.set_open_texts(self.editor.unsaved_texts());
        let current = self.noted.as_deref().map(canonical);
        let recent = self.recent.files().iter().map(PathBuf::as_path);
        let recent = recent.filter(|path| Some(*path) != current.as_deref());
        everywhere.files.set_recent(recent);
        everywhere
    }

    /// `<Space>/`: Search Everywhere on its Text tab, searching for `query`.
    pub(super) fn open_text_search(&mut self, query: &str) {
        let mut everywhere = self.everywhere(self.active_folder());
        everywhere.tab = EverywhereTab::Text;
        everywhere.text.set_query(query);
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// Replace in Files; it searches what open files hold.
    pub(super) fn open_replace_in_files(&mut self) {
        let mut find = FindInFiles::open_replace(
            &self.project_root(),
            self.active_folder(),
            self.file_filter(),
        );
        find.set_open_texts(self.editor.unsaved_texts());
        self.open_popup(Popup::Replace(Box::new(find)));
    }

    /// `<Space>sw`: the text search for the word under the cursor, or the selection's first line
    /// in Visual mode.
    pub(super) fn search_word_in_files(&mut self) {
        let selected = self.editor.selection().and_then(|range| match range {
            Range::Chars { start, end } => {
                let text = self.editor.buffer().text_between(start, end);
                text.lines().next().map(str::to_string)
            }
            Range::Lines { first, .. } => Some(self.editor.buffer().line(first).to_string()),
            Range::Block { .. } => None,
        });
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let word = selected
            .or_else(|| self.editor.page_selection())
            .or_else(|| self.editor.text_under_cursor(is_word));
        let Some(word) = word.map(|word| word.trim_end_matches('\n').to_string()) else {
            self.editor
                .show_message("E348: No string under cursor".to_string());
            return;
        };
        self.editor.apply(&Action::SetMode(Mode::Normal));
        self.open_text_search(&word);
    }

    /// `<Space>sb`: the text search over the current file; `Ctrl+D` widens it to the project.
    pub(super) fn search_file_lines(&mut self) {
        let Some(path) = self.editor.buffer().path().map(canonical) else {
            self.editor
                .show_message("The file has no name yet".to_string());
            return;
        };
        let mut everywhere = self.everywhere(Some(path));
        everywhere.tab = EverywhereTab::Text;
        everywhere.text.toggle_directory();
        self.open_popup(Popup::Everywhere(Box::new(everywhere)));
    }

    /// `<Space>sR`: the last search popup again, searching anew.
    pub(super) fn resume_search(&mut self) {
        let Some(mut popup) = self.last_search.take() else {
            self.editor.show_message("No search to resume".to_string());
            return;
        };
        if let Some(find) = popup.text_search_mut() {
            find.set_open_texts(self.editor.unsaved_texts());
            find.refresh();
        }
        self.open_popup(popup);
    }

    /// The active file's folder, for the text search's Directory scope.
    pub(super) fn active_folder(&self) -> Option<PathBuf> {
        let path = self.editor.buffer().path()?;
        let folder = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())?;
        Some(
            folder
                .canonicalize()
                .unwrap_or_else(|_| folder.to_path_buf()),
        )
    }
}
