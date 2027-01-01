//! Find in Files (Search Everywhere's Text tab) and Replace in Files: a text search across the
//! project, run on background threads so typing never waits for it. Results stream in as files
//! are searched, kept in path order; a new query cancels the old search.

use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use ignore::WalkState;
use regex::{Regex, RegexBuilder};

use crate::graphics::payload;
use crate::popup::QueryInput;
use crate::project::FileFilter;
use crate::syntax::{Language, Syntax};
use crate::text::Buffer;
use crate::text::moved_within;

/// Stop after this many matches; more aren't worth reading through.
const MAX_MATCHES: usize = 1000;
/// Lines longer than this are cut when shown.
const MAX_LINE_CHARS: usize = 400;
/// A file with a zero byte in its first this-many bytes is taken to be binary.
const BINARY_CHECK_BYTES: usize = 8 * 1024;
/// A larger file is not read just to preview it while moving through a list.
const MAX_PREVIEW_BYTES: u64 = 512 * 1024;

/// How the query is read, toggled by the Cc, W and .* buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Exact case; otherwise smart case (exact only when the query has a capital).
    pub match_case: bool,
    pub whole_words: bool,
    pub regex: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextMatch {
    pub path: PathBuf,
    /// Relative to the project root, with `/` between folders.
    pub relative: String,
    /// Zero-based line, and the match's char columns on it.
    pub line: usize,
    pub start: usize,
    pub end: usize,
    /// The whole line (cut if very long).
    pub text: String,
}

/// The selected match's file, loaded with its highlighting for the preview.
pub struct Preview {
    pub path: PathBuf,
    pub buffer: Buffer,
    pub syntax: Option<Syntax>,
}

impl Preview {
    /// `path` as the editor shows it: `open_texts`' unsaved text, or the file on disk; or why
    /// there is nothing to show.
    pub fn load(path: &Path, open_texts: &OpenTexts) -> Result<Self, &'static str> {
        if payload::opens_as_an_image_tab(path) {
            return Err("An image");
        }
        let buffer = match open_texts.get(path) {
            Some(text) => Buffer::from_text(text),
            None => {
                let size = std::fs::metadata(path).map_or(0, |metadata| metadata.len());
                if size > MAX_PREVIEW_BYTES {
                    return Err("Too large to preview");
                }
                if file_lines(path).is_none() {
                    return Err("Not a text file");
                }
                Buffer::open(path).map_err(|_| "Not a text file")?
            }
        };
        let syntax =
            Language::for_path(path).and_then(|language| Syntax::new(language, &buffer).ok());
        Ok(Self {
            path: path.to_path_buf(),
            buffer,
            syntax,
        })
    }
}

/// Which input keys go to, in Replace in Files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Query,
    Replacement,
}

/// What the search threads send back.
enum Message {
    File { matches: Vec<TextMatch> },
    Done,
}

pub struct FindInFiles {
    root: PathBuf,
    /// The folder the Directory scope searches (the active file's), if there is one.
    directory: Option<PathBuf>,
    is_in_directory: bool,
    /// `Ctrl+A` waits for a yes before it replaces everything.
    pub is_confirming: bool,
    filter: FileFilter,
    query: String,
    /// The cursor's char offset into the query.
    query_cursor: usize,
    /// What matches become, in Replace in Files; `None` when only finding.
    replacement: Option<String>,
    /// The cursor's char offset into the replacement.
    replacement_cursor: usize,
    field: Field,
    options: Options,
    /// The query as compiled for the current search.
    regex: Option<Regex>,
    matches: Vec<TextMatch>,
    files_with_matches: usize,
    error: Option<String>,
    is_searching: bool,
    selected: usize,
    /// The first result shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    receiver: Option<Receiver<Message>>,
    /// Tells the running search to stop.
    cancel: Arc<AtomicBool>,
    /// Kept until the selection moves to another file.
    preview: RefCell<Option<Preview>>,
    /// The text of files open with unsaved changes (by full path), searched instead of the
    /// copy on disk, so results show what the editor shows.
    open_texts: Arc<HashMap<PathBuf, String>>,
}

/// The matches to replace in one file: by line, the char columns they start at, rising.
pub type Wanted = BTreeMap<usize, Vec<usize>>;

/// Unsaved text of open files, by full path.
pub type OpenTexts = HashMap<PathBuf, String>;

impl FindInFiles {
    /// Find in Files over `root`, through what `filter` lets through; `directory` is what the
    /// Directory scope searches.
    pub fn open(root: &Path, directory: Option<PathBuf>, filter: FileFilter) -> Self {
        Self {
            root: root.to_path_buf(),
            directory,
            filter,
            is_in_directory: false,
            is_confirming: false,
            query: String::new(),
            query_cursor: 0,
            replacement: None,
            replacement_cursor: 0,
            field: Field::Query,
            options: Options::default(),
            regex: None,
            matches: Vec::new(),
            files_with_matches: 0,
            error: None,
            is_searching: false,
            selected: 0,
            scroll: Cell::new(0),
            receiver: None,
            cancel: Arc::new(AtomicBool::new(false)),
            preview: RefCell::new(None),
            open_texts: Arc::new(HashMap::new()),
        }
    }

    /// What open files hold right now, for the next search (and the one after a replace).
    pub fn set_open_texts(&mut self, texts: OpenTexts) {
        self.open_texts = Arc::new(texts);
        self.preview.replace(None);
    }

    /// Replace in Files: the same, with a field for what matches become.
    pub fn open_replace(root: &Path, directory: Option<PathBuf>, filter: FileFilter) -> Self {
        let mut find = Self::open(root, directory, filter);
        find.replacement = Some(String::new());
        find
    }

    pub fn replacement(&self) -> Option<&str> {
        self.replacement.as_deref()
    }

    pub fn field(&self) -> Field {
        self.field
    }

    /// Tab in Replace in Files: the other input.
    pub fn next_field(&mut self) {
        if self.replacement.is_some() {
            self.field = match self.field {
                Field::Query => Field::Replacement,
                Field::Replacement => Field::Query,
            };
        }
    }

    /// The Directory scope's folder relative to the project, while that scope is on.
    pub fn directory_scope(&self) -> Option<String> {
        let directory = self.directory.as_ref().filter(|_| self.is_in_directory)?;
        let relative = directory.strip_prefix(&self.root).unwrap_or(directory);
        Some(relative.to_string_lossy().into_owned())
    }

    /// Whether the Directory scope is one file (`<Space>sb`) rather than a folder.
    pub fn is_file_scope(&self) -> bool {
        self.directory.as_ref().is_some_and(|path| path.is_file())
    }

    pub fn has_directory(&self) -> bool {
        self.directory.is_some()
    }

    /// Ctrl-D: between the whole project and the active file's folder.
    pub fn toggle_directory(&mut self) {
        if self.directory.is_some() {
            self.is_in_directory = !self.is_in_directory;
            self.restart();
        }
    }

    /// Search Everywhere's Text tab: takes the query typed on another tab.
    pub fn set_query(&mut self, query: &str) {
        if self.query != query {
            self.query = query.to_string();
            // the typed query arrives whole: the cursor sits at its end
            self.query_cursor = self.query.chars().count();
            self.restart();
        }
    }

    /// The selected match's line as `Ctrl+R` would leave it, once a replacement is being typed.
    pub fn replaced_selection(&self) -> Option<String> {
        let is_typing = self.field == Field::Replacement;
        if self.replacement()?.is_empty() && !is_typing {
            return None;
        }
        let found = self.selected_match()?;
        let (replaced, _) = self.replace_line(&found.text, &[found.start])?;
        Some(replaced)
    }

    /// The `wanted` lines as they become, given what each holds now (`line_at`; a line that
    /// went since the search has no match any more), and how many matches that replaces.
    pub fn replace_lines<'a>(
        &self,
        wanted: &Wanted,
        line_at: impl Fn(usize) -> Option<Cow<'a, str>>,
    ) -> (Vec<(usize, String)>, usize) {
        let mut count = 0;
        let changes = wanted
            .iter()
            .filter_map(|(&line, at)| {
                let (replaced, matches) = self.replace_line(&line_at(line)?, at)?;
                count += matches;
                Some((line, replaced))
            })
            .collect();
        (changes, count)
    }

    /// `line` with the query's matches that start at the char columns `at` (in rising order)
    /// replaced, and how many those were: only listed matches change, so a line with more of
    /// them than are listed keeps the rest. `None` when nothing would change (or not in Replace
    /// in Files).
    fn replace_line(&self, line: &str, at: &[usize]) -> Option<(String, usize)> {
        let (regex, replacement) = (self.regex.as_ref()?, self.replacement.as_deref()?);
        let expand = |captures: &regex::Captures, into: &mut String| {
            if self.options.regex {
                captures.expand(replacement, into);
            } else {
                into.push_str(replacement);
            }
        };
        let mut wanted = at.iter().copied().peekable();
        let mut replaced = String::new();
        let (mut copied, mut count) = (0, 0);
        // the char column of the byte `counted_to`
        let (mut column, mut counted_to) = (0, 0);
        for captures in regex.captures_iter(line) {
            if wanted.peek().is_none() {
                break;
            }
            let found = captures.get(0).expect("a match has a whole");
            column += line[counted_to..found.start()].chars().count();
            counted_to = found.start();
            while wanted.next_if(|&start| start < column).is_some() {}
            if found.is_empty() || wanted.next_if_eq(&column).is_none() {
                continue;
            }
            replaced.push_str(&line[copied..found.start()]);
            expand(&captures, &mut replaced);
            copied = found.end();
            count += 1;
        }
        if count == 0 {
            return None;
        }
        replaced.push_str(&line[copied..]);
        Some((replaced, count))
    }

    /// Searches again (after replacing, so the results show what is left).
    pub fn refresh(&mut self) {
        self.preview.replace(None);
        self.restart();
    }

    /// The selected match's file, loaded (and parsed) only when the selection reaches a new one.
    pub fn preview(&self) -> Option<Ref<'_, Preview>> {
        let found = self.selected_match()?;
        let is_stale = self
            .preview
            .borrow()
            .as_ref()
            .is_none_or(|preview| preview.path != found.path);
        if is_stale {
            // the text that was searched
            let unsaved = (!self.open_texts.is_empty())
                .then(|| found.path.canonicalize().ok())
                .flatten()
                .and_then(|full| self.open_texts.get(&full));
            let buffer = match unsaved {
                Some(text) => Buffer::from_text(text),
                None => Buffer::open(&found.path).ok()?,
            };
            let syntax = Language::for_path(&found.path)
                .and_then(|language| Syntax::new(language, &buffer).ok());
            *self.preview.borrow_mut() = Some(Preview {
                path: found.path.clone(),
                buffer,
                syntax,
            });
        }
        Ref::filter_map(self.preview.borrow(), Option::as_ref).ok()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn options(&self) -> Options {
        self.options
    }

    pub fn matches(&self) -> &[TextMatch] {
        &self.matches
    }

    pub fn files_with_matches(&self) -> usize {
        self.files_with_matches
    }

    /// Why the query isn't a valid pattern, in regex mode.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn is_searching(&self) -> bool {
        self.is_searching
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_match(&self) -> Option<&TextMatch> {
        self.matches.get(self.selected)
    }

    pub fn toggle(&mut self, change: impl FnOnce(&mut Options)) {
        change(&mut self.options);
        self.restart();
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.matches.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.matches.len() {
            self.selected = row;
        }
    }

    /// Takes in what the search threads found since the last call.
    pub fn poll(&mut self) {
        let Some(receiver) = self.receiver.take() else {
            return;
        };
        loop {
            match receiver.try_recv() {
                Ok(Message::File { matches }) => self.add_file(matches),
                Ok(Message::Done) | Err(TryRecvError::Disconnected) => {
                    self.is_searching = false;
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.receiver = Some(receiver);
                    return;
                }
            }
        }
    }

    /// Puts a file's matches among the others in path order; the selection stays on its match.
    fn add_file(&mut self, matches: Vec<TextMatch>) {
        self.files_with_matches += 1;
        let room = MAX_MATCHES.saturating_sub(self.matches.len());
        let Some(first) = matches.first().filter(|_| room > 0) else {
            return;
        };
        let at = self
            .matches
            .partition_point(|found| found.relative < first.relative);
        let added = matches.len().min(room);
        if self.selected > 0 && at <= self.selected {
            self.selected += added;
        }
        self.matches.splice(at..at, matches.into_iter().take(room));
    }

    /// Waits for the search to finish (tests only; the app polls instead).
    #[cfg(test)]
    pub fn wait(&mut self) {
        while self.is_searching {
            self.poll();
            std::thread::yield_now();
        }
    }

    /// Stops the running search and starts one for the current query and options.
    fn restart(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.matches.clear();
        self.files_with_matches = 0;
        self.selected = 0;
        self.scroll.set(0);
        self.error = None;
        self.receiver = None;
        self.is_searching = false;
        self.regex = None;
        if self.query.is_empty() {
            return;
        }
        let regex = match pattern(&self.query, self.options) {
            Ok(regex) => regex,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        self.regex = Some(regex.clone());
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Arc::clone(&cancel);
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.is_searching = true;
        let root = self.root.clone();
        let scope = match &self.directory {
            Some(directory) if self.is_in_directory => directory.clone(),
            _ => root.clone(),
        };
        let open_texts = Arc::clone(&self.open_texts);
        let walk = self.filter.walk(&scope);
        std::thread::spawn(move || {
            search(&root, walk, &regex, &open_texts, &cancel, &sender);
            // the popup may be gone; then nobody is listening, which is fine
            let _ = sender.send(Message::Done);
        });
    }
}

impl Drop for FindInFiles {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The query as a regex: literal unless regex mode is on, smart case unless match case is on.
fn pattern(query: &str, options: Options) -> Result<Regex, String> {
    let mut source = if options.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if options.whole_words {
        source = format!(r"\b(?:{source})\b");
    }
    let ignore_case = !options.match_case && !query.chars().any(char::is_uppercase);
    RegexBuilder::new(&source)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|_| format!("Bad pattern: {query}"))
}

/// Typing goes to the input that has focus; a changed query searches again.
impl QueryInput for FindInFiles {
    fn typed(&self) -> &str {
        match (self.field, &self.replacement) {
            (Field::Replacement, Some(replacement)) => replacement,
            _ => &self.query,
        }
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        self.is_confirming = false;
        match (self.field, &mut self.replacement) {
            (Field::Replacement, Some(replacement)) => edit(replacement),
            _ => {
                edit(&mut self.query);
                self.restart();
            }
        }
    }

    fn cursor(&self) -> usize {
        let (stored, text) = match (self.field, &self.replacement) {
            (Field::Replacement, Some(replacement)) => {
                (self.replacement_cursor, replacement.as_str())
            }
            _ => (self.query_cursor, self.query.as_str()),
        };
        stored.min(text.chars().count())
    }

    fn set_cursor(&mut self, at: usize) {
        match (self.field, &mut self.replacement) {
            (Field::Replacement, Some(replacement)) => {
                self.replacement_cursor = at.min(replacement.chars().count());
            }
            _ => self.query_cursor = at.min(self.query.chars().count()),
        }
    }
}

/// Searches every file `walk` goes through (as Search Everywhere lists them) on all cores,
/// sending each file's matches until `cancel` is set, nobody listens, or enough have been found.
fn search(
    root: &Path,
    walk: ignore::WalkBuilder,
    regex: &Regex,
    open_texts: &Arc<OpenTexts>,
    cancel: &Arc<AtomicBool>,
    sender: &Sender<Message>,
) {
    let total = Arc::new(AtomicUsize::new(0));
    walk.build_parallel().run(|| {
        let (root, regex, sender) = (root.to_path_buf(), regex.clone(), sender.clone());
        let (cancel, total) = (Arc::clone(cancel), Arc::clone(&total));
        let open_texts = Arc::clone(open_texts);
        Box::new(move |entry| {
            if cancel.load(Ordering::Relaxed) || total.load(Ordering::Relaxed) >= MAX_MATCHES {
                return WalkState::Quit;
            }
            let Ok(entry) = entry else {
                return WalkState::Continue;
            };
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                return WalkState::Continue;
            }
            let matches = search_file(&root, entry.path(), &regex, &open_texts, &cancel);
            if matches.is_empty() {
                return WalkState::Continue;
            }
            total.fetch_add(matches.len(), Ordering::Relaxed);
            match sender.send(Message::File { matches }) {
                Ok(()) => WalkState::Continue,
                Err(_) => WalkState::Quit,
            }
        })
    });
}

/// Rewrites the file at `path` with the lines that `changes` (line, new text) makes of its
/// text, keeping each line's ending. The file is read and written through one handle, and not
/// written when another program changed or replaced it meanwhile: the new lines were made from
/// what it held before.
pub fn rewrite_lines(
    path: &Path,
    changes: impl FnOnce(&str) -> Vec<(usize, String)>,
) -> io::Result<()> {
    let mut file = File::options().read(true).write(true).open(path)?;
    let text = whole_text(&mut file)?;
    let changes = changes(&text);
    if changes.is_empty() {
        return Ok(());
    }
    let rewritten = with_lines(&text, &changes);
    if whole_text(&mut file)? != text || !is_at(&file, path) {
        return Err(io::Error::other("changed while replacing"));
    }
    let written = write_whole(&mut file, &rewritten);
    if written.is_err() {
        // half a file (a full disk) is worse than the old one; the error is the first one
        let _ = write_whole(&mut file, &text);
    }
    written
}

/// All that the open `file` holds.
fn whole_text(file: &mut File) -> io::Result<String> {
    let mut text = String::new();
    file.rewind()?;
    file.read_to_string(&mut text)?;
    Ok(text)
}

/// Makes `text` all that the open `file` holds.
fn write_whole(file: &mut File, text: &str) -> io::Result<()> {
    file.set_len(0)?;
    file.rewind()?;
    io::Write::write_all(file, text.as_bytes())
}

/// Whether the open `file` is still the one at `path`, not one saved into its place.
fn is_at(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |metadata: std::fs::Metadata| (metadata.dev(), metadata.ino());
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(open), Ok(there)) => id(open) == id(there),
        _ => false,
    }
}

/// `text` with the lines of `changes` (line, new text, by rising line), each keeping its ending.
fn with_lines(text: &str, changes: &[(usize, String)]) -> String {
    let mut changes = changes.iter().peekable();
    let mut rewritten = String::with_capacity(text.len());
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let content = line.trim_end_matches(['\n', '\r']);
        match changes.next_if(|(changed, _)| *changed == index) {
            Some((_, new)) => {
                rewritten.push_str(new);
                rewritten.push_str(&line[content.len()..]);
            }
            None => rewritten.push_str(line),
        }
    }
    rewritten
}

/// The matches in one text file (its unsaved text if it is open); none for binary or
/// unreadable files.
fn search_file(
    root: &Path,
    path: &Path,
    regex: &Regex,
    open_texts: &OpenTexts,
    cancel: &AtomicBool,
) -> Vec<TextMatch> {
    let unsaved = (!open_texts.is_empty())
        .then(|| path.canonicalize().ok())
        .flatten()
        .and_then(|full| open_texts.get(&full));
    let lines: Box<dyn Iterator<Item = std::io::Result<Cow<'_, str>>>> = match unsaved {
        Some(text) => Box::new(text.lines().map(|line| Ok(Cow::Borrowed(line)))),
        None => Box::new(
            file_lines(path)
                .into_iter()
                .flatten()
                .map(|line| line.map(Cow::Owned)),
        ),
    };
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let mut matches = Vec::new();
    for (line, content) in lines.enumerate() {
        let Ok(content) = content else { break };
        // no more than are shown, and none for a search given up
        if matches.len() >= MAX_MATCHES || cancel.load(Ordering::Relaxed) {
            break;
        }
        let left = MAX_MATCHES - matches.len();
        let found_here = regex.find_iter(&content).filter(|found| !found.is_empty());
        for found in found_here.take(left) {
            let start = content[..found.start()].chars().count();
            let end = start + found.as_str().chars().count();
            matches.push(TextMatch {
                path: path.to_path_buf(),
                relative: relative.clone(),
                line,
                start,
                end,
                text: content.chars().take(MAX_LINE_CHARS).collect(),
            });
        }
    }
    matches
}

/// A text file's lines read one at a time, so a large file costs no whole copy; lossy, as a
/// whole read was.
struct FileLines {
    reader: BufReader<File>,
    line: Vec<u8>,
}

impl Iterator for FileLines {
    type Item = std::io::Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        self.line.clear();
        match self.reader.read_until(b'\n', &mut self.line) {
            Ok(0) => None,
            Ok(_) => {
                let text = String::from_utf8_lossy(&self.line);
                let text = text.strip_suffix('\n').unwrap_or(&text);
                Some(Ok(text.strip_suffix('\r').unwrap_or(text).to_string()))
            }
            Err(error) => Some(Err(error)),
        }
    }
}

/// The file on disk as lines; `None` when it is unreadable or its first bytes look binary.
fn file_lines(path: &Path) -> Option<FileLines> {
    let mut file = File::open(path).ok()?;
    let mut head = Vec::new();
    file.by_ref()
        .take(BINARY_CHECK_BYTES as u64)
        .read_to_end(&mut head)
        .ok()?;
    if head.contains(&0) {
        return None;
    }
    // the head bytes are part of the first line, so start over from the front
    file.seek(SeekFrom::Start(0)).ok()?;
    Some(FileLines {
        reader: BufReader::new(file),
        line: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> crate::testing::TempDir {
        let root = crate::testing::TempDir::new(&format!("find-{name}"));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join(".gitignore"), "target/\n").unwrap();
        std::fs::write(
            root.join("src/main.rs"),
            "fn main() {\n    let total = sum(1);\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/sum.rs"),
            "pub fn sum(x: u8) -> u8 { x }\n// Sum of things\n",
        )
        .unwrap();
        std::fs::write(root.join("target/out.rs"), "fn sum() {}\n").unwrap();
        std::fs::write(root.join("image.bin"), [0u8, 1, 2, b's', b'u', b'm']).unwrap();
        root
    }

    fn found(root: &Path, query: &str, options: Options) -> Vec<(String, usize, usize, usize)> {
        let mut find = FindInFiles::open(root, None, FileFilter::default());
        find.toggle(|current| *current = options);
        for c in query.chars() {
            find.type_char(c);
        }
        find.wait();
        find.matches()
            .iter()
            .map(|found| (found.relative.clone(), found.line, found.start, found.end))
            .collect()
    }

    #[test]
    fn finds_text_in_files_but_not_ignored_or_binary_ones() {
        let root = project("plain");
        assert_eq!(
            found(&root, "sum", Options::default()),
            [
                ("src/main.rs".to_string(), 1, 16, 19),
                ("src/sum.rs".to_string(), 0, 7, 10),
                ("src/sum.rs".to_string(), 1, 3, 6),
            ]
        );
    }

    #[test]
    fn a_match_beyond_the_binary_check_bytes_is_found() {
        let root = project("long-line");
        std::fs::write(
            root.join("src/long.rs"),
            format!("{}needle\n", "x".repeat(BINARY_CHECK_BYTES)),
        )
        .unwrap();
        // the head bytes read for the binary check must not skip the line they belong to
        assert_eq!(
            found(&root, "needle", Options::default()),
            [(
                "src/long.rs".to_string(),
                0,
                BINARY_CHECK_BYTES,
                BINARY_CHECK_BYTES + 6
            )]
        );
    }

    #[test]
    fn hidden_files_are_searched_only_when_the_filter_lets_them_in() {
        let root = project("hidden");
        std::fs::write(root.join(".env"), "sum=1\n").unwrap();
        let search = |filter| {
            let mut find = FindInFiles::open(&root, None, filter);
            for c in "sum=".chars() {
                find.type_char(c);
            }
            find.wait();
            find.matches().len()
        };
        assert_eq!(search(FileFilter::default()), 0);
        let hidden = FileFilter {
            shows_hidden: true,
            ..FileFilter::default()
        };
        assert_eq!(search(hidden), 1);
    }

    #[test]
    fn options_change_what_matches() {
        let root = project("options");
        let match_case = Options {
            match_case: true,
            ..Options::default()
        };
        assert_eq!(found(&root, "sum", match_case).len(), 2);
        // a capital turns smart case exact
        assert_eq!(found(&root, "Sum", Options::default()).len(), 1);
        let whole = Options {
            whole_words: true,
            ..Options::default()
        };
        assert_eq!(found(&root, "tot", whole).len(), 0);
        let regex = Options {
            regex: true,
            ..Options::default()
        };
        assert_eq!(found(&root, r"fn \w+\(", regex).len(), 2);
        // a literal query keeps its brackets
        assert_eq!(found(&root, "sum(", Options::default()).len(), 2);
    }

    #[test]
    fn unsaved_text_of_open_files_is_searched_instead_of_the_disk() {
        let root = project("unsaved");
        let mut find = FindInFiles::open(&root, None, FileFilter::default());
        let main = root.join("src/main.rs");
        find.set_open_texts(HashMap::from([(main, "fn renamed() {}\n".to_string())]));
        for c in "renamed".chars() {
            find.type_char(c);
        }
        find.wait();
        assert_eq!(find.matches().len(), 1);
        assert_eq!(find.matches()[0].relative, "src/main.rs");
    }

    #[test]
    fn the_directory_scope_searches_one_folder() {
        let root = project("scope");
        let mut find = FindInFiles::open(&root, Some(root.join("src")), FileFilter::default());
        for c in "fn".chars() {
            find.type_char(c);
        }
        find.wait();
        assert_eq!(find.files_with_matches(), 2);
        let mut only_docs =
            FindInFiles::open(&root, Some(root.join("target")), FileFilter::default());
        only_docs.toggle_directory();
        assert_eq!(only_docs.directory_scope().as_deref(), Some("target"));
        for c in "fn".chars() {
            only_docs.type_char(c);
        }
        only_docs.wait();
        // choosing a folder searches it, even one .gitignore leaves out of the project
        assert_eq!(only_docs.matches().len(), 1);
        let mut no_folder = FindInFiles::open(&root, None, FileFilter::default());
        no_folder.toggle_directory();
        assert_eq!(no_folder.directory_scope(), None);
    }

    fn replacer(query: &str, replacement: &str, options: Options) -> FindInFiles {
        let mut find = FindInFiles::open_replace(Path::new("."), None, FileFilter::default());
        find.toggle(|current| *current = options);
        for c in query.chars() {
            find.type_char(c);
        }
        find.next_field();
        for c in replacement.chars() {
            find.type_char(c);
        }
        find
    }

    /// `line` with the matches starting at the char columns `at` replaced.
    fn replaced_at(find: &FindInFiles, line: &str, at: &[usize]) -> Option<String> {
        find.replace_line(line, at).map(|(replaced, _)| replaced)
    }

    #[test]
    fn replacements_are_literal_unless_in_regex_mode() {
        let literal = replacer("a.b", "$1x", Options::default());
        assert_eq!(literal.query(), "a.b");
        assert_eq!(literal.replacement(), Some("$1x"));
        assert_eq!(
            replaced_at(&literal, "a.b axb a.b", &[0, 8]).as_deref(),
            Some("$1x axb $1x")
        );
        assert_eq!(
            replaced_at(&literal, "a.b axb a.b", &[8]).as_deref(),
            Some("a.b axb $1x")
        );
        assert_eq!(replaced_at(&literal, "nothing", &[0]), None);

        let regex = Options {
            regex: true,
            ..Options::default()
        };
        let groups = replacer(r"(\w+)=(\w+)", "$2=$1", regex);
        assert_eq!(
            replaced_at(&groups, "a=b, c=d", &[0, 5]).as_deref(),
            Some("b=a, d=c")
        );
        let finder = FindInFiles::open(Path::new("."), None, FileFilter::default());
        assert_eq!(replaced_at(&finder, "anything", &[0]), None);
    }

    /// The examples `:help` gives for Find and Replace in Files.
    #[test]
    fn the_help_examples_hold() {
        let finds = |query: &str, options: Options, line: &str| {
            pattern(query, options).unwrap().is_match(line)
        };
        let plain = Options::default();
        // smart case; Cc makes it exact
        assert!(finds("foo", plain, "Foo"));
        assert!(!finds("Foo", plain, "foo"));
        let exact = Options {
            match_case: true,
            ..plain
        };
        assert!(!finds("foo", exact, "Foo"));
        // whole words
        let whole = Options {
            whole_words: true,
            ..plain
        };
        assert!(finds("id", whole, "let id = 1"));
        assert!(!finds("id", whole, "idle uid"));
        // without regex, every char is searched as typed
        assert!(finds("a.b(", plain, "x = a.b(1)"));
        assert!(!finds("a.b(", plain, "axb("));
        // regex
        let regex = Options {
            regex: true,
            ..plain
        };
        assert!(finds(r"^\s*//", regex, "    // note"));
        assert!(!finds(r"^\s*//", regex, "x // note"));
        assert!(finds("colou?r", regex, "color") && finds("colou?r", regex, "colour"));
        assert!(finds(r"\d{3,}", regex, "id 1234") && !finds(r"\d{3,}", regex, "id 12"));
        assert!(finds("(foo|bar)Id", regex, "barId"));
        assert!(finds(r"\.unwrap\(\)", regex, "x.unwrap()"));
        assert!(pattern(r"a(?=b)", regex).is_err(), "no lookarounds");
        // replacement groups: ${1}x when a letter follows, $$ for a dollar
        let replaced = |query: &str, replacement: &str, line: &str| {
            replaced_at(&replacer(query, replacement, regex), line, &[0])
        };
        assert_eq!(
            replaced(r"(\w+)=(\w+)", "$2=$1", "a=b").as_deref(),
            Some("b=a")
        );
        assert_eq!(replaced(r"(\w+)", "${1}x", "ab").as_deref(), Some("abx"));
        assert_eq!(replaced(r"(\w+)", "$1x", "ab").as_deref(), Some(""));
        assert_eq!(replaced(r"(\w+)", "$$$0", "ab").as_deref(), Some("$ab"));
        assert_eq!(
            replaced(r"(?<key>\w+)", "<${key}>", "ab").as_deref(),
            Some("<ab>")
        );
    }

    #[test]
    fn rewriting_lines_keeps_their_endings() {
        let root = crate::testing::TempDir::new("find-rewrite");
        let path = root.join("crlf.txt");
        std::fs::write(&path, "one\r\ntwo\r\nthree").unwrap();
        rewrite_lines(&path, |_| {
            vec![(1, "TWO".to_string()), (2, "THREE".to_string())]
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "one\r\nTWO\r\nTHREE"
        );
    }

    #[test]
    fn only_the_listed_matches_of_a_line_are_replaced_and_counted() {
        let find = replacer("a", "b", Options::default());
        assert_eq!(
            find.replace_line("a a ä a a", &[2, 6]),
            Some(("a b ä b a".to_string(), 2))
        );
        // a match that is no longer at its column is left
        assert_eq!(
            find.replace_line("xa a", &[0, 3]),
            Some(("xa b".to_string(), 1))
        );
        assert_eq!(find.replace_line("xa", &[0]), None);
    }

    #[test]
    fn a_file_changed_while_its_lines_are_replaced_keeps_the_change() {
        let root = crate::testing::TempDir::new("find-rewrite-race");
        let path = root.join("notes.txt");
        std::fs::write(&path, "one\nnote\n").unwrap();
        let written = rewrite_lines(&path, |_| {
            // another program saves the file just now
            std::fs::write(&path, "note\none\nmore\n").unwrap();
            vec![(1, "memo".to_string())]
        });
        assert!(written.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "note\none\nmore\n");
    }

    #[test]
    fn a_file_swapped_while_its_lines_are_replaced_is_left_alone() {
        let root = crate::testing::TempDir::new("find-rewrite-swap");
        let (path, other) = (root.join("notes.txt"), root.join("other.txt"));
        std::fs::write(&path, "one\nnote\n").unwrap();
        std::fs::write(&other, "one\nnote\n").unwrap();
        let written = rewrite_lines(&path, |_| {
            // another program saves by putting a new file in its place
            std::fs::rename(&other, &path).unwrap();
            vec![(1, "memo".to_string())]
        });
        assert!(
            written.is_err(),
            "nothing was replaced in the file that is there"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\nnote\n");
    }

    #[test]
    fn a_bad_regex_is_reported_not_searched() {
        let root = project("bad");
        let mut find = FindInFiles::open(&root, None, FileFilter::default());
        find.toggle(|options| options.regex = true);
        find.type_char('(');
        assert!(!find.is_searching());
        assert_eq!(find.error(), Some("Bad pattern: ("));
    }

    #[test]
    fn a_new_query_replaces_the_old_results() {
        let root = project("restart");
        let mut find = FindInFiles::open(&root, None, FileFilter::default());
        for c in "sum".chars() {
            find.type_char(c);
        }
        find.wait();
        assert_eq!(find.files_with_matches(), 2);
        find.backspace();
        find.backspace();
        find.backspace();
        assert!(find.matches().is_empty());
        assert!(!find.is_searching());
    }

    #[test]
    fn one_file_gives_no_more_matches_than_are_shown() {
        let dir = crate::testing::TempDir::new("search-many");
        let path = dir.join("a.txt");
        std::fs::write(&path, "x\n".repeat(50_000)).unwrap();
        let regex = Regex::new("x").unwrap();
        let cancel = AtomicBool::new(false);
        let found = search_file(&dir, &path, &regex, &OpenTexts::new(), &cancel);
        assert_eq!(found.len(), MAX_MATCHES);
        let cancel = AtomicBool::new(true);
        assert!(search_file(&dir, &path, &regex, &OpenTexts::new(), &cancel).is_empty());
    }
}
