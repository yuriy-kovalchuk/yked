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
