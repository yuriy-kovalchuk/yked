//! Where things were drawn on the last frame, and what a mouse position points at.

use ratatui::layout::Rect;
use unicode_width::UnicodeWidthChar;

use super::text_line::char_width;
use super::{commit, git};
use crate::editor::{Editor, WindowId};
use crate::input::Key;
use crate::session::MouseTarget;
use crate::text::Position;

/// Where things were drawn on the last frame, to turn a mouse position into what it points at.
#[derive(Debug, Default, Clone)]
pub struct ScreenLayout {
    pub(super) windows: Vec<WindowLayout>,
    pub(super) tree_rows: Option<(Rect, usize)>,
    /// The Project tool window's right edge, which a drag moves.
    pub(super) tree_edge: Option<Rect>,
    /// The branch in the status bar, which opens the Git Branches popup.
    pub(super) branch: Option<Rect>,
    /// The divider columns between side-by-side windows, which a drag moves.
    pub(super) dividers: Vec<Rect>,
    /// The popup's result rows and the first shown, while a popup is open.
    pub(super) popup_rows: Option<(Rect, usize)>,
    /// Where the Commit dialog drew its panes and keys, while nothing covers it.
    pub(super) commit: Option<commit::Drawn>,
    /// Where each key of the leader's guide is, while it shows.
    pub(super) which_key: Vec<Rect>,
    /// Where the Git panel drew its dividers and rows, while nothing covers it.
    pub(super) git: Option<git::Drawn>,
    /// The keys along the bottom of what is on top, where they can be clicked.
    pub(super) keys: Vec<(Rect, Key)>,
    /// Whether a popup, panel or the leader's guide was drawn over the windows: the terminal
    /// draws images over text, so they would cover it.
    pub(super) covered: bool,
}

/// Where one window's parts were drawn.
#[derive(Debug, Clone)]
pub(super) struct WindowLayout {
    pub(super) id: WindowId,
    pub(super) tabs: Vec<(std::ops::Range<u16>, usize)>,
    pub(super) tab_bar: Rect,
    /// The gutter and the text together.
    pub(super) text: Rect,
    /// The text alone.
    pub(super) body: Rect,
    /// The git blame column, while the file is annotated.
    pub(super) annotations: Option<Rect>,
}

impl ScreenLayout {
    /// Whether the windows' images may show: not while something is drawn over them.
    pub fn shows_images(&self) -> bool {
        !self.covered
    }

    pub fn target_at(&self, editor: &Editor, x: u16, y: u16) -> MouseTarget {
        let point = ratatui::layout::Position::new(x, y);
        if let Some(index) = self.which_key.iter().position(|key| key.contains(point)) {
            return MouseTarget::WhichKey(index);
        }
        if let Some((_, key)) = self.keys.iter().find(|(area, _)| area.contains(point)) {
            return MouseTarget::Key(*key);
        }
        // the panel counts as its rows, so its own parts are asked about first
        if let Some(target) = self.git.as_ref().and_then(|it| it.target_at(point)) {
            return target;
        }
        // the popup covers everything else while it is open
        if let Some((rows, top)) = self.popup_rows {
            if !rows.contains(point) {
                return MouseTarget::Nothing;
            }
            if let Some(target) = self.commit.as_ref().and_then(|it| it.target_at(point)) {
                return target;
            }
            return MouseTarget::PopupRow(top + usize::from(y - rows.y));
        }
        if self.branch.is_some_and(|branch| branch.contains(point)) {
            return MouseTarget::Branch;
        }
        if self.tree_edge.is_some_and(|edge| edge.contains(point)) {
            return MouseTarget::TreeEdge(x);
        }
        if self.dividers.iter().any(|divider| divider.contains(point)) {
            // the edge before the window right of the divider
            let right = ratatui::layout::Position::new(x + 1, y);
            let window = self
                .windows
                .iter()
                .find(|window| window.tab_bar.contains(right) || window.text.contains(right));
            if let Some(window) = window {
                return MouseTarget::WindowEdge {
                    window: window.id,
                    vertical: true,
                    at: x,
                };
            }
        }
        let top = self.windows.iter().map(|window| window.tab_bar.y).min();
        for window in &self.windows {
            if window.tab_bar.contains(point) {
                // past the tabs of a window with one above it, a drag moves its top edge
                let edge = if top.is_some_and(|top| window.tab_bar.y > top) {
                    MouseTarget::WindowEdge {
                        window: window.id,
                        vertical: false,
                        at: y,
                    }
                } else {
                    MouseTarget::Nothing
                };
                return window
                    .tabs
                    .iter()
                    .find(|(columns, _)| columns.contains(&x))
                    .map_or(edge, |&(_, index)| MouseTarget::Tab(window.id, index));
            }
            if window
                .annotations
                .is_some_and(|column| column.contains(point))
            {
                let line = self.text_position(editor, window.id, x, y).line;
                return MouseTarget::Annotation(window.id, line);
            }
            if window.text.contains(point) {
                let pos = self.text_position(editor, window.id, x, y);
                return MouseTarget::Text(window.id, pos);
            }
        }
        match self.tree_rows {
            Some((rows, top)) if rows.contains(point) => {
                MouseTarget::TreeRow(top + usize::from(y - rows.y))
            }
            _ => MouseTarget::Nothing,
        }
    }

    /// The text position in `window` drawn nearest to (`x`, `y`); outside its text, the
    /// closest edge, so a drag keeps selecting when it strays.
    pub fn text_position(&self, editor: &Editor, window: WindowId, x: u16, y: u16) -> Position {
        let Some(body) = self.window(window).map(|layout| layout.body) else {
            return editor.cursor().pos;
        };
        let x = x.clamp(body.x, body.right().saturating_sub(1).max(body.x));
        let y = y.clamp(body.y, body.bottom().saturating_sub(1).max(body.y));
        let content = editor.window(window);
        if let Some(preview) = &content.view.preview {
            let lines = preview.lines.borrow();
            let line =
                (preview.top.get() + usize::from(y - body.y)).min(lines.len().saturating_sub(1));
            let screen_col = usize::from(x - body.x);
            let mut shown = 0;
            let col = lines.get(line).map_or(0, |text| {
                text.chars()
                    .take_while(|c| {
                        shown += c.width().unwrap_or(0);
                        shown <= screen_col
                    })
                    .count()
            });
            return Position::new(line, col);
        }
        let viewport = content.view.viewport.get();
        let buffer = content.document.buffer();
        // a row a closed fold takes shows its first line
        let folds = &content.view.folds;
        let row = folds.row_of(viewport.top) + usize::from(y - body.y);
        let line = folds.line_at_row(row).min(buffer.last_line());
        let screen_col = viewport.left + usize::from(x - body.x);
        let mut shown = 0;
        let col = buffer
            .line(line)
            .chars()
            .take_while(|&c| {
                shown += char_width(c, shown);
                shown <= screen_col
            })
            .count();
        Position::new(line, col)
    }

    /// Lines of text `window` shows.
    pub fn text_height(&self, window: WindowId) -> usize {
        self.window(window)
            .map_or(0, |layout| layout.body.height.into())
    }

    fn window(&self, id: WindowId) -> Option<&WindowLayout> {
        self.windows.iter().find(|window| window.id == id)
    }
}
