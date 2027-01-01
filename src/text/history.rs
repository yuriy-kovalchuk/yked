//! Undo and redo. Edits are recorded as they happen and grouped into changes; one change is
//! what a single `u` takes back.

use super::Position;

/// One insert or removal, at a char index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
}

#[derive(Debug)]
struct Change {
    id: usize,
    edits: Vec<Edit>,
    /// Where the cursor was before the change; undo returns it there.
    cursor_before: Position,
}

/// A straight undo line: making a change after undoing drops what could have been redone.
#[derive(Debug, Default)]
pub struct History {
    done: Vec<Change>,
    undone: Vec<Change>,
    pending: Vec<Edit>,
    next_id: usize,
    /// The change the file on disk matches; `None` before any change.
    saved: Option<usize>,
}

impl History {
    pub fn record(&mut self, edit: Edit) {
        self.pending.push(edit);
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Closes the edits made since the last commit into one change.
    pub fn commit(&mut self, cursor_before: Position) {
        if self.pending.is_empty() {
            return;
        }
        self.next_id += 1;
        self.done.push(Change {
            id: self.next_id,
            edits: std::mem::take(&mut self.pending),
            cursor_before,
        });
        self.undone.clear();
    }

    /// The edits to reverse, newest first, and where the cursor goes after.
    pub fn undo(&mut self) -> Option<(Vec<Edit>, Position)> {
        let change = self.done.pop()?;
        let edits = change.edits.iter().rev().map(reversed).collect();
        let cursor = change.cursor_before;
        self.undone.push(change);
        Some((edits, cursor))
    }

    /// The edits to apply again, in order.
    pub fn redo(&mut self) -> Option<Vec<Edit>> {
        let change = self.undone.pop()?;
        let edits = change.edits.clone();
        self.done.push(change);
        Some(edits)
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.current();
    }

    /// Whether the text differs from what was last saved (or loaded).
    pub fn is_modified(&self) -> bool {
        self.has_pending() || self.current() != self.saved
    }

    fn current(&self) -> Option<usize> {
        self.done.last().map(|change| change.id)
    }

    /// Whether the changes can be undone and redone from a text of `len` chars: an undo file
    /// may be damaged.
    pub fn fits(&self, len: usize) -> bool {
        let undoing = self.done.iter().rev();
        let undoing = undoing.flat_map(|change| change.edits.iter().rev().map(reversed));
        let redoing = self.undone.iter().rev();
        let redoing = redoing.flat_map(|change| change.edits.iter().cloned());
        all_inside(undoing, len) && all_inside(redoing, len)
    }

    /// Whether nothing was ever changed (or the history was never kept).
    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.undone.is_empty() && self.pending.is_empty()
    }

    /// The changes as text for an undo file: the last id, how many changes can be undone
    /// and redone, then each change (its id, the cursor before it, its edits) and each edit
    /// (where, then the removed and inserted text, each as its length in bytes, `:`, the
    /// bytes). Only the last `MAX_KEPT` changes of each line are written.
    pub fn to_text(&self) -> String {
        let done = &self.done[self.done.len().saturating_sub(MAX_KEPT)..];
        let undone = &self.undone[self.undone.len().saturating_sub(MAX_KEPT)..];
        let mut text = format!("{}\n{} {}\n", self.next_id, done.len(), undone.len());
        for change in done.iter().chain(undone) {
            let Position { line, col } = change.cursor_before;
            text += &format!("{} {line} {col} {}\n", change.id, change.edits.len());
            for edit in &change.edits {
                text += &format!(
                    "{} {}:{}{}:{}\n",
                    edit.at,
                    edit.removed.len(),
                    edit.removed,
                    edit.inserted.len(),
                    edit.inserted
                );
            }
        }
        text
    }

    /// The history `to_text` wrote, as it stood after the save; `None` if `text` isn't one.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut reader = Reader(text);
        let next_id = reader.number('\n')?;
        let done_count = reader.number(' ')?;
        let undone_count = reader.number('\n')?;
        // the counts are untrusted: a corrupt file must not loop towards OOM or overflow
        if done_count > MAX_KEPT || undone_count > MAX_KEPT {
            return None;
        }
        let mut changes = Vec::new();
        for _ in 0..done_count + undone_count {
            let id = reader.number(' ')?;
            let cursor_before = Position::new(reader.number(' ')?, reader.number(' ')?);
            let edit_count = reader.number('\n')?;
            let edits = (0..edit_count)
                .map(|_| {
                    let at = reader.number(' ')?;
                    let removed = reader.string()?;
                    let inserted = reader.string()?;
                    reader.0 = reader.0.strip_prefix('\n')?;
                    Some(Edit {
                        at,
                        removed,
                        inserted,
                    })
                })
                .collect::<Option<_>>()?;
            changes.push(Change {
                id,
                edits,
                cursor_before,
            });
        }
        if !reader.0.is_empty() {
            return None;
        }
        let undone = changes.split_off(done_count);
        let mut history = Self {
            done: changes,
            undone,
            pending: Vec::new(),
            next_id,
            saved: None,
        };
        history.mark_saved();
        Some(history)
    }
}

/// Whether each of `edits`, one after the other, is inside a text that begins with `len` chars.
fn all_inside(mut edits: impl Iterator<Item = Edit>, mut len: usize) -> bool {
    edits.all(|edit| {
        let removed = edit.removed.chars().count();
        let end = edit.at.checked_add(removed);
        if end.is_none_or(|end| end > len) {
            return false;
        }
        len = len - removed + edit.inserted.chars().count();
        true
    })
}

/// More undoable changes than this aren't written to an undo file (LazyVim's 'undolevels').
const MAX_KEPT: usize = 10_000;

/// Reads an undo file's text from the front.
struct Reader<'a>(&'a str);

impl Reader<'_> {
    /// A number up to `end`, which is skipped.
    fn number(&mut self, end: char) -> Option<usize> {
        let (number, rest) = self.0.split_once(end)?;
        self.0 = rest;
        number.parse().ok()
    }

    /// A string written as its length in bytes, `:`, then its bytes.
    fn string(&mut self) -> Option<String> {
        let len = self.number(':')?;
        let text = self.0.get(..len)?;
        self.0 = &self.0[len..];
        Some(text.to_string())
    }
}

fn reversed(edit: &Edit) -> Edit {
    Edit {
        at: edit.at,
        removed: edit.inserted.clone(),
        inserted: edit.removed.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(at: usize, text: &str) -> Edit {
        Edit {
            at,
            removed: String::new(),
            inserted: text.to_string(),
        }
    }

    #[test]
    fn undo_reverses_a_change_newest_edit_first() {
        let mut history = History::default();
        history.record(insert(0, "a"));
        history.record(insert(1, "b"));
        history.commit(Position::new(0, 0));

        let (edits, cursor) = history.undo().unwrap();
        assert_eq!(edits[0].removed, "b");
        assert_eq!(edits[1].removed, "a");
        assert_eq!(cursor, Position::new(0, 0));
        assert!(history.undo().is_none());
    }

    #[test]
    fn the_history_reads_back_from_its_text() {
        let mut history = History::default();
        history.record(insert(0, "a\nb:7 "));
        history.record(Edit {
            at: 1,
            removed: "\n".to_string(),
            inserted: "é".to_string(),
        });
        history.commit(Position::new(2, 3));
        history.record(insert(0, "x"));
        history.commit(Position::default());
        history.undo();
        let text = history.to_text();
        let mut again = History::from_text(&text).unwrap();
        assert_eq!(again.to_text(), text);
        assert!(!again.is_modified());
        assert_eq!(again.redo().unwrap(), [insert(0, "x")]);
        again.undo();
        let (edits, cursor) = again.undo().unwrap();
        assert_eq!((edits.len(), cursor), (2, Position::new(2, 3)));
        assert!(History::from_text(&text[..text.len() - 1]).is_none());
        assert!(History::from_text(&format!("{text}x")).is_none());
    }

    #[test]
    fn an_undo_file_with_too_many_changes_is_rejected() {
        // counts past MAX_KEPT would loop towards OOM; near usize::MAX they would overflow
        for counts in [
            format!("{} 0", MAX_KEPT + 1),
            format!("0 {}", MAX_KEPT + 1),
            format!("{} 1", usize::MAX),
        ] {
            assert!(History::from_text(&format!("1\n{counts}\n")).is_none());
        }
    }

    #[test]
    fn the_redo_line_is_capped_like_the_undo_line() {
        let mut history = History::default();
        for _ in 0..(MAX_KEPT + 5) {
            history.record(insert(0, "a"));
            history.commit(Position::default());
        }
        for _ in 0..(MAX_KEPT + 5) {
            history.undo();
        }
        let text = history.to_text();
        let counts = text.split('\n').nth(1).unwrap();
        assert_eq!(counts, format!("0 {MAX_KEPT}"));
        assert!(History::from_text(&text).is_some());
    }

    #[test]
    fn a_new_change_drops_the_redo_line() {
        let mut history = History::default();
        history.record(insert(0, "a"));
        history.commit(Position::default());
        history.undo();
        history.record(insert(0, "b"));
        history.commit(Position::default());
        assert!(history.redo().is_none());
    }

    #[test]
    fn undoing_back_to_the_save_is_unmodified() {
        let mut history = History::default();
        assert!(!history.is_modified());
        history.record(insert(0, "a"));
        assert!(history.is_modified());
        history.commit(Position::default());
        history.mark_saved();
        assert!(!history.is_modified());

        history.record(insert(1, "b"));
        history.commit(Position::default());
        assert!(history.is_modified());
        history.undo();
        assert!(!history.is_modified());
        history.undo();
        assert!(history.is_modified());
    }
}
