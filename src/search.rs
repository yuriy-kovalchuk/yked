//! Search Everywhere (files): the project's files, fuzzy-matched against what is typed.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::project::FileFilter;

/// More results than this aren't worth drawing or ranking further.
const MAX_RESULTS: usize = 200;

/// A file that matches, and which of its path's chars matched (for highlighting).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// Relative to the project root, with `/` between folders.
    pub path: String,
    pub matched: Vec<usize>,
}

pub struct FileSearch {
    root: PathBuf,
    files: Vec<String>,
    query: String,
    results: Vec<SearchResult>,
    selected: usize,
    matcher: Matcher,
    /// The first result shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
}

impl FileSearch {
    /// Lists the files under `root` that `filter` lets through.
    pub fn open(root: &Path, filter: FileFilter) -> Self {
        let mut files: Vec<String> = filter
            .walk(root)
            .build()
            .flatten()
            .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
            .filter_map(|entry| {
                let relative = entry.path().strip_prefix(root).ok()?;
                Some(relative.to_string_lossy().replace('\\', "/"))
            })
            .collect();
        files.sort();
        let mut search = Self {
            root: root.to_path_buf(),
            files,
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
            scroll: Cell::new(0),
        };
        search.refresh();
        search
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn results(&self) -> &[SearchResult] {
        &self.results
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn type_char(&mut self, c: char) {
        self.query.push(c);
        self.refresh();
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.refresh();
    }

    /// The query typed on another tab of Search Everywhere.
    pub fn set_query(&mut self, query: &str) {
        if self.query != query {
            self.query = query.to_string();
            self.refresh();
        }
    }

    /// Ctrl-U: the whole query.
    pub fn clear(&mut self) {
        self.query.clear();
        self.refresh();
    }

    /// Ctrl-W: the last word of the query, and the spaces after it.
    pub fn delete_word(&mut self) {
        let kept = self.query.trim_end().len();
        let word_start = self.query[..kept].rfind(' ').map_or(0, |space| space + 1);
        self.query.truncate(word_start);
        self.refresh();
    }

    pub fn move_by(&mut self, rows: isize) {
        let last = self.results.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(rows).min(last);
    }

    pub fn select(&mut self, row: usize) {
        if row < self.results.len() {
            self.selected = row;
        }
    }

    /// The full path of the selected file.
    pub fn selected_path(&self) -> Option<PathBuf> {
        let result = self.results.get(self.selected)?;
        Some(self.root.join(&result.path))
    }

    /// Ranks the files against the query; best first, ties in path order.
    fn refresh(&mut self) {
        let pattern = Pattern::parse(&self.query, CaseMatching::Smart, Normalization::Smart);
        let ranked = pattern.match_list(&self.files, &mut self.matcher);
        let mut chars = Vec::new();
        self.results = ranked
            .into_iter()
            .take(MAX_RESULTS)
            .map(|(path, _)| {
                let mut matched = Vec::new();
                pattern.indices(
                    Utf32Str::new(path, &mut chars),
                    &mut self.matcher,
                    &mut matched,
                );
                matched.sort_unstable();
                matched.dedup();
                SearchResult {
                    path: path.clone(),
                    matched: matched.into_iter().map(|index| index as usize).collect(),
                }
            })
            .collect();
        self.selected = 0;
        self.scroll.set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project with a `.gitignore` that leaves out `target/` and `*.log`.
    fn project(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("yked-search-{name}-{}", std::process::id()));
        for folder in ["src/editor", "target/debug", ".git", "docs"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in [
            ".gitignore",
            "src/main.rs",
            "src/editor/mod.rs",
            "src/editor/operate.rs",
            "target/debug/yked",
            ".git/HEAD",
            "docs/guide.md",
            "debug.log",
            ".env",
        ] {
            std::fs::write(root.join(file), "").unwrap();
        }
        std::fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
        root
    }

    fn paths(search: &FileSearch) -> Vec<&str> {
        search
            .results()
            .iter()
            .map(|result| result.path.as_str())
            .collect()
    }

    #[test]
    fn hidden_and_ignored_files_and_git_are_left_out() {
        let root = project("ignore");
        let search = FileSearch::open(&root, FileFilter::default());
        assert_eq!(
            paths(&search),
            [
                "docs/guide.md",
                "src/editor/mod.rs",
                "src/editor/operate.rs",
                "src/main.rs"
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_filter_lets_hidden_or_ignored_files_in() {
        let root = project("filter");
        let hidden = FileFilter {
            shows_hidden: true,
            ..FileFilter::default()
        };
        let search = FileSearch::open(&root, hidden);
        assert_eq!(paths(&search)[..2], [".env", ".gitignore"]);
        assert_eq!(search.file_count(), 6);
        let ignored = FileFilter {
            shows_ignored: true,
            ..FileFilter::default()
        };
        let search = FileSearch::open(&root, ignored);
        assert!(paths(&search).contains(&"target/debug/yked"));
        assert!(paths(&search).contains(&"debug.log"));
        assert!(!paths(&search).contains(&".env"));
        let everything = FileSearch::open(
            &root,
            FileFilter {
                shows_hidden: true,
                shows_ignored: true,
            },
        );
        assert_eq!(search.file_count() + 2, everything.file_count());
        assert!(
            !paths(&everything)
                .iter()
                .any(|path| path.starts_with(".git/")),
            ".git never"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn typing_narrows_and_ranks_the_files() {
        let root = project("rank");
        let mut search = FileSearch::open(&root, FileFilter::default());
        for c in "edmod".chars() {
            search.type_char(c);
        }
        assert_eq!(paths(&search)[0], "src/editor/mod.rs");
        search.backspace();
        search.backspace();
        search.backspace();
        assert!(paths(&search).contains(&"src/editor/operate.rs"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn matched_chars_are_marked() {
        let root = project("marks");
        let mut search = FileSearch::open(&root, FileFilter::default());
        for c in "guide".chars() {
            search.type_char(c);
        }
        let first = &search.results()[0];
        assert_eq!(first.path, "docs/guide.md");
        assert_eq!(first.matched, [5, 6, 7, 8, 9]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ctrl_w_deletes_the_last_word() {
        let root = project("word");
        let mut search = FileSearch::open(&root, FileFilter::default());
        for c in "src main ".chars() {
            search.type_char(c);
        }
        search.delete_word();
        assert_eq!(search.query(), "src ");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_selection_names_a_full_path() {
        let root = project("select");
        let mut search = FileSearch::open(&root, FileFilter::default());
        search.move_by(1);
        assert_eq!(search.selected_path(), Some(root.join("src/editor/mod.rs")));
        search.move_by(100);
        assert_eq!(search.selected(), 3);
        for c in "zzzz".chars() {
            search.type_char(c);
        }
        assert_eq!(search.selected_path(), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
