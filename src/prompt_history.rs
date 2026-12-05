//! The history of the `:` command line and of the search prompt, kept between runs as LazyVim
//! (Neovim's shada) does: `<Up>` / `<Down>` go through the entries that start with what was
//! typed, `Ctrl+P` / `Ctrl+N` through all of them.

use std::path::PathBuf;

/// More entries than this aren't kept.
const MAX: usize = 200;

#[derive(Debug, Default)]
pub struct PromptHistory {
    /// Oldest first.
    entries: Vec<String>,
    /// While going through the entries.
    browsing: Option<Browsing>,
    /// Where the entries are read from and written to after each new one.
    store: Option<PathBuf>,
}

#[derive(Debug)]
struct Browsing {
    /// The entry shown; `entries.len()` is the text that was typed.
    index: usize,
    typed: String,
}

impl PromptHistory {
    /// The history kept at `store` (empty if there is none yet).
    pub fn load(store: PathBuf) -> Self {
        let entries: Vec<String> = std::fs::read_to_string(&store)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        let skip = entries.len().saturating_sub(MAX);
        Self {
            entries: entries.into_iter().skip(skip).collect(),
            browsing: None,
            store: Some(store),
        }
    }

    /// Oldest first.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// `entry` was run: it becomes the newest (once only).
    pub fn add(&mut self, entry: &str) {
        self.browsing = None;
        let entry = entry.trim();
        if entry.is_empty() {
            return;
        }
        self.entries.retain(|old| old != entry);
        self.entries.push(entry.to_string());
        let extra = self.entries.len().saturating_sub(MAX);
        self.entries.drain(..extra);
        self.save();
    }

    /// The entry before (`back`) or after the one `shown`, among those starting with what was
    /// typed when `prefix`; past the newest, what was typed. `None` when there is none.
    pub fn step(&mut self, shown: &str, back: bool, prefix: bool) -> Option<String> {
        let len = self.entries.len();
        let browsing = self.browsing.get_or_insert_with(|| Browsing {
            index: len,
            typed: shown.to_string(),
        });
        let typed = browsing.typed.as_str();
        let fits = |index: &usize| !prefix || self.entries[*index].starts_with(typed);
        let next = if back {
            (0..browsing.index).rev().find(fits)
        } else {
            (browsing.index + 1..len).find(fits)
        };
        match next {
            Some(index) => {
                browsing.index = index;
                Some(self.entries[index].clone())
            }
            None if !back && browsing.index < len => {
                browsing.index = len;
                Some(browsing.typed.clone())
            }
            None => None,
        }
    }

    /// The text was edited: the next `step` starts again from it.
    pub fn stop_browsing(&mut self) {
        self.browsing = None;
    }

    /// Best effort: a history that can't be written is only lost when yked quits.
    fn save(&self) {
        let Some(store) = &self.store else {
            return;
        };
        if let Some(folder) = store.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(store, self.entries.join("\n") + "\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn up_goes_back_through_entries_starting_with_what_was_typed() {
        let mut history = PromptHistory::default();
        for entry in ["w", "s/a/b/", "noh", "s/c/d/"] {
            history.add(entry);
        }
        assert_eq!(history.step("s", true, true).as_deref(), Some("s/c/d/"));
        assert_eq!(
            history.step("s/c/d/", true, true).as_deref(),
            Some("s/a/b/")
        );
        assert_eq!(history.step("s/a/b/", true, true), None);
        // down again, then past the newest: what was typed
        assert_eq!(
            history.step("s/a/b/", false, true).as_deref(),
            Some("s/c/d/")
        );
        assert_eq!(history.step("s/c/d/", false, true).as_deref(), Some("s"));
        assert_eq!(history.step("s", false, true), None);
        // without the prefix, every entry
        history.stop_browsing();
        assert_eq!(history.step("s", true, false).as_deref(), Some("s/c/d/"));
        assert_eq!(history.step("s/c/d/", true, false).as_deref(), Some("noh"));
    }

    #[test]
    fn an_entry_run_again_moves_to_the_end_and_the_history_is_kept() {
        let dir = TempDir::new("prompt-history");
        let store = dir.join("state/history");
        let mut history = PromptHistory::load(store.clone());
        for entry in ["a", "b", " a ", ""] {
            history.add(entry);
        }
        assert_eq!(history.entries(), ["b", "a"]);
        assert_eq!(PromptHistory::load(store).entries(), ["b", "a"]);
    }
}
