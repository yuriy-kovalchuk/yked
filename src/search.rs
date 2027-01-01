//! Search Everywhere (files): the project's files, fuzzy-matched against what is typed. They
//! are listed on a background thread, so the popup opens at once in a project of any size.

use std::cell::{Cell, Ref, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::find_in_files::{OpenTexts, Preview};
use crate::popup::QueryInput;
use crate::project::FileFilter;
use crate::text::moved_within;

/// More results than this aren't worth drawing or ranking further.
const MAX_RESULTS: usize = 200;
/// This many of the files shown lately come first, before anything is typed.
const MAX_RECENT: usize = 5;

/// A file that matches, and which of its path's chars matched (for highlighting).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// Relative to the project root, with `/` between folders.
    pub path: String,
    pub matched: Vec<usize>,
}

pub struct FileSearch {
    root: PathBuf,
    /// None once there are any to search.
    listing: Option<Listing>,
    files: Vec<String>,
    /// The files shown lately, the last one first; listed apart until something is typed.
    recent: Vec<String>,
    query: String,
    /// The cursor's char offset into the query.
    cursor: usize,
    results: Vec<SearchResult>,
    selected: usize,
    matcher: Matcher,
    /// The first result shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    open_texts: OpenTexts,
    /// The selected file as last previewed, or why it can't be; kept until another is selected.
    preview: RefCell<Option<(PathBuf, Result<Preview, &'static str>)>>,
}

/// The thread listing a project's files, until `FileSearch::poll` takes its list in.
struct Listing {
    receiver: Receiver<Vec<String>>,
    /// Tells the thread to stop: nobody waits for its list any more.
    cancel: Arc<AtomicBool>,
}

impl Listing {
    /// Lists the files under `root` that `filter` lets through, in path order.
    fn start(root: &Path, filter: FileFilter) -> Self {
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (root, walk, stop) = (root.to_path_buf(), filter.walk(root), Arc::clone(&cancel));
        std::thread::spawn(move || {
            let mut files: Vec<String> = walk
                .build()
                .take_while(|_| !stop.load(Ordering::Relaxed))
                .flatten()
                .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
                .filter_map(|entry| {
                    let relative = entry.path().strip_prefix(&root).ok()?;
                    Some(relative.to_string_lossy().into_owned())
                })
                .collect();
            files.sort();
            // the popup may be gone; then nobody is listening, which is fine
            let _ = sender.send(files);
        });
        Self { receiver, cancel }
    }
}

impl Drop for Listing {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// A row of the drawn list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Title(&'static str),
    Blank,
    /// An index into the results.
    Result(usize),
}

impl FileSearch {
    /// Searches the files under `root` that `filter` lets through, once they are listed:
    /// `poll` takes the list in, and keys work meanwhile.
    pub fn open(root: &Path, filter: FileFilter) -> Self {
        let mut search = Self::listed(root, Vec::new());
        search.listing = Some(Listing::start(root, filter));
        search
    }

    pub fn is_listing(&self) -> bool {
        self.listing.is_some()
    }

    /// Takes the list of files in once its thread has it, matched against what was typed
    /// meanwhile; true when it came.
    pub fn poll(&mut self) -> bool {
        let Some(listing) = &self.listing else {
            return false;
        };
        match listing.receiver.try_recv() {
            Ok(files) => self.take_in(files),
            Err(TryRecvError::Empty) => return false,
            // a thread that ended without a list found nothing
            Err(TryRecvError::Disconnected) => self.take_in(Vec::new()),
        }
        true
    }

    /// Waits for the list of files: a key that picks one of them (Enter, an arrow) means the
    /// files, also when typed ahead or played from a macro. Typing does not wait.
    pub fn wait(&mut self) {
        if let Some(listing) = &self.listing {
            let files = listing.receiver.recv().unwrap_or_default();
            self.take_in(files);
        }
    }

    fn take_in(&mut self, files: Vec<String>) {
        self.listing = None;
        self.files = files;
        self.keep_listed_recent();
        self.refresh();
    }

    /// Searches `files` (relative to `root`, or full paths), shown in the order given until
    /// something is typed.
    pub fn listed(root: &Path, files: Vec<String>) -> Self {
        let mut search = Self {
            root: root.to_path_buf(),
            listing: None,
            files,
            recent: Vec::new(),
            query: String::new(),
            cursor: 0,
            results: Vec::new(),
            selected: 0,
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
            scroll: Cell::new(0),
            open_texts: OpenTexts::new(),
            preview: RefCell::new(None),
        };
        search.refresh();
        search
    }

    /// `recent` (full paths, the last shown first) go before the other files, in a section of
    /// their own, until something is typed; those not listed are left out.
    pub fn set_recent<'a>(&mut self, recent: impl Iterator<Item = &'a Path>) {
        self.recent = recent
            .filter_map(|path| path.strip_prefix(&self.root).ok())
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        if !self.is_listing() {
            self.keep_listed_recent();
        }
        self.refresh();
    }

    /// Leaves out the recent files that are not listed, and those past the first few.
    fn keep_listed_recent(&mut self) {
        let mut kept = 0;
        self.recent.retain(|path| {
            let is_kept = kept < MAX_RECENT && self.files.contains(path);
            kept += usize::from(is_kept);
            is_kept
        });
    }

    /// The unsaved text of open files, previewed instead of what is on disk.
    pub fn set_open_texts(&mut self, texts: OpenTexts) {
        self.open_texts = texts;
        self.preview.replace(None);
    }

    /// How many of the results are the recent files' section.
    fn recent_count(&self) -> usize {
        if self.query.is_empty() {
            self.recent.len()
        } else {
            0
        }
    }

    /// The list as drawn: the results, under a title per section while there are two.
    pub fn rows(&self) -> Vec<Row> {
        let recent = self.recent_count();
        let mut rows = Vec::with_capacity(self.results.len() + 3);
        if recent > 0 {
            rows.push(Row::Title("Recent"));
        }
        rows.extend((0..recent).map(Row::Result));
        if recent > 0 && recent < self.results.len() {
            rows.extend([Row::Blank, Row::Title("Project files")]);
        }
        rows.extend((recent..self.results.len()).map(Row::Result));
        rows
    }

    /// The selected file, loaded (and parsed) only when the selection reaches a new one, or
    /// why it has no preview; None when nothing is selected.
    pub fn preview(&self) -> Option<Result<Ref<'_, Preview>, &'static str>> {
        let path = self.selected_path()?;
        let is_stale = self
            .preview
            .borrow()
            .as_ref()
            .is_none_or(|(shown, _)| *shown != path);
        if is_stale {
            let loaded = Preview::load(&path, &self.open_texts);
            *self.preview.borrow_mut() = Some((path, loaded));
        }
        let kept = self.preview.borrow();
        if let Some((_, Err(reason))) = kept.as_ref() {
            return Some(Err(reason));
        }
        Ref::filter_map(kept, |kept| kept.as_ref()?.1.as_ref().ok())
            .ok()
            .map(Ok)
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

    /// The query typed on another tab of Search Everywhere.
    pub fn set_query(&mut self, query: &str) {
        if self.query != query {
            self.query = query.to_string();
            // the typed query arrives whole: the cursor sits at its end
            self.cursor = self.query.chars().count();
            self.refresh();
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.results.len());
    }

    /// A click on row `row` of the drawn list.
    pub fn select(&mut self, row: usize) {
        if let Some(Row::Result(index)) = self.rows().get(row) {
            self.selected = *index;
        }
    }

    /// The full path of a result.
    pub fn full_path(&self, result: &SearchResult) -> PathBuf {
        self.root.join(&result.path)
    }

    /// The full path of the selected file.
    pub fn selected_path(&self) -> Option<PathBuf> {
        let result = self.results.get(self.selected)?;
        Some(self.full_path(result))
    }

    /// Ranks the files against the query; best first, ties in path order.
    fn refresh(&mut self) {
        self.selected = 0;
        self.scroll.set(0);
        if self.is_listing() {
            // the recent files are not known to be listed yet
            self.results.clear();
            return;
        }
        if self.query.is_empty() {
            let others = self.files.iter().filter(|file| !self.recent.contains(file));
            self.results = self
                .recent
                .iter()
                .chain(others)
                .take(MAX_RESULTS)
                .map(|path| SearchResult {
                    path: path.clone(),
                    matched: Vec::new(),
                })
                .collect();
            return;
        }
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
    }
}

impl QueryInput for FileSearch {
    fn typed(&self) -> &str {
        &self.query
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.refresh();
    }

    fn cursor(&self) -> usize {
        self.cursor.min(self.query.chars().count())
    }

    fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.query.chars().count());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project with a `.gitignore` that leaves out `target/` and `*.log`.
    fn project(name: &str) -> crate::testing::TempDir {
        let root = crate::testing::TempDir::new(&format!("search-{name}"));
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

    /// The search once its files are listed.
    fn opened(root: &Path, filter: FileFilter) -> FileSearch {
        let mut search = FileSearch::open(root, filter);
        search.wait();
        search
    }

    #[test]
    fn it_opens_before_the_files_are_listed_and_takes_keys_meanwhile() {
        let root = project("background");
        let mut search = FileSearch::open(&root, FileFilter::default());
        assert!(search.is_listing());
        assert!(search.results().is_empty());
        let recent = [root.join("src/main.rs"), root.join("gone.rs")];
        search.set_recent(recent.iter().map(PathBuf::as_path));
        for c in "guide".chars() {
            search.type_char(c);
        }
        assert!(search.results().is_empty());
        search.wait();
        assert!(!search.is_listing());
        assert_eq!(search.file_count(), 4);
        assert_eq!(
            paths(&search),
            ["docs/guide.md"],
            "what was typed meanwhile"
        );
        search.clear();
        assert_eq!(paths(&search)[..2], ["src/main.rs", "docs/guide.md"]);
    }

    #[test]
    fn recent_files_come_first_in_their_own_section_until_something_is_typed() {
        let root = project("recent");
        let mut search = opened(&root, FileFilter::default());
        assert_eq!(search.rows()[0], Row::Result(0), "one section has no title");
        let recent = ["src/main.rs", "gone.rs", "docs/guide.md"].map(|name| root.join(name));
        search.set_recent(recent.iter().map(PathBuf::as_path));
        let files = ["src/main.rs", "docs/guide.md", "src/editor/mod.rs"];
        assert_eq!(paths(&search)[..3], files);
        assert_eq!(
            search.rows(),
            [
                Row::Title("Recent"),
                Row::Result(0),
                Row::Result(1),
                Row::Blank,
                Row::Title("Project files"),
                Row::Result(2),
                Row::Result(3),
            ]
        );
        // a click selects what is drawn there; on a title, nothing
        search.select(5);
        assert_eq!(search.selected(), 2);
        search.select(4);
        assert_eq!(search.selected(), 2);
        search.type_char('g');
        assert!(
            search
                .rows()
                .iter()
                .all(|row| matches!(row, Row::Result(_)))
        );
        search.backspace();
        assert_eq!(paths(&search)[..3], files);
    }

    #[test]
    fn the_preview_follows_the_selection_and_says_why_there_is_none() {
        let root = project("preview");
        std::fs::write(root.join("a.txt"), "on disk\n").unwrap();
        std::fs::write(root.join("b.bin"), [0, 1, 2]).unwrap();
        std::fs::write(root.join("c.txt"), vec![b'x'; 600 * 1024]).unwrap();
        std::fs::write(root.join("d.png"), "").unwrap();
        std::fs::write(root.join("dd.txt"), "old\n").unwrap();
        let mut search = opened(&root, FileFilter::default());
        search.set_open_texts(OpenTexts::from([(root.join("dd.txt"), "unsaved".into())]));
        let mut shown = Vec::new();
        for _ in 0..5 {
            shown.push(match search.preview().unwrap() {
                Ok(preview) => preview.buffer.text(),
                Err(reason) => reason.to_string(),
            });
            search.move_by(1);
        }
        assert_eq!(
            shown,
            [
                "on disk",
                "Not a text file",
                "Too large to preview",
                "An image",
                "unsaved"
            ]
        );
        search.set_query("no such file");
        assert!(search.preview().is_none());
    }

    #[test]
    fn hidden_and_ignored_files_and_git_are_left_out() {
        let root = project("ignore");
        let search = opened(&root, FileFilter::default());
        assert_eq!(
            paths(&search),
            [
                "docs/guide.md",
                "src/editor/mod.rs",
                "src/editor/operate.rs",
                "src/main.rs"
            ]
        );
    }

    #[test]
    fn the_filter_lets_hidden_or_ignored_files_in() {
        let root = project("filter");
        let hidden = FileFilter {
            shows_hidden: true,
            ..FileFilter::default()
        };
        let search = opened(&root, hidden);
        assert_eq!(paths(&search)[..2], [".env", ".gitignore"]);
        assert_eq!(search.file_count(), 6);
        let ignored = FileFilter {
            shows_ignored: true,
            ..FileFilter::default()
        };
        let search = opened(&root, ignored);
        assert!(paths(&search).contains(&"target/debug/yked"));
        assert!(paths(&search).contains(&"debug.log"));
        assert!(!paths(&search).contains(&".env"));
        let everything = opened(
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
    }

    #[test]
    fn typing_narrows_and_ranks_the_files() {
        let root = project("rank");
        let mut search = opened(&root, FileFilter::default());
        for c in "edmod".chars() {
            search.type_char(c);
        }
        assert_eq!(paths(&search)[0], "src/editor/mod.rs");
        search.backspace();
        search.backspace();
        search.backspace();
        assert!(paths(&search).contains(&"src/editor/operate.rs"));
    }

    #[test]
    fn matched_chars_are_marked() {
        let root = project("marks");
        let mut search = opened(&root, FileFilter::default());
        for c in "guide".chars() {
            search.type_char(c);
        }
        let first = &search.results()[0];
        assert_eq!(first.path, "docs/guide.md");
        assert_eq!(first.matched, [5, 6, 7, 8, 9]);
    }

    #[test]
    fn ctrl_w_deletes_the_last_word() {
        let root = project("word");
        let mut search = opened(&root, FileFilter::default());
        for c in "src main ".chars() {
            search.type_char(c);
        }
        search.delete_word();
        assert_eq!(search.query(), "src ");
    }

    #[test]
    fn the_selection_names_a_full_path() {
        let root = project("select");
        let mut search = opened(&root, FileFilter::default());
        search.move_by(1);
        assert_eq!(search.selected_path(), Some(root.join("src/editor/mod.rs")));
        search.move_by(100);
        assert_eq!(search.selected(), 3);
        for c in "zzzz".chars() {
            search.type_char(c);
        }
        assert_eq!(search.selected_path(), None);
    }

    #[test]
    fn a_backslash_in_a_name_stays_one() {
        let dir = crate::testing::TempDir::new("search-backslash");
        std::fs::write(dir.join("a\\b.txt"), "x").unwrap();
        let search = opened(&dir, FileFilter::default());
        assert_eq!(search.selected_path(), Some(dir.join("a\\b.txt")));
    }
}
