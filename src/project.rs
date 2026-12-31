//! The Project tool window: the files under a folder, as a tree that opens folders on demand.

use std::cell::Cell;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use crate::text::moved_within;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// The folder that is never shown or searched.
const GIT_FOLDER: &str = ".git";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// How many folders deep below the root.
    pub depth: usize,
    pub kind: EntryKind,
    /// Only in the tree because `H` shows hidden files.
    pub is_hidden: bool,
    /// Only in the tree because `I` shows git-ignored files.
    pub is_ignored: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Folder { is_expanded: bool },
}

/// What the Project tree, Search Everywhere and Find in Files leave out, as LazyVim's
/// explorer and pickers: hidden files (`.env`, `.config/`) and those git ignores, until `H` /
/// `I` in the tree turn them on. `.git` is always left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileFilter {
    pub shows_hidden: bool,
    pub shows_ignored: bool,
}

impl FileFilter {
    /// A walk through `folder` that leaves out what this filter does; `.gitignore` files count
    /// outside a git repository too, as do `.ignore` files and git's global excludes.
    pub fn walk(self, folder: &Path) -> ignore::WalkBuilder {
        let hides_ignored = !self.shows_ignored;
        let mut walk = ignore::WalkBuilder::new(folder);
        walk.hidden(!self.shows_hidden)
            .ignore(hides_ignored)
            .git_ignore(hides_ignored)
            .git_global(hides_ignored)
            .git_exclude(hides_ignored)
            .require_git(false)
            .filter_entry(|entry| entry.file_name() != GIT_FOLDER);
        walk
    }
}

/// The rows of the tree as shown, top to bottom: a folder's open contents follow it.
pub struct ProjectTree {
    root: PathBuf,
    entries: Vec<Entry>,
    selected: usize,
    /// The first row shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    /// Columns wide, its edge included; dragging the edge changes it.
    width: u16,
    /// Watches the folders shown, so files added or removed outside yked show up; None
    /// when the system can't watch files (the tree then stays as read).
    watch: Option<Watch>,
    filter: FileFilter,
    /// What `y` copied or `x` cut, to paste with `p`: its path, and whether it was cut
    /// (moved) rather than copied.
    clipboard: Option<(PathBuf, bool)>,
}

/// Watches folders, each on its own: those the tree shows (the root and every open folder), so
/// a big folder nobody opened (`target/`) costs nothing, or those of the open files. Changes
/// that come together (a build writing many files) are read once: the session takes them at
/// most every quarter second.
pub struct Watch {
    /// The paths of each change.
    changes: Receiver<Vec<PathBuf>>,
    watcher: RecommendedWatcher,
    watched: HashSet<PathBuf>,
}

impl Watch {
    pub fn start() -> Option<Self> {
        let (sender, changes) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            // a folder only read (as reading the tree does) is no change: counting it would
            // read the folders again and again
            if let Ok(event) = event
                && !event.kind.is_access()
            {
                // nobody listens once the tree has gone; nothing left to do then
                let _ = sender.send(event.paths);
            }
        })
        .ok()?;
        Some(Self {
            changes,
            watcher,
            watched: HashSet::new(),
        })
    }

    /// Watches exactly `folders`; whether there was one to begin with.
    pub fn follow(&mut self, folders: &HashSet<PathBuf>) -> bool {
        self.stop(|watched| !folders.contains(watched));
        let mut is_new = false;
        for folder in folders {
            // one that can't be watched (gone, no permission) is tried again next time
            if !self.watched.contains(folder)
                && self
                    .watcher
                    .watch(folder, RecursiveMode::NonRecursive)
                    .is_ok()
            {
                self.watched.insert(folder.clone());
                is_new = true;
            }
        }
        is_new
    }

    /// The paths that changed since the last call. A watched folder among them, or one it is
    /// in, may have been deleted or moved and made again: what is watched is then the old one,
    /// so the next `follow` begins anew.
    pub fn take(&mut self) -> HashSet<PathBuf> {
        let changed: HashSet<PathBuf> = self.changes.try_iter().flatten().collect();
        self.stop(|watched| watched.ancestors().any(|folder| changed.contains(folder)));
        changed
    }

    fn stop(&mut self, is_over: impl Fn(&Path) -> bool) {
        let watcher = &mut self.watcher;
        self.watched.retain(|folder| {
            if is_over(folder) {
                // one deleted outside is no longer watched anyway
                let _ = watcher.unwatch(folder);
                return false;
            }
            true
        });
    }
}

/// The tool window's width at first, and the least it can be dragged to.
const DEFAULT_WIDTH: u16 = 32;
const MIN_WIDTH: u16 = 16;

impl ProjectTree {
    pub fn open(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let filter = FileFilter::default();
        let entries = read_folder(&root, &root, 0, filter)?;
        let mut tree = Self {
            root,
            entries,
            selected: 0,
            scroll: Cell::new(0),
            width: DEFAULT_WIDTH,
            watch: Watch::start(),
            filter,
            clipboard: None,
        };
        tree.follow_shown_folders();
        Ok(tree)
    }

    pub fn filter(&self) -> FileFilter {
        self.filter
    }

    /// `H` / `I`: shows only what `filter` lets through, keeping open folders open.
    pub fn set_filter(&mut self, filter: FileFilter) -> io::Result<()> {
        self.filter = filter;
        self.reload().map(|_| ())
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// A drag of the edge: the tool window is `width` columns wide, but never narrower than
    /// its least width.
    pub fn set_width(&mut self, width: u16) {
        self.width = width.max(MIN_WIDTH);
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The name shown above the tree: the root folder's.
    pub fn title(&self) -> String {
        self.root.file_name().map_or_else(
            || self.root.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Moves the selection by `rows`, stopping at either end.
    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.entries.len());
    }

    pub fn selected_entry(&self) -> Option<&Entry> {
        self.entries.get(self.selected)
    }

    /// The item `y` copied or `x` cut, to paste with `p`: its path, and whether it was cut
    /// (moved) rather than copied.
    pub fn clipboard(&self) -> Option<(&Path, bool)> {
        self.clipboard
            .as_ref()
            .map(|(path, is_cut)| (path.as_path(), *is_cut))
    }

    /// `y` / `x` remember what `p` pastes; None once it has been pasted (or the paste
    /// cancelled), so the highlight goes away.
    pub fn set_clipboard(&mut self, item: Option<(PathBuf, bool)>) {
        self.clipboard = item;
    }

    /// Where `a` makes a new file: the selected folder, or the folder holding the selected
    /// file.
    pub fn folder_for_new(&self) -> PathBuf {
        match self.selected_entry() {
            Some(entry) if entry.kind != EntryKind::File => entry.path.clone(),
            Some(entry) => entry
                .path
                .parent()
                .map_or_else(|| self.root.clone(), Path::to_path_buf),
            None => self.root.clone(),
        }
    }

    /// Opens the folders holding `path` and selects it; false when it isn't in the tree
    /// (outside the root, hidden, or gone).
    pub fn reveal(&mut self, path: &Path) -> bool {
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return false;
        };
        let parts: Vec<_> = relative.components().collect();
        let mut current = self.root.clone();
        for (index, part) in parts.iter().enumerate() {
            current.push(part);
            let Some(row) = self.entries.iter().position(|entry| entry.path == current) else {
                return false;
            };
            let is_last = index + 1 == parts.len();
            if is_last {
                self.selected = row;
            } else if self.entries[row].kind == (EntryKind::Folder { is_expanded: false })
                && self.expand(row).is_err()
            {
                return false;
            }
        }
        !parts.is_empty()
    }

    pub fn select(&mut self, row: usize) {
        if row < self.entries.len() {
            self.selected = row;
        }
    }

    pub fn select_first(&mut self) {
        self.selected = 0;
    }

    pub fn select_last(&mut self) {
        self.selected = self.entries.len().saturating_sub(1);
    }

    /// `l` / Enter on a folder: opens it, or if open, moves into it. On a file: the file to open.
    pub fn open_selected(&mut self) -> io::Result<Option<PathBuf>> {
        let Some(entry) = self.entries.get(self.selected) else {
            return Ok(None);
        };
        match entry.kind {
            EntryKind::File => Ok(Some(entry.path.clone())),
            EntryKind::Folder { is_expanded: false } => {
                self.expand(self.selected)?;
                Ok(None)
            }
            EntryKind::Folder { is_expanded: true } => {
                if self.child_count(self.selected) > 0 {
                    self.selected += 1;
                }
                Ok(None)
            }
        }
    }

    /// Enter on a folder: opens or closes it. On a file: the file to open.
    pub fn toggle_selected(&mut self) -> io::Result<Option<PathBuf>> {
        match self.entries.get(self.selected).map(|entry| entry.kind) {
            Some(EntryKind::Folder { is_expanded: true }) => {
                self.collapse(self.selected);
                Ok(None)
            }
            _ => self.open_selected(),
        }
    }

    /// `h`: closes the selected folder, or else moves to the folder holding the selection.
    pub fn close_selected(&mut self) {
        let Some(entry) = self.entries.get(self.selected) else {
            return;
        };
        if entry.kind == (EntryKind::Folder { is_expanded: true }) {
            self.collapse(self.selected);
            return;
        }
        let depth = entry.depth;
        if let Some(parent) = (0..self.selected)
            .rev()
            .find(|&row| self.entries[row].depth < depth)
        {
            self.selected = parent;
        }
    }

    /// After files changed in a shown folder: reads them again and says whether rows changed.
    pub fn take_changes(&mut self) -> bool {
        let Some(watch) = &mut self.watch else {
            return false;
        };
        if watch.take().is_empty() {
            return false;
        }
        // a folder that can't be read any more keeps its rows until the next change
        self.reload().unwrap_or(false)
    }

    /// Reads the shown folders again (files added or removed outside yked), keeping open
    /// folders open and the selection on the same path, or on its row if that path went.
    /// Returns whether any row changed.
    pub fn reload(&mut self) -> io::Result<bool> {
        let open: HashSet<PathBuf> = self.open_folders().collect();
        let selected = self
            .entries
            .get(self.selected)
            .map(|entry| entry.path.clone());
        let mut entries = read_folder(&self.root, &self.root, 0, self.filter)?;
        let mut row = 0;
        while row < entries.len() {
            let entry = &entries[row];
            if open.contains(&entry.path)
                && let Ok(children) =
                    read_folder(&self.root, &entry.path, entry.depth + 1, self.filter)
            {
                entries[row].kind = EntryKind::Folder { is_expanded: true };
                entries.splice(row + 1..row + 1, children);
            }
            row += 1;
        }
        let is_changed = entries != self.entries;
        self.entries = entries;
        let last = self.entries.len().saturating_sub(1);
        self.selected = selected
            .and_then(|path| self.entries.iter().position(|entry| entry.path == path))
            .unwrap_or(self.selected.min(last));
        self.follow_shown_folders();
        Ok(is_changed)
    }

    /// The open folders' paths.
    fn open_folders(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.entries
            .iter()
            .filter(|entry| entry.kind == (EntryKind::Folder { is_expanded: true }))
            .map(|entry| entry.path.clone())
    }

    /// Watches the root and the open folders, and no others.
    fn follow_shown_folders(&mut self) {
        let mut shown: HashSet<PathBuf> = self.open_folders().collect();
        shown.insert(self.root.clone());
        if let Some(watch) = &mut self.watch {
            watch.follow(&shown);
        }
    }

    fn expand(&mut self, row: usize) -> io::Result<()> {
        let entry = &self.entries[row];
        let children = read_folder(&self.root, &entry.path, entry.depth + 1, self.filter)?;
        self.entries[row].kind = EntryKind::Folder { is_expanded: true };
        self.entries.splice(row + 1..row + 1, children);
        self.follow_shown_folders();
        Ok(())
    }

    fn collapse(&mut self, row: usize) {
        let children = self.child_count(row);
        self.entries.drain(row + 1..row + 1 + children);
        self.entries[row].kind = EntryKind::Folder { is_expanded: false };
        self.follow_shown_folders();
    }

    /// Rows below `row` that are inside it, at any depth.
    fn child_count(&self, row: usize) -> usize {
        let depth = self.entries[row].depth;
        self.entries[row + 1..]
            .iter()
            .take_while(|entry| entry.depth > depth)
            .count()
    }
}

/// A folder's contents that `filter` lets through: folders first, then files, each by name
/// ignoring case. Entries the filter only lets through because `H` / `I` are on are marked.
fn read_folder(
    root: &Path,
    folder: &Path,
    depth: usize,
    filter: FileFilter,
) -> io::Result<Vec<Entry>> {
    // a folder that can't be read is an error, not an empty folder
    std::fs::read_dir(folder)?;
    // what the filter shows with `I` off: what is missing from that walk is git-ignored
    let plain: HashSet<PathBuf> = if filter.shows_ignored {
        FileFilter {
            shows_ignored: false,
            ..filter
        }
        .walk(folder)
        .max_depth(Some(1))
        .build()
        .flatten()
        .filter(|item| item.depth() == 1)
        .map(|item| item.into_path())
        .collect()
    } else {
        HashSet::new()
    };
    let mut entries: Vec<Entry> = filter
        .walk(folder)
        .max_depth(Some(1))
        .build()
        .flatten()
        .filter(|item| item.depth() == 1)
        .map(|item| {
            let name = item.file_name().to_string_lossy().into_owned();
            let path = item.into_path();
            // follows symlinks, so a link to a folder opens like one
            let kind = if path.is_dir() {
                EntryKind::Folder { is_expanded: false }
            } else {
                EntryKind::File
            };
            let is_hidden = is_hidden(root, &path);
            let is_ignored = filter.shows_ignored && !is_hidden && !plain.contains(&path);
            Entry {
                path,
                name,
                depth,
                kind,
                is_hidden,
                is_ignored,
            }
        })
        .collect();
    entries.sort_by_key(|entry| (entry.kind == EntryKind::File, entry.name.to_lowercase()));
    Ok(entries)
}

/// Whether `path` sits under the root behind a folder or file whose name starts with a dot.
fn is_hidden(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|relative| {
        relative
            .components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with `src/main.rs`, `src/lib/`, `README.md`, `.git/` and `b.txt`.
    fn sample(name: &str) -> crate::testing::TempDir {
        let root = crate::testing::TempDir::new(&format!("project-{name}"));
        std::fs::create_dir_all(root.join("src/lib")).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        for file in ["src/main.rs", "README.md", "b.txt"] {
            std::fs::write(root.join(file), "").unwrap();
        }
        root
    }

    fn rows(tree: &ProjectTree) -> Vec<String> {
        tree.entries()
            .iter()
            .map(|entry| format!("{}{}", "  ".repeat(entry.depth), entry.name))
            .collect()
    }

    #[test]
    fn hidden_and_ignored_entries_are_marked_when_shown() {
        let root = sample("marks");
        std::fs::write(root.join(".env"), "").unwrap();
        std::fs::create_dir_all(root.join(".config")).unwrap();
        std::fs::write(root.join(".config/app.conf"), "").unwrap();
        std::fs::write(root.join(".gitignore"), "build/\n").unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();

        let mut tree = ProjectTree::open(&root).unwrap();
        fn entry<'a>(tree: &'a ProjectTree, name: &str) -> &'a Entry {
            tree.entries()
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| panic!("{name} is in the tree: {}", rows(tree).join(", ")))
        }
        // left out at first
        assert!(!rows(&tree).iter().any(|row| row.contains(".env")));

        tree.set_filter(FileFilter {
            shows_hidden: true,
            shows_ignored: true,
        })
        .unwrap();
        assert!(entry(&tree, ".env").is_hidden);
        assert!(entry(&tree, ".config").is_hidden);
        // inside a hidden folder too, once it is opened
        assert!(tree.reveal(&root.join(".config/app.conf")));
        assert!(entry(&tree, "app.conf").is_hidden);
        assert!(entry(&tree, "build").is_ignored);
        assert!(!entry(&tree, "build").is_hidden);
        let plain = entry(&tree, "README.md");
        assert!(!plain.is_hidden && !plain.is_ignored);
        // hidden wins where a file is both
        assert!(entry(&tree, ".gitignore").is_hidden);
        assert!(!entry(&tree, ".gitignore").is_ignored);
    }

    #[test]
    fn revealing_a_file_opens_its_folders_and_selects_it() {
        let root = sample("reveal");
        let mut tree = ProjectTree::open(&root).unwrap();
        let root = tree.root().to_path_buf();
        assert!(tree.reveal(&root.join("src/main.rs")));
        assert_eq!(
            rows(&tree),
            ["src", "  lib", "  main.rs", "b.txt", "README.md"]
        );
        assert_eq!(tree.selected(), 2);
        // where `a` makes a file: beside a file, inside a folder
        assert_eq!(tree.folder_for_new(), root.join("src"));
        tree.select(0);
        assert_eq!(tree.folder_for_new(), root.join("src"));
        tree.select(3);
        assert_eq!(tree.folder_for_new(), root);
        // hidden, outside or gone: not in the tree
        assert!(!tree.reveal(&root.join(".git")));
        assert!(!tree.reveal(Path::new("/elsewhere/x")));
        assert!(!tree.reveal(&root.join("src/gone.rs")));
        assert_eq!(tree.selected(), 3, "the selection stays");
    }

    #[test]
    fn folders_come_first_and_git_is_hidden() {
        let root = sample("order");
        let tree = ProjectTree::open(&root).unwrap();
        assert_eq!(rows(&tree), ["src", "b.txt", "README.md"]);
    }

    #[test]
    fn the_settings_folder_is_a_plain_hidden_folder() {
        let root = sample("yked-folder");
        std::fs::create_dir_all(root.join(".yked")).unwrap();
        let mut tree = ProjectTree::open(&root).unwrap();
        // left out like any dot-folder, and shown by H like one: the commit dialog shows it
        // as an untracked file, so the tree must not hide it for good
        assert!(!rows(&tree).contains(&".yked".to_string()));
        tree.set_filter(FileFilter {
            shows_hidden: true,
            shows_ignored: false,
        })
        .unwrap();
        assert!(rows(&tree).contains(&".yked".to_string()));
    }

    #[test]
    fn hidden_and_ignored_files_are_left_out_until_the_filter_lets_them_in() {
        let root = sample("filter");
        std::fs::write(root.join(".env"), "").unwrap();
        std::fs::write(root.join(".gitignore"), "*.txt\n").unwrap();
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.open_selected().unwrap(); // src open
        assert_eq!(rows(&tree), ["src", "  lib", "  main.rs", "README.md"]);
        let everything = FileFilter {
            shows_hidden: true,
            shows_ignored: true,
        };
        tree.set_filter(everything).unwrap();
        assert_eq!(tree.filter(), everything);
        assert_eq!(
            rows(&tree),
            [
                "src",
                "  lib",
                "  main.rs",
                ".env",
                ".gitignore",
                "b.txt",
                "README.md"
            ],
            "open folders stay open; .git is never shown"
        );
    }

    #[test]
    fn folders_open_and_close() {
        let root = sample("expand");
        let mut tree = ProjectTree::open(&root).unwrap();
        assert_eq!(tree.open_selected().unwrap(), None);
        assert_eq!(
            rows(&tree),
            ["src", "  lib", "  main.rs", "b.txt", "README.md"]
        );

        // `l` again moves into the open folder; `h` on a file goes back to its folder
        tree.open_selected().unwrap();
        assert_eq!(tree.selected(), 1);
        tree.move_by(1);
        tree.close_selected();
        assert_eq!(tree.selected(), 0);
        tree.close_selected();
        assert_eq!(rows(&tree), ["src", "b.txt", "README.md"]);
    }

    #[test]
    fn opening_a_file_hands_back_its_path() {
        let root = sample("file");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.select_last();
        let opened = tree.open_selected().unwrap().unwrap();
        assert_eq!(opened, root.join("README.md"));
    }

    #[test]
    fn enter_toggles_folders() {
        let root = sample("toggle");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.toggle_selected().unwrap();
        assert_eq!(tree.entries().len(), 5);
        tree.toggle_selected().unwrap();
        assert_eq!(tree.entries().len(), 3);
    }

    #[test]
    fn reloading_shows_files_added_and_removed_outside() {
        let root = sample("reload");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.open_selected().unwrap(); // src open
        tree.select_last(); // README.md
        std::fs::create_dir_all(root.join("docs/guides")).unwrap();
        std::fs::write(root.join("src/new.rs"), "").unwrap();
        std::fs::remove_file(root.join("b.txt")).unwrap();
        assert!(tree.reload().unwrap());
        assert_eq!(
            rows(&tree),
            ["docs", "src", "  lib", "  main.rs", "  new.rs", "README.md"],
            "open folders stay open"
        );
        assert_eq!(
            tree.entries()[tree.selected()].name,
            "README.md",
            "same file selected"
        );
        assert!(!tree.reload().unwrap(), "nothing changed");

        // the selected file gone: the selection stays on its row
        tree.select(4);
        std::fs::remove_file(root.join("src/new.rs")).unwrap();
        tree.reload().unwrap();
        assert_eq!(tree.selected(), 4);
    }

    #[test]
    fn the_tree_notices_changes_in_the_folders_it_shows() {
        let root = sample("watch");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.open_selected().unwrap(); // src open, so it is watched too
        let wait_for = |tree: &mut ProjectTree, name: &str| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while std::time::Instant::now() < deadline {
                tree.take_changes();
                if rows(tree).iter().any(|row| row.trim() == name) {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            false
        };
        std::fs::create_dir_all(root.join("docs")).unwrap();
        assert!(wait_for(&mut tree, "docs"), "{:?}", rows(&tree));
        std::fs::write(root.join("src/added.rs"), "").unwrap();
        assert!(wait_for(&mut tree, "added.rs"), "{:?}", rows(&tree));
    }

    #[test]
    fn an_open_folder_deleted_and_made_again_is_still_watched() {
        let root = sample("watch-again");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.open_selected().unwrap(); // src
        let pause = || std::thread::sleep(std::time::Duration::from_millis(300));
        for (round, name) in ["one.rs", "two.rs"].into_iter().enumerate() {
            // both at once, as a checkout or a build does, so the tree never sees it gone
            if round == 0 {
                std::fs::remove_dir_all(root.join("src")).unwrap();
            } else {
                std::fs::rename(root.join("src"), root.join("old")).unwrap();
            }
            std::fs::create_dir(root.join("src")).unwrap();
            pause();
            tree.take_changes();
            pause();
            tree.take_changes();
            std::fs::write(root.join("src").join(name), "").unwrap();
            pause();
            tree.take_changes();
            let rows = rows(&tree);
            assert!(rows.iter().any(|row| row.trim() == name), "{rows:?}");
        }
    }

    #[test]
    fn reading_the_folders_it_shows_is_not_a_change() {
        // reading a folder opens it, which the watcher hears of; if that counted, every reload
        // would cause the next one, forever
        let root = sample("quiet");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.open_selected().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
        let changes = |tree: &ProjectTree| tree.watch.as_ref().unwrap().changes.try_iter().count();
        changes(&tree);
        tree.reload().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert_eq!(changes(&tree), 0);
    }

    #[test]
    fn moving_stops_at_the_ends() {
        let root = sample("move");
        let mut tree = ProjectTree::open(&root).unwrap();
        tree.move_by(-5);
        assert_eq!(tree.selected(), 0);
        tree.move_by(50);
        assert_eq!(tree.selected(), 2);
    }
}
