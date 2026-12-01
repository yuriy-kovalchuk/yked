use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ropey::{Rope, RopeSlice};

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
    path: Option<PathBuf>,
    history: History,
    /// Changes with every change to the text, including undo and redo; never the same in two
    /// buffers, so caches keyed by it see a reloaded file as new.
    revision: usize,
    changes: Vec<TextChange>,
}

/// One change in the terms a syntax tree needs: byte offsets, and (line, byte column) points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextChange {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub start_point: (usize, usize),
    pub old_end_point: (usize, usize),
    pub new_end_point: (usize, usize),
}

impl Buffer {
    /// Loads `path`; a missing file opens empty and is created on the first save.
    pub fn open(path: &Path) -> io::Result<Self> {
        let (text, final_newline) = match File::open(path) {
            Ok(file) => split_final_newline(Rope::from_reader(BufReader::new(file))?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Rope::new(), NEW_FILE_ENDING),
            Err(error) => return Err(error),
        };
        Ok(Self {
            text,
            final_newline,
            path: Some(path.to_path_buf()),
            history: History::default(),
            revision: next_revision(),
            changes: Vec::new(),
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

    /// The file was moved to `path`: the text is saved there from now on.
    pub fn set_path(&mut self, path: PathBuf) {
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

    pub fn insert(&mut self, at: Position, text: &str) {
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
        self.text.remove(at..at + removed);
        self.text.insert(at, inserted);
        let (new_end_byte, new_end_point) = self.byte_point(at + inserted.chars().count());
        self.revision = next_revision();
        self.changes.push(TextChange {
            start_byte,
            old_end_byte,
            new_end_byte,
            start_point,
            old_end_point,
            new_end_point,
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
        let mut writer = BufWriter::new(File::create(path)?);
        self.text.write_to(&mut writer)?;
        writer.write_all(self.final_newline.as_bytes())?;
        writer.flush()?;
        self.history.mark_saved();
        Ok(())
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yked-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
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
        let dir = temp_dir("roundtrip");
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
        std::fs::remove_dir_all(dir).unwrap();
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
        let dir = temp_dir("save");
        let path = dir.join("new.txt");

        let mut buffer = Buffer::open(&path).unwrap();
        assert_eq!(buffer.text(), "");
        buffer.insert(Position::default(), "hello\nworld");
        buffer.commit_change(Position::default());
        buffer.save().unwrap();

        assert!(!buffer.is_dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello\nworld\n");
        assert_eq!(Buffer::open(&path).unwrap().line_count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_without_a_path_fails_and_keeps_changes_unsaved() {
        let mut buffer = Buffer::from_text("");
        buffer.insert(Position::default(), "x");
        buffer.commit_change(Position::default());
        assert!(buffer.save().is_err());
        assert!(buffer.is_dirty());
    }
}
