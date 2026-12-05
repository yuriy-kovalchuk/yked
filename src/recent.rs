//! Recent Files (`<leader>fr`): the files shown lately, last first. The app keeps them in
//! `recent` in yked's folder between runs; tests keep them in memory only.

use std::path::{Path, PathBuf};

/// More files than this aren't worth listing.
const MAX: usize = 100;

#[derive(Debug, Default)]
pub struct RecentFiles {
    files: Vec<PathBuf>,
    /// Where the list is read from and written to after each change.
    store: Option<PathBuf>,
}

impl RecentFiles {
    /// The list kept at `store` (empty if there is none yet).
    pub fn load(store: PathBuf) -> Self {
        let files = std::fs::read_to_string(&store)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .take(MAX)
            .map(PathBuf::from)
            .collect();
        Self {
            files,
            store: Some(store),
        }
    }

    /// Full paths, the last shown first.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// `path` (a full path) was just shown: it goes first.
    pub fn note(&mut self, path: &Path) {
        if self.files.first().is_some_and(|first| first == path) {
            return;
        }
        self.files.retain(|file| file != path);
        self.files.insert(0, path.to_path_buf());
        self.files.truncate(MAX);
        self.save();
    }

    /// Best effort: a list that can't be written is only lost when yked quits.
    fn save(&self) {
        let Some(store) = &self.store else {
            return;
        };
        if let Some(folder) = store.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let lines: Vec<_> = self
            .files
            .iter()
            .map(|file| file.to_string_lossy())
            .collect();
        let _ = std::fs::write(store, lines.join("\n") + "\n");
    }
}

/// yked's own folder for what it keeps between runs: `$YKED_HOME`, or `~/.yked`.
pub fn yked_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("YKED_HOME").filter(|home| !home.is_empty()) {
        return Some(PathBuf::from(home));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".yked"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn the_last_shown_file_goes_first_and_the_list_is_kept_between_runs() {
        let dir = TempDir::new("recent");
        let store = dir.path().join("state/recent");
        let mut recent = RecentFiles::load(store.clone());
        assert!(recent.files().is_empty());
        for name in ["/a", "/b", "/a"] {
            recent.note(Path::new(name));
        }
        assert_eq!(recent.files(), [PathBuf::from("/a"), PathBuf::from("/b")]);
        let again = RecentFiles::load(store);
        assert_eq!(again.files(), recent.files());
    }
}
