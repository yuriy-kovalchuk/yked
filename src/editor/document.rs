//! One open file (its text and highlighting), and a view of it: the cursor and scroll position
//! of one tab showing it. Two splits on one file share the document, each with its own view.

use std::cell::Cell;
use std::path::Path;

use super::Viewport;
use crate::syntax::{HighlightSpan, Language, Syntax};
use crate::text::{Buffer, Cursor, Position};

pub struct Document {
    pub(super) buffer: Buffer,
    /// Highlighting for the buffer, when its language is known.
    pub(super) syntax: Option<Syntax>,
}

/// Where one tab is in its document.
#[derive(Debug, Clone, Default)]
pub struct View {
    pub(super) cursor: Cursor,
    /// Where a Visual selection started; the cursor is its other end.
    pub(super) anchor: Position,
    /// A line that got its indent automatically and has had nothing typed on it yet.
    pub(super) auto_indent_line: Option<usize>,
    /// Where the cursor was when the change being made began; undo returns it there.
    pub(super) change_start: Position,
    /// The first and last line of the Visual selection `:` was last typed in: `'<` and `'>`.
    pub(super) last_selection: Option<(usize, usize)>,
    /// Where the view is scrolled; drawing moves it to keep the cursor in sight.
    pub viewport: Cell<Viewport>,
    /// Set when the cursor jumped somewhere (a search result): the next frame centres it.
    pub center_cursor: Cell<bool>,
    /// A Markdown tab's rendered page, while the tab shows it instead of the text.
    pub preview: Option<super::Preview>,
}

impl View {
    pub fn cursor(&self) -> Position {
        self.cursor.pos
    }
}

impl Document {
    /// The document, and why highlighting couldn't be set up if it couldn't.
    pub(super) fn new(buffer: Buffer) -> (Self, Option<String>) {
        let (syntax, error) = load_syntax(&buffer);
        (Self { buffer, syntax }, error)
    }

    /// An empty, unnamed document.
    pub(super) fn empty() -> Self {
        Self {
            buffer: Buffer::default(),
            syntax: None,
        }
    }

    /// Highlights on `lines`, in the order to paint them.
    pub fn highlights(&self, lines: std::ops::Range<usize>) -> Vec<HighlightSpan<'_>> {
        self.syntax
            .as_ref()
            .map_or_else(Vec::new, |syntax| syntax.highlights(&self.buffer, lines))
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// The file name shown on its tab.
    pub fn name(&self) -> String {
        self.buffer.path().and_then(Path::file_name).map_or_else(
            || "[No Name]".to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// Brings the syntax tree up to date with the edits made since the last call.
    pub(super) fn sync_syntax(&mut self) {
        let changes = self.buffer.take_changes();
        if let Some(syntax) = &mut self.syntax
            && !changes.is_empty()
        {
            syntax.update(&self.buffer, &changes);
        }
    }

    /// Whether this is `path`, however the path was written.
    pub fn is_file(&self, path: &Path) -> bool {
        let Some(own) = self.buffer.path() else {
            return false;
        };
        own == path
            || matches!(
                (own.canonicalize(), path.canonicalize()),
                (Ok(own), Ok(other)) if own == other
            )
    }

    /// An empty, unnamed, untouched buffer, which opening a file may simply replace.
    pub(super) fn is_blank(&self) -> bool {
        self.buffer.path().is_none() && !self.buffer.is_dirty() && self.buffer.len_bytes() == 0
    }
}

/// Highlighting for `buffer`'s language, or why it couldn't be set up.
fn load_syntax(buffer: &Buffer) -> (Option<Syntax>, Option<String>) {
    let Some(language) = buffer.path().and_then(Language::for_path) else {
        return (None, None);
    };
    match Syntax::new(language, buffer) {
        Ok(syntax) => (Some(syntax), None),
        Err(error) => (None, Some(error)),
    }
}
