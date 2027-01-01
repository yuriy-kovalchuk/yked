//! One open file (its text and highlighting), and a view of it: the cursor and scroll position
//! of one tab showing it. Two splits on one file share the document, each with its own view.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;

use super::Viewport;
use crate::graphics::Placement;
use crate::syntax::{HighlightSpan, Language, LanguageChoice, Syntax};
use crate::text::{Buffer, Cursor, Position, TextChange};

pub struct Document {
    pub(super) buffer: Buffer,
    /// Highlighting for the buffer, when its language is known.
    pub(super) syntax: Option<Syntax>,
    /// Which language it is taken for.
    language: LanguageChoice,
    /// Where the text was changed, oldest first, for `g;` and `g,`.
    pub(super) changes: Vec<Position>,
    /// The change `g;` / `g,` last went to; `changes.len()` when none.
    pub(super) change_index: usize,
    /// Marks `a` to `z`, set with `m{a-z}`.
    pub(super) marks: HashMap<char, Position>,
    /// Where the cursor was before the last jump: the `'` mark, for `''`.
    pub(super) context: Option<Position>,
}

/// How many changes a document remembers, as vim.
const MAX_CHANGES: usize = 100;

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
    /// The folds closed in this view (`zc`, `zM`).
    pub folds: super::Folds,
    /// Set when the cursor jumped somewhere (a search result): the next frame centres it.
    pub center_cursor: Cell<bool>,
    /// A Markdown tab's rendered page, while the tab shows it instead of the text.
    pub preview: Option<super::Preview>,
    /// An SVG tab shows its picture instead of its markup (`<Tab>`).
    pub picture: Cell<bool>,
    /// An image file this view shows instead of text, in screen cells, while drawing.
    pub image: RefCell<Option<Placement>>,
    /// The last Visual selection: its anchor, cursor and mode, for `gv`.
    pub(super) last_visual: Option<(Position, Position, crate::vim::Mode)>,
    /// Where INSERT mode was last left, for `gi`.
    pub(super) last_insert: Option<Position>,
    /// Where typing began (or the cursor was last moved to) in this INSERT session:
    /// `Ctrl+W` and `Ctrl+U` stop there first.
    pub(super) insert_start: Option<Position>,
    /// After `Ctrl+O` in INSERT mode, until its command is done.
    pub(super) insert_command: Option<super::edit::InsertCommand>,
    /// Text typed after a block's `I`, `A` or `c`, to go on its other lines at `<Esc>`.
    pub(super) block_insert: Option<super::block::BlockInsert>,
    /// In REPLACE mode, the chars typed over, last first (`None` where a char was added past
    /// the line's end), so `<BS>` can put them back.
    pub(super) replaced: Vec<Option<char>>,
}

impl View {
    pub fn cursor(&self) -> Position {
        self.cursor.pos
    }
}

impl Document {
    /// The document, and why highlighting couldn't be set up if it couldn't.
    pub(super) fn new(buffer: Buffer) -> (Self, Option<String>) {
        let mut document = Self {
            buffer,
            ..Self::empty()
        };
        let error = document.load_syntax();
        (document, error)
    }

    /// An empty, unnamed document.
    pub(super) fn empty() -> Self {
        Self {
            buffer: Buffer::default(),
            syntax: None,
            language: LanguageChoice::ByName,
            changes: Vec::new(),
            change_index: 0,
            marks: HashMap::new(),
            context: None,
        }
    }

    /// Remembers a change at `pos`; one on the same line as the last takes its place, so
    /// typing a line is one entry.
    pub(super) fn record_change(&mut self, pos: Position) {
        if self
            .changes
            .last()
            .is_some_and(|last| last.line == pos.line)
        {
            self.changes.pop();
        }
        self.changes.push(pos);
        if self.changes.len() > MAX_CHANGES {
            self.changes.remove(0);
        }
        self.change_index = self.changes.len();
    }

    /// Highlights on `lines`, in the order to paint them.
    pub fn highlights(&self, lines: std::ops::Range<usize>) -> Vec<HighlightSpan<'_>> {
        self.syntax
            .as_ref()
            .map_or_else(Vec::new, |syntax| syntax.highlights(&self.buffer, lines))
    }

    /// The syntax nodes around `pos`, the smallest first (none without a grammar).
    pub fn nodes_around(&self, pos: Position) -> Vec<(Position, Position)> {
        self.syntax
            .as_ref()
            .map_or_else(Vec::new, |syntax| syntax.nodes_around(&self.buffer, pos))
    }

    /// `if` / `af`, `ic` / `ac`: the function or class around `pos` (the `count`th out), or
    /// the next one; none without a grammar.
    pub fn syntax_object(
        &self,
        object: crate::syntax::SyntaxObject,
        pos: Position,
        around: bool,
        count: usize,
    ) -> Option<(Position, Position)> {
        let syntax = self.syntax.as_ref()?;
        syntax.object(&self.buffer, object, pos, around, count)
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

    /// The file is saved as `path` from now on, highlighted for its new name.
    pub(super) fn rename(&mut self, path: std::path::PathBuf) {
        self.buffer.set_path(path);
        self.load_syntax();
    }

    /// Takes `buffer` in place of its own (read again, or moved), as a new document, still in
    /// the language picked for it; why highlighting couldn't be set up if it couldn't.
    pub(super) fn replace_buffer(&mut self, buffer: Buffer) -> Option<String> {
        *self = Self {
            buffer,
            language: self.language,
            ..Self::empty()
        };
        self.load_syntax()
    }

    /// The language it is in, by its name or as picked.
    pub(super) fn language(&self) -> Option<Language> {
        self.language.language(self.buffer.path())
    }

    pub(super) fn language_choice(&self) -> LanguageChoice {
        self.language
    }

    /// Takes it for `choice` from now on; why highlighting couldn't be set up if it couldn't.
    pub(super) fn set_language(&mut self, choice: LanguageChoice) -> Option<String> {
        self.language = choice;
        self.load_syntax()
    }

    /// Sets highlighting up for its language, or says why it couldn't be.
    fn load_syntax(&mut self) -> Option<String> {
        let loaded = self
            .language()
            .map(|language| Syntax::new(language, &self.buffer))
            .transpose();
        let (syntax, error) = match loaded {
            Ok(syntax) => (syntax, None),
            Err(error) => (None, Some(error)),
        };
        self.syntax = syntax;
        error
    }

    /// Writes the file; one that another program changed since it was read only with `force`.
    pub(super) fn save(&mut self, force: bool) -> std::io::Result<()> {
        if !force && self.buffer.is_changed_outside() {
            return Err(std::io::Error::other(format!(
                "\"{}\" changed on disk since it was read (:w! writes over it, :e! reads it again)",
                self.name()
            )));
        }
        self.buffer.save()
    }

    /// The lines folds can cover, outer ones first: by the syntax tree, or else by indent (a
    /// line and the more indented lines after it).
    pub(super) fn fold_ranges(&self) -> Vec<(usize, usize)> {
        match &self.syntax {
            Some(syntax) => syntax.fold_ranges(),
            None => indent_folds(&self.buffer),
        }
    }

    /// Brings the syntax tree up to date with the edits made since the last call, and moves
    /// marks and changes with them; returns the edits, for what else follows them.
    pub(super) fn sync_syntax(&mut self) -> Vec<TextChange> {
        let changes = self.buffer.take_changes();
        if changes.is_empty() {
            return changes;
        }
        if let Some(syntax) = &mut self.syntax {
            syntax.update(&self.buffer, &changes);
        }
        let follow = |pos: Position| changes.iter().fold(pos, |pos, change| change.follow(pos));
        self.marks.values_mut().for_each(|pos| *pos = follow(*pos));
        self.changes.iter_mut().for_each(|pos| *pos = follow(*pos));
        self.context = self.context.map(follow);
        changes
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

/// Folds by indent, for files without a grammar: each line followed by more indented lines
/// folds them (blank lines inside count, blank lines after don't).
fn indent_folds(buffer: &Buffer) -> Vec<(usize, usize)> {
    let indents: Vec<Option<usize>> = (0..buffer.line_count())
        .map(|line| {
            let text = buffer.line(line);
            let blank = text.chars().all(char::is_whitespace);
            (!blank).then(|| text.chars().take_while(|c| *c == ' ' || *c == '\t').count())
        })
        .collect();
    let mut ranges = Vec::new();
    for (line, indent) in indents.iter().enumerate() {
        let Some(indent) = *indent else {
            continue;
        };
        let last = indents[line + 1..]
            .iter()
            .take_while(|other| other.is_none_or(|other| other > indent))
            .enumerate()
            .filter(|(_, other)| other.is_some())
            .last()
            .map(|(offset, _)| line + 1 + offset);
        if let Some(last) = last {
            ranges.push((line, last));
        }
    }
    ranges
}
