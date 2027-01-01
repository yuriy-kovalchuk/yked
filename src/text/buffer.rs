//! One file's text: a rope, its undo history and saving. Every change goes through `splice`,
//! which records the edit for the syntax tree and the undo history at the same time.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ropey::{Rope, RopeSlice};

use crate::graphics::payload;

use super::Position;
use super::history::{Edit, History};

/// Line ending a new file gets on its first save.
const NEW_FILE_ENDING: &str = "\n";

/// Hands out revisions, so no two buffers (a file and the same file read again) ever share one.
static REVISIONS: AtomicUsize = AtomicUsize::new(0);

fn next_revision() -> usize {
    REVISIONS.fetch_add(1, Ordering::Relaxed)
}

/// The text of one file, where it lives, and its undo history.
///
/// Like vim, the file's final line ending is held aside and written back on save,
/// so a trailing newline never shows up as an extra empty line.
#[derive(Debug, Default)]
pub struct Buffer {
    text: Rope,
    final_newline: &'static str,
    /// Lines end in `\r\n` in this file, so line breaks put in do too.
    is_crlf: bool,
    /// The file's text and final line ending when it was last read or written; None when there
    /// was no file. The rope shares its text with `text`, so it costs little.
    on_disk: Option<(Rope, &'static str)>,
    path: Option<PathBuf>,
    history: History,
    /// Changes with every change to the text, including undo and redo; never the same in two
    /// buffers, so caches keyed by it see a reloaded file as new.
    revision: usize,
    changes: Vec<TextChange>,
    /// Where the undo history is kept between runs (LazyVim's 'undofile'); `None` keeps it in
    /// memory only, as in tests.
    undo_folder: Option<PathBuf>,
}

/// The first line of an undo file; another version is not read.
const UNDO_HEADER: &str = "yked-undo 1";

/// One change in the terms a syntax tree needs: byte offsets, and (line, byte column) points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextChange {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub start_point: (usize, usize),
    pub old_end_point: (usize, usize),
    pub new_end_point: (usize, usize),
    /// The same three places in chars, as cursors and marks count.
    pub start: Position,
    pub old_end: Position,
    pub new_end: Position,
}

impl TextChange {
    /// Where `pos`, a place in the text before this change, is after it: text after the
    /// change moves with it, text inside it goes to its start.
    pub fn follow(&self, pos: Position) -> Position {
        let (old_end, new_end) = (self.old_end, self.new_end);
        if pos < self.start {
            pos
        } else if pos < old_end {
            self.start
        } else if pos.line == old_end.line {
            Position::new(new_end.line, new_end.col + pos.col - old_end.col)
        } else {
            Position::new(pos.line + new_end.line - old_end.line, pos.col)
        }
    }
}

impl Buffer {
    /// Loads `path`; a missing file opens empty and is created on the first save.
    pub fn open(path: &Path) -> io::Result<Self> {
        // an image file is shown as an image, not as text: its bytes stay out of the rope
        let on_disk = if payload::opens_as_an_image_tab(path) {
            None
        } else {
            read_text(path)?
        };
        // a file with no bytes has no last line to keep without a line ending: once it has
        // text, it gets one as a new file does
        let (text, final_newline) = on_disk
            .clone()
            .filter(|(text, ending)| text.len_chars() + ending.len() > 0)
            .unwrap_or((Rope::new(), NEW_FILE_ENDING));
        let first_line = text.line(0);
        let len = first_line.len_chars();
        let is_crlf = final_newline == "\r\n"
            || len > 1 && first_line.char(len - 1) == '\n' && first_line.char(len - 2) == '\r';
        Ok(Self {
            text,
            final_newline,
            is_crlf,
            on_disk,
            path: Some(path.to_path_buf()),
            history: History::default(),
            revision: next_revision(),
            changes: Vec::new(),
            undo_folder: None,
        })
    }

    /// A buffer with no file behind it, holding `text`.
    pub fn from_text(text: &str) -> Self {
        Self {
            text: Rope::from_str(text),
            revision: next_revision(),
            ..Self::default()
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The file was moved to `path`: the text is saved there from now on. Text that had no
    /// file yet gets the line ending a new file gets.
    pub fn set_path(&mut self, path: PathBuf) {
        if self.path.is_none() && self.final_newline.is_empty() {
            self.final_newline = NEW_FILE_ENDING;
        }
        self.path = Some(path);
    }

    /// Whether the text differs from the file on disk; undoing back to it counts as clean.
    pub fn is_dirty(&self) -> bool {
        self.history.is_modified()
    }

    pub fn revision(&self) -> usize {
        self.revision
    }

    pub fn line_count(&self) -> usize {
        self.text.len_lines()
    }

    /// The last line's number: there is always one, even in an empty buffer.
    pub fn last_line(&self) -> usize {
        self.line_count() - 1
    }

    /// Chars on `line`, not counting its `\n` or `\r\n`.
    pub fn line_len(&self, line: usize) -> usize {
        let slice = self.text.line(line);
        let mut len = slice.len_chars();
        if len > 0 && slice.char(len - 1) == '\n' {
            len -= 1;
            if len > 0 && slice.char(len - 1) == '\r' {
                len -= 1;
            }
        }
        len
    }

    /// The text of `line` without its line ending.
    pub fn line(&self, line: usize) -> RopeSlice<'_> {
        self.text.line(line).slice(..self.line_len(line))
    }

    /// Puts `text` in at `at`; in a file whose lines end in `\r\n`, its line breaks do too.
    pub fn insert(&mut self, at: Position, text: &str) {
        let crlf = (self.is_crlf && text.contains('\n'))
            .then(|| text.replace("\r\n", "\n").replace('\n', "\r\n"));
        let text = crlf.as_deref().unwrap_or(text);
        let at = self.char_index(at);
        self.splice(at, 0, text);
        self.history.record(Edit {
            at,
            removed: String::new(),
            inserted: text.to_string(),
        });
    }

    /// Removes the text from `start` up to, not including, `end`.
    pub fn remove(&mut self, start: Position, end: Position) {
        let removed = self.text_between(start, end);
        let at = self.char_index(start);
        self.splice(at, removed.chars().count(), "");
        self.history.record(Edit {
            at,
            removed,
            inserted: String::new(),
        });
    }

    /// Changes since the last call, for keeping a syntax tree in step.
    pub fn take_changes(&mut self) -> Vec<TextChange> {
        std::mem::take(&mut self.changes)
    }

    /// The text from byte `start` to the end of its chunk (empty past the end), for parsers.
    pub fn bytes_at(&self, start: usize) -> &[u8] {
        if start >= self.text.len_bytes() {
            return &[];
        }
        let (chunk, chunk_start, _, _) = self.text.chunk_at_byte(start);
        &chunk.as_bytes()[start - chunk_start..]
    }

    /// The text of a byte range, in the pieces the rope stores it in.
    pub fn byte_chunks(&self, range: std::ops::Range<usize>) -> impl Iterator<Item = &[u8]> {
        self.text.byte_slice(range).chunks().map(str::as_bytes)
    }

    pub fn len_bytes(&self) -> usize {
        self.text.len_bytes()
    }

    /// Byte offset where `line` starts.
    pub fn line_to_byte(&self, line: usize) -> usize {
        self.text.line_to_byte(line)
    }

    pub fn position_to_byte(&self, pos: Position) -> usize {
        self.text.char_to_byte(self.char_index(pos))
    }

    pub fn byte_to_position(&self, byte: usize) -> Position {
        self.position_of(self.text.byte_to_char(byte))
    }

    /// Groups the edits since the last commit into one undo step.
    pub fn commit_change(&mut self, cursor_before: Position) {
        self.history.commit(cursor_before);
    }

    pub fn has_uncommitted_edits(&self) -> bool {
        self.history.has_pending()
    }

    /// Takes back the last change; returns where the cursor goes.
    pub fn undo(&mut self) -> Option<Position> {
        let (edits, cursor) = self.history.undo()?;
        for edit in &edits {
            self.apply(edit);
        }
        Some(cursor)
    }

    /// Makes the last undone change again; returns where it starts.
    pub fn redo(&mut self) -> Option<Position> {
        let edits = self.history.redo()?;
        for edit in &edits {
            self.apply(edit);
        }
        let first = edits.iter().map(|edit| edit.at).min()?;
        Some(self.position_of(first))
    }

    /// Replays an edit from the history without recording it again.
    fn apply(&mut self, edit: &Edit) {
        self.splice(edit.at, edit.removed.chars().count(), &edit.inserted);
    }

    /// The one place the text changes: `removed` chars at `at` give way to `inserted`.
    fn splice(&mut self, at: usize, removed: usize, inserted: &str) {
        let (start_byte, start_point) = self.byte_point(at);
        let (old_end_byte, old_end_point) = self.byte_point(at + removed);
        let (start, old_end) = (self.position_of(at), self.position_of(at + removed));
        self.text.remove(at..at + removed);
        self.text.insert(at, inserted);
        let end = at + inserted.chars().count();
        let (new_end_byte, new_end_point) = self.byte_point(end);
        self.revision = next_revision();
        self.changes.push(TextChange {
            start_byte,
            old_end_byte,
            new_end_byte,
            start_point,
            old_end_point,
            new_end_point,
            start,
            old_end,
            new_end: self.position_of(end),
        });
    }

    /// Byte offset of a char index, and its (line, byte column).
    fn byte_point(&self, index: usize) -> (usize, (usize, usize)) {
        let byte = self.text.char_to_byte(index);
        let line = self.text.char_to_line(index);
        (byte, (line, byte - self.text.line_to_byte(line)))
    }

    pub fn position_of(&self, index: usize) -> Position {
        let line = self.text.char_to_line(index);
        Position::new(line, index - self.text.line_to_char(line))
    }

    /// Writes the file. Edits must be committed first, or "modified" would be wrong afterwards.
    pub fn save(&mut self) -> io::Result<()> {
        debug_assert!(!self.has_uncommitted_edits(), "commit edits before saving");
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| io::Error::other("no file name"))?;
        self.write_copy(path)?;
        self.on_disk = Some((self.text.clone(), self.ending_to_write()));
        self.history.mark_saved();
        self.write_undo();
        Ok(())
    }

    /// Whether there was a file when it was last read or written.
    pub fn is_on_disk(&self) -> bool {
        self.on_disk.is_some()
    }

    /// Whether another program changed the file since it was read or written here, so saving
    /// would lose its change. A file that went is no such change: saving makes it again.
    pub fn is_changed_outside(&self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        if payload::opens_as_an_image_tab(path) {
            return false;
        }
        match read_text(path) {
            Ok(None) => false,
            Ok(now) => now != self.on_disk,
            // no text any more, or it can't be read
            Err(_) => true,
        }
    }

    /// The final line ending to save: none for a file with no bytes that was not changed.
    fn ending_to_write(&self) -> &'static str {
        match &self.on_disk {
            Some((text, "")) if text.len_chars() == 0 && !self.is_dirty() => "",
            _ => self.final_newline,
        }
    }

    /// Takes in what `fresh` read from the same file, where the text is the same: the final
    /// line ending may not be.
    pub fn take_ending_of(&mut self, fresh: Buffer) {
        self.final_newline = fresh.final_newline;
        self.on_disk = fresh.on_disk;
    }

    /// Writes the text to `path`, leaving the buffer as it is (`:w {path}`).
    pub fn write_copy(&self, path: &Path) -> io::Result<()> {
        // the rope holds no text for an image file: writing it would empty the file; and text
        // in the place of a picture could not be opened again
        let from = self.path.as_deref();
        if from
            .into_iter()
            .chain([path])
            .any(payload::opens_as_an_image_tab)
        {
            return Err(io::Error::other("an image file is not written as text"));
        }
        overwrite(path, |out| {
            self.text.write_to(&mut *out)?;
            out.write_all(self.ending_to_write().as_bytes())
        })
    }

    /// Keeps the undo history in `folder` from now on: it is written on every save, and read
    /// now if this buffer has none yet and the file is as it was at that save.
    pub fn keep_undo_in(&mut self, folder: &Path) {
        self.undo_folder = Some(folder.to_path_buf());
        if !self.history.is_empty() {
            return;
        }
        let Some(file) = self.undo_file() else {
            return;
        };
        // any problem (no file, another version, a file changed since) means no history
        let history = std::fs::read_to_string(file).ok().and_then(|text| {
            let rest = text.strip_prefix(UNDO_HEADER)?.strip_prefix('\n')?;
            let (hash, rest) = rest.split_once('\n')?;
            (hash == self.text_hash()).then(|| History::from_text(rest))?
        });
        let history = history.filter(|history| history.fits(self.text.len_chars()));
        if let Some(history) = history {
            self.history = history;
        }
    }

    /// The undo file for this buffer's file: its full path with `/` as `%`, as Neovim names
    /// them, and a `%` of its own as `%%_`, which keeps two paths from sharing one file: no
    /// path has two `/` in a row, and the `_` ends the pair where a `/` comes next to it.
    fn undo_file(&self) -> Option<PathBuf> {
        let folder = self.undo_folder.as_ref()?;
        // `src/main.rs` is another file in every folder yked is started in
        let name = std::path::absolute(self.path.as_ref()?)
            .ok()?
            .to_string_lossy()
            .replace('%', "%%_")
            .replace('/', "%");
        Some(folder.join(name))
    }

    /// Tells the text apart from any other: an undo file is only read for the text it was
    /// written with.
    fn text_hash(&self) -> String {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        self.text().hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    /// Best effort, after a save: the file is saved either way. Only its owner can read it,
    /// as it holds text the file once had.
    fn write_undo(&self) {
        use std::os::unix::fs::OpenOptionsExt;
        let Some(file) = self.undo_file() else {
            return;
        };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let text = format!(
            "{UNDO_HEADER}\n{}\n{}",
            self.text_hash(),
            self.history.to_text()
        );
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&file)
            .and_then(|mut out| out.write_all(text.as_bytes()));
        if written.is_err() {
            // a half-written file would only be ignored, but take it away anyway
            let _ = std::fs::remove_file(&file);
        }
    }

    /// The text from `start` up to, not including, `end`.
    pub fn text_between(&self, start: Position, end: Position) -> String {
        self.text
            .slice(self.char_index(start)..self.char_index(end))
            .to_string()
    }

    /// The whole text, for searches that need to see past line ends.
    pub fn text(&self) -> String {
        self.text.to_string()
    }

    pub fn char_index(&self, at: Position) -> usize {
        self.text.line_to_char(at.line) + at.col
    }
}

/// Writes the file at `path` anew with `write`. One that can't be written to its end (a full
/// disk) gets its old bytes back; a new one goes. The file stays the same one, so its
/// permissions and any links to it stay as well.
fn overwrite(path: &Path, write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let old = match std::fs::metadata(path) {
        Ok(data) if data.is_file() => Some(std::fs::read(path)?),
        Ok(_) => return Err(not_regular()),
        Err(_) => None,
    };
    let mut file = File::create(path)?;
    let mut writer = BufWriter::new(&mut file);
    let written = write(&mut writer).and_then(|()| writer.flush());
    // whatever is left in its buffer must not follow the old bytes
    drop(writer.into_parts());
    if written.is_err() {
        match old {
            Some(old) => restore(&mut file, path, &old)?,
            None => std::fs::remove_file(path)?,
        }
    }
    written
}

/// Puts the `old` bytes back into `file`, which is at `path`. When not even that works they are
/// kept in the system's folder for temporary files, and the error says where.
fn restore(file: &mut File, path: &Path, old: &[u8]) -> io::Result<()> {
    let put_back = file
        .set_len(0)
        .and_then(|()| file.rewind())
        .and_then(|()| file.write_all(old));
    let Err(error) = put_back else {
        return Ok(());
    };
    let kept = keep_aside(path, old)?;
    Err(io::Error::other(format!(
        "{error}; what the file held is in {}",
        kept.display()
    )))
}

/// Writes `old` to a new file only its owner can read; where that is.
fn keep_aside(path: &Path, old: &[u8]) -> io::Result<PathBuf> {
    use std::os::unix::fs::OpenOptionsExt;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut number = 0;
    loop {
        let kept = std::env::temp_dir().join(format!("yked-kept-{number}-{name}"));
        // never one that is there already, which could be a link somebody else made
        let new = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&kept);
        match new {
            Ok(mut file) => return file.write_all(old).map(|()| kept),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

fn not_regular() -> io::Error {
    io::Error::other("not a regular file")
}

/// The text of the file at `path` and its final line ending; None when there is no file.
fn read_text(path: &Path) -> io::Result<Option<(Rope, &'static str)>> {
    // a device or a pipe may never end
    if std::fs::metadata(path).is_ok_and(|data| !data.is_file() && !data.is_dir()) {
        return Err(not_regular());
    }
    match File::open(path) {
        Ok(file) => Rope::from_reader(BufReader::new(file))
            .map(split_final_newline)
            .map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn split_final_newline(mut text: Rope) -> (Rope, &'static str) {
    let len = text.len_chars();
    let ending = if text.chars_at(len.saturating_sub(2)).eq("\r\n".chars()) {
        "\r\n"
    } else if len > 0 && text.char(len - 1) == '\n' {
        "\n"
    } else {
        ""
    };
    text.remove(len - ending.len()..);
    (text, ending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_file_opens_empty_and_is_never_written() {
        let dir = crate::testing::TempDir::new("image-buffer");
        let path = dir.join("a.png");
        let bytes = crate::graphics::payload::png_bytes(8, 8);
        std::fs::write(&path, &bytes).unwrap();
        let mut buffer = Buffer::open(&path).unwrap();
        assert_eq!(buffer.text(), "");
        assert!(buffer.save().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn the_final_newline_is_held_aside() {
        let cases = [
            ("", "", ""),
            ("a", "a", ""),
            ("a\n", "a", "\n"),
            ("a\r\n", "a", "\r\n"),
            ("a\n\n", "a\n", "\n"),
            ("\n", "", "\n"),
        ];
        for (file, text, ending) in cases {
            let (rope, final_newline) = split_final_newline(Rope::from_str(file));
            assert_eq!(
                (rope.to_string().as_str(), final_newline),
                (text, ending),
                "{file:?}"
            );
        }
    }

    #[test]
    fn files_round_trip_unchanged() {
        let dir = crate::testing::TempDir::new("roundtrip");
        for (name, content) in [
            ("lf", "a\nb\n"),
            ("crlf", "a\r\nb\r\n"),
            ("no-eol", "a\nb"),
            ("empty", ""),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, content).unwrap();
            let mut buffer = Buffer::open(&path).unwrap();
            assert_eq!(
                buffer.line_count(),
                if content.is_empty() { 1 } else { 2 },
                "{name}"
            );
            buffer.save().unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), content, "{name}");
        }
    }

    #[test]
    fn line_len_excludes_lf_and_crlf() {
        let buffer = Buffer::from_text("abc\r\nde\n\nf");
        let lens: Vec<usize> = (0..buffer.line_count())
            .map(|line| buffer.line_len(line))
            .collect();
        assert_eq!(lens, [3, 2, 0, 1]);
        assert_eq!(buffer.line(0).to_string(), "abc");
    }

    #[test]
    fn edits_mark_the_buffer_dirty() {
        let mut buffer = Buffer::from_text("ac\nd");
        assert!(!buffer.is_dirty());
        buffer.insert(Position::new(0, 1), "b");
        assert!(buffer.is_dirty());
        buffer.remove(Position::new(0, 3), Position::new(1, 0));
        assert_eq!(buffer.text(), "abcd");
    }

    #[test]
    fn save_writes_the_file_and_clears_dirty() {
        let dir = crate::testing::TempDir::new("save");
        let path = dir.join("new.txt");

        let mut buffer = Buffer::open(&path).unwrap();
        assert_eq!(buffer.text(), "");
        buffer.insert(Position::default(), "hello\nworld");
        buffer.commit_change(Position::default());
        buffer.save().unwrap();

        assert!(!buffer.is_dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello\nworld\n");
        assert_eq!(Buffer::open(&path).unwrap().line_count(), 2);
    }

    #[test]
    fn undo_history_is_kept_between_runs() {
        let dir = crate::testing::TempDir::new("undofile");
        let (path, undo) = (dir.join("a b.txt"), dir.join("undo"));
        std::fs::write(&path, "one\n").unwrap();
        let open = || {
            let mut buffer = Buffer::open(&path).unwrap();
            buffer.keep_undo_in(&undo);
            buffer
        };
        let mut buffer = open();
        buffer.insert(Position::new(0, 3), " two\nthree");
        buffer.commit_change(Position::new(0, 1));
        buffer.remove(Position::new(0, 0), Position::new(0, 4));
        buffer.commit_change(Position::new(0, 2));
        // one change taken back before saving: it can still be made again after the restart
        buffer.undo();
        buffer.save().unwrap();

        let mut again = open();
        assert!(!again.is_dirty());
        assert_eq!(again.redo(), Some(Position::new(0, 0)));
        assert_eq!(again.text(), "two\nthree");
        assert_eq!(again.undo(), Some(Position::new(0, 2)));
        assert_eq!(again.undo(), Some(Position::new(0, 1)));
        assert_eq!(again.text(), "one");
        assert!(again.is_dirty());
        assert_eq!(again.undo(), None);

        // a file changed by something else drops its history
        std::fs::write(&path, "changed\n").unwrap();
        assert_eq!(open().undo(), None);
        // and a buffer that keeps no history writes none
        let undo_files = || std::fs::read_dir(&undo).unwrap().count();
        assert_eq!(undo_files(), 1);
        let mut elsewhere = Buffer::open(&dir.join("b.txt")).unwrap();
        elsewhere.insert(Position::default(), "x");
        elsewhere.commit_change(Position::default());
        elsewhere.save().unwrap();
        assert_eq!(undo_files(), 1);
    }

    #[test]
    fn paths_that_differ_only_in_a_percent_keep_separate_undo_files() {
        // unescaped, both name %...a%b%c.txt and the second save would eat the first's history
        let dir = crate::testing::TempDir::new("undofile-names");
        let undo = dir.join("undo");
        let percent = dir.join("a%b").join("c.txt");
        let slash = dir.join("a").join("b%c.txt");
        std::fs::create_dir_all(percent.parent().unwrap()).unwrap();
        std::fs::create_dir_all(slash.parent().unwrap()).unwrap();
        std::fs::write(&percent, "one\n").unwrap();
        std::fs::write(&slash, "two\n").unwrap();
        let edited = |path: std::path::PathBuf, text: &str| {
            let mut buffer = Buffer::open(&path).unwrap();
            buffer.keep_undo_in(&undo);
            buffer.insert(Position::new(0, 3), text);
            buffer.commit_change(Position::new(0, 1));
            buffer.save().unwrap();
        };
        edited(percent.clone(), " x");
        edited(slash.clone(), " y");

        let reopened = |path: std::path::PathBuf| {
            let mut buffer = Buffer::open(&path).unwrap();
            buffer.keep_undo_in(&undo);
            buffer
        };
        let mut first = reopened(percent);
        assert_eq!(first.text(), "one x");
        assert_eq!(first.undo(), Some(Position::new(0, 1)));
        let mut second = reopened(slash);
        assert_eq!(second.text(), "two y");
        assert_eq!(second.undo(), Some(Position::new(0, 1)));
    }

    #[test]
    fn a_percent_beside_a_slash_keeps_undo_files_apart_and_plain_names_as_they_were() {
        let dir = crate::testing::TempDir::new("undofile-beside");
        let undo = dir.join("undo");
        // `%` as `%%` alone would name both %...a%%%b.txt
        let paths = [dir.join("a%").join("b.txt"), dir.join("a").join("%b.txt")];
        let opened = |path: &Path| {
            let mut buffer = Buffer::open(path).unwrap();
            buffer.keep_undo_in(&undo);
            buffer
        };
        for (path, text) in paths.iter().zip(["one\n", "two\n"]) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
            let mut buffer = opened(path);
            buffer.insert(Position::new(0, 3), " x");
            buffer.commit_change(Position::new(0, 1));
            buffer.save().unwrap();
        }
        assert_eq!(std::fs::read_dir(&undo).unwrap().count(), 2);
        for path in &paths {
            assert_eq!(opened(path).undo(), Some(Position::new(0, 1)), "{path:?}");
        }

        // a path with no `%` is named as before, so the history it has is still found
        let plain = dir.join("plain.txt");
        std::fs::write(&plain, "one\n").unwrap();
        let mut buffer = opened(&plain);
        buffer.insert(Position::new(0, 3), " x");
        buffer.commit_change(Position::new(0, 1));
        buffer.save().unwrap();
        let name = plain.to_string_lossy().replace('/', "%");
        assert!(undo.join(name).is_file());
    }

    #[test]
    fn an_unreadable_undo_file_is_ignored() {
        let dir = crate::testing::TempDir::new("undofile-bad");
        let (path, undo) = (dir.join("a.txt"), dir.join("undo"));
        std::fs::write(&path, "one\n").unwrap();
        let mut buffer = Buffer::open(&path).unwrap();
        buffer.keep_undo_in(&undo);
        buffer.insert(Position::default(), "x");
        buffer.commit_change(Position::default());
        buffer.save().unwrap();
        let file = std::fs::read_dir(&undo)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let written = std::fs::read_to_string(&file).unwrap();
        for broken in [
            written.replace("yked-undo 1", "yked-undo 9"),
            written[..written.len() - 3].to_string(),
            String::new(),
        ] {
            std::fs::write(&file, broken).unwrap();
            let mut buffer = Buffer::open(&path).unwrap();
            buffer.keep_undo_in(&undo);
            assert_eq!(buffer.undo(), None);
            assert_eq!(buffer.text(), "xone");
        }
    }

    #[test]
    fn save_without_a_path_fails_and_keeps_changes_unsaved() {
        let mut buffer = Buffer::from_text("");
        buffer.insert(Position::default(), "x");
        buffer.commit_change(Position::default());
        assert!(buffer.save().is_err());
        assert!(buffer.is_dirty());
    }

    #[test]
    fn a_write_that_fails_leaves_the_file_as_it_was() {
        let dir = crate::testing::TempDir::new("failed-write");
        let file = dir.join("a.txt");
        std::fs::write(&file, "precious\n").unwrap();
        let failed = overwrite(&file, |out| {
            out.write_all(b"half")?;
            Err(io::Error::other("disk full"))
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "precious\n");
        // and one that was not there is not left behind half-written
        let new = dir.join("b.txt");
        assert!(overwrite(&new, |_| Err(io::Error::other("disk full"))).is_err());
        assert!(!new.exists());
    }

    #[test]
    fn what_cannot_be_put_back_is_kept_aside() {
        let dir = crate::testing::TempDir::new("kept-aside");
        let file = dir.join("yked-kept-aside-test.txt");
        std::fs::write(&file, "half").unwrap();
        // a file that can't be written stands for a disk that fails again
        let mut unwritable = File::open(&file).unwrap();
        let error = restore(&mut unwritable, &file, b"precious").unwrap_err();
        let told = error.to_string();
        let kept = Path::new(told.split(" is in ").nth(1).unwrap());
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "precious");
        std::fs::remove_file(kept).unwrap();
    }

    #[test]
    fn only_regular_files_are_read() {
        assert!(Buffer::open(Path::new("/dev/zero")).is_err());
    }

    #[test]
    fn an_undo_file_that_does_not_fit_the_text_is_ignored() {
        let dir = crate::testing::TempDir::new("undofile-offsets");
        let (path, undo) = (dir.join("a.txt"), dir.join("undo"));
        std::fs::write(&path, "one\n").unwrap();
        let mut buffer = Buffer::open(&path).unwrap();
        buffer.keep_undo_in(&undo);
        buffer.insert(Position::default(), "x");
        buffer.commit_change(Position::default());
        buffer.save().unwrap();
        let file = std::fs::read_dir(&undo)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let written = std::fs::read_to_string(&file).unwrap();
        let broken = written.replace("\n0 0:1:x\n", "\n900 0:1:x\n");
        assert_ne!(broken, written);
        std::fs::write(&file, broken).unwrap();
        let mut buffer = Buffer::open(&path).unwrap();
        buffer.keep_undo_in(&undo);
        assert_eq!(buffer.undo(), None);
    }

    #[test]
    fn text_is_not_written_over_an_image() {
        let dir = crate::testing::TempDir::new("write-over-image");
        let image = dir.join("photo.png");
        std::fs::write(&image, "pixels").unwrap();
        for command in [":w!", ":sav!"] {
            let keys = format!("{command} {}<CR>", image.display());
            let editor = crate::testing::editor_after(Buffer::from_text("text"), &keys);
            assert!(editor.status().unwrap().contains("save failed"));
            assert_eq!(std::fs::read_to_string(&image).unwrap(), "pixels");
        }
    }
}
