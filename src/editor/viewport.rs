//! Scrolling: what stays visible around the cursor (`scrolloff`), `Ctrl+D` / `Ctrl+U` and
//! `zz`, and keeping the cursor's column when a line moves sideways.

use super::{Editor, Folds};
use crate::action::Scroll;

/// Lines kept above and below the cursor when the view scrolls (LazyVim's `scrolloff`).
pub const SCROLL_OFF: usize = 4;
/// Columns kept left and right of the cursor (LazyVim's `sidescrolloff`).
pub const SIDE_SCROLL_OFF: usize = 8;

/// The margin a window `size` rows or columns big can keep on both sides of the cursor.
pub fn margin(off: usize, size: usize) -> usize {
    off.min(size.saturating_sub(1) / 2)
}
use crate::text::{Cursor, Position};
use crate::vim::last_col;

impl Editor {
    /// Vim's scrolling keys (`Ctrl+D`, `Ctrl+F`, `Ctrl+E`, `zz` ...) in the active window.
    pub(super) fn scroll(&mut self, scroll: Scroll, count: Option<usize>) {
        let height = self.text_height();
        if self.is_previewing() {
            self.preview_scroll_by_keys(scroll, count, height);
            return;
        }
        let lines = |count: usize, down: bool| {
            let lines = count as isize;
            if down { lines } else { -lines }
        };
        match scroll {
            Scroll::HalfPage { down } => {
                self.scroll_half_page(down, count.unwrap_or(height / 2).max(1), height)
            }
            Scroll::Page { down } => {
                let page = height.saturating_sub(2).max(1) * count.unwrap_or(1);
                self.scroll_by(lines(page, down), height);
            }
            Scroll::Line { down } => self.scroll_by(lines(count.unwrap_or(1), down), height),
            // with scrolloff, "the top" is that many lines down, "the bottom" up
            Scroll::CursorToTop => self.put_cursor_line(count, |height| margin(SCROLL_OFF, height)),
            Scroll::CursorToMiddle => self.put_cursor_line(count, |height| height / 2),
            Scroll::CursorToBottom => self.put_cursor_line(count, |height| {
                height.saturating_sub(1 + margin(SCROLL_OFF, height))
            }),
        }
    }

    /// The first and last line the active window shows, for `M`.
    pub(super) fn window_lines(&self) -> (usize, usize) {
        let folds = &self.view.folds;
        let top = self.view.viewport.get().top;
        let bottom = folds.line_at_row(folds.row_of(top) + self.text_height() - 1);
        (top, folds.around(bottom).map_or(bottom, |(_, end)| end))
    }

    /// The cursor goes to `line`, aiming for the column it remembers.
    pub(super) fn keep_column_on(&mut self, line: usize) {
        let preferred_col = self.view.cursor.preferred_col;
        let col = preferred_col.min(last_col(&self.doc.buffer, line, self.mode));
        self.view.cursor = Cursor {
            pos: Position::new(line, col),
            preferred_col,
        };
    }

    /// `Ctrl+D` / `Ctrl+U`: the view and the cursor move `lines` together; the view stops
    /// once the last line shows, the cursor at the first or last line.
    /// Counted in screen rows, a closed fold being one.
    fn scroll_half_page(&mut self, down: bool, lines: usize, height: usize) {
        let folds = self.view.folds.clone();
        let last = folds.row_of(self.doc.buffer.last_line());
        let row = folds.row_of(self.view.cursor.pos.line);
        let mut viewport = self.view.viewport.get();
        let top = folds.row_of(viewport.top);
        if down {
            let lowest_top = last.saturating_sub(height.saturating_sub(1));
            viewport.top = folds.line_at_row((top + lines).min(lowest_top.max(top)));
            self.keep_column_on(folds.line_at_row((row + lines).min(last)));
        } else {
            viewport.top = folds.line_at_row(top.saturating_sub(lines));
            self.keep_column_on(folds.line_at_row(row.saturating_sub(lines)));
        }
        self.view.viewport.set(viewport);
        self.keep_cursor_in_view(height);
    }

    /// The cursor moved onto the lines the view shows, `SCROLL_OFF` from its edges (but for
    /// the text's own first and last lines), keeping its column where it can.
    pub(super) fn keep_cursor_in_view(&mut self, height: usize) {
        // in screen rows, a closed fold being one
        let folds = self.view.folds.clone();
        let last = folds.row_of(self.doc.buffer.last_line());
        let top = folds.row_of(self.view.viewport.get().top);
        let bottom = (top + height.saturating_sub(1)).min(last);
        let margin = margin(SCROLL_OFF, height);
        let highest = if top == 0 {
            0
        } else {
            (top + margin).min(bottom)
        };
        let lowest = if bottom >= last {
            last
        } else {
            bottom.saturating_sub(margin).max(highest)
        };
        let row = folds.row_of(self.view.cursor.pos.line);
        if !(highest..=lowest).contains(&row) {
            self.keep_column_on(folds.line_at_row(row.clamp(highest, lowest)));
        }
    }

    /// `zt` / `zz` / `zb`: the cursor's line (line `count` if given) goes `rows(height)` rows
    /// down the window.
    fn put_cursor_line(&mut self, count: Option<usize>, rows: impl Fn(usize) -> usize) {
        if let Some(count) = count {
            let line = (count.max(1) - 1).min(self.doc.buffer.last_line());
            self.keep_column_on(line);
        }
        let folds = &self.view.folds;
        let mut viewport = self.view.viewport.get();
        let row = folds.row_of(self.view.cursor.pos.line);
        viewport.top = folds.line_at_row(row.saturating_sub(rows(self.text_height())));
        self.view.viewport.set(viewport);
    }

    /// How many lines of text the active window shows: its height less its tab bar.
    pub(super) fn text_height(&self) -> usize {
        self.layout
            .arrange(self.windows_area.get())
            .into_iter()
            .find(|(id, _)| *id == self.active_window)
            .map_or(1, |(_, area)| {
                usize::from(area.height.saturating_sub(1)).max(1)
            })
    }
}

/// The part of the buffer on screen: first visible line and first visible screen column.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub top: usize,
    pub left: usize,
}

impl Viewport {
    /// Scrolls just enough to keep (`line`, `screen_col`) inside a `width` x `height` area,
    /// with `SCROLL_OFF` lines and `SIDE_SCROLL_OFF` columns around it where there is room;
    /// below `last_line`, the text's last, no margin is kept, so the view never scrolls past it.
    /// Lines are counted as screen rows, a fold in `folds` being one.
    pub fn follow(
        &mut self,
        line: usize,
        screen_col: usize,
        (width, height): (usize, usize),
        last_line: usize,
        folds: &Folds,
    ) {
        let top = scroll_to(
            folds.row_of(self.top),
            folds.row_of(line),
            height,
            margin(SCROLL_OFF, height),
            Some(folds.row_of(last_line)),
        );
        self.top = folds.line_at_row(top);
        self.left = scroll_to(
            self.left,
            screen_col,
            width,
            margin(SIDE_SCROLL_OFF, width),
            None,
        );
    }
}

/// Where a window `size` big, starting at `start`, starts so that `target` and `margin` on
/// each side of it show; past `last`, no margin is asked for.
fn scroll_to(
    start: usize,
    target: usize,
    size: usize,
    margin: usize,
    last: Option<usize>,
) -> usize {
    if size == 0 {
        return target;
    }
    let after = last.map_or(target + margin, |last| {
        (target + margin).min(last.max(target))
    });
    let lowest = (after + 1).saturating_sub(size);
    let highest = target.saturating_sub(margin);
    start.max(lowest).min(highest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::editor_after;
    use crate::text::Buffer;
    use crate::vim::Mode;

    /// After `keys` on 50 lines of `abc`, in a window showing 21 of them: the cursor's line
    /// and column, and the first line shown.
    fn scrolled(keys: &str) -> (usize, usize, usize) {
        let text = vec!["abc"; 50].join("\n");
        let editor = editor_after(Buffer::from_text(&text), keys);
        let Position { line, col } = editor.cursor().pos;
        (line, col, editor.view().viewport.get().top)
    }

    #[test]
    fn half_pages_move_the_view_and_the_cursor_together() {
        // scrolloff: the cursor stays 4 lines from the window's top
        assert_eq!(scrolled("l<C-d>"), (14, 1, 10));
        assert_eq!(scrolled("<C-d><C-d><C-u>"), (14, 0, 10));
        assert_eq!(scrolled("5<C-d>"), (9, 0, 5));
        assert_eq!(scrolled("<C-u>"), (0, 0, 0));
        // the view stops once the last line shows; the cursor goes on to it
        assert_eq!(scrolled("<C-d><C-d><C-d><C-d><C-d>"), (49, 0, 29));
    }

    #[test]
    fn pages_and_lines_scroll_the_view_and_keep_the_cursor_on_it() {
        assert_eq!(scrolled("<C-f>"), (23, 0, 19));
        assert_eq!(scrolled("2<C-f>"), (42, 0, 38));
        assert_eq!(scrolled("<C-f><C-b>"), (16, 0, 0));
        assert_eq!(scrolled("<C-e>"), (5, 0, 1));
        assert_eq!(scrolled("3<C-e><C-y>"), (7, 0, 2));
    }

    #[test]
    fn z_keys_put_the_cursor_line_at_the_top_middle_or_bottom() {
        // zt and zb keep scrolloff's 4 lines
        assert_eq!(scrolled("30Gzt"), (29, 0, 25));
        assert_eq!(scrolled("30Gzz"), (29, 0, 19));
        assert_eq!(scrolled("30Gzb"), (29, 0, 13));
        assert_eq!(scrolled("40zt"), (39, 0, 35));
        assert_eq!(scrolled("3Gzz"), (2, 0, 0));
    }

    #[test]
    fn scrolling_in_visual_mode_extends_the_selection() {
        let text = vec!["abc"; 50].join("\n");
        let editor = editor_after(Buffer::from_text(&text), "V<C-d>");
        assert_eq!(editor.mode(), Mode::VisualLine);
        assert_eq!(editor.cursor().pos, Position::new(14, 0));
    }

    #[test]
    fn stays_put_while_the_cursor_is_visible() {
        let mut viewport = Viewport { top: 5, left: 0 };
        viewport.follow(10, 3, (80, 10), 100, &Folds::default());
        assert_eq!(viewport, Viewport { top: 5, left: 0 });
    }

    #[test]
    fn scrolls_the_minimum_to_reveal_the_cursor_with_a_margin() {
        // 4 lines stay below the cursor, 8 columns left of it
        let mut viewport = Viewport { top: 5, left: 10 };
        viewport.follow(15, 2, (80, 10), 100, &Folds::default());
        assert_eq!(viewport, Viewport { top: 10, left: 0 });
        viewport.follow(0, 100, (80, 10), 100, &Folds::default());
        assert_eq!(viewport, Viewport { top: 0, left: 29 });
        // 4 lines stay above
        let mut viewport = Viewport { top: 10, left: 0 };
        viewport.follow(12, 0, (80, 10), 100, &Folds::default());
        assert_eq!(viewport.top, 8);
        // near the end there are no lines to keep below: the view stops at the last line
        let mut viewport = Viewport { top: 0, left: 0 };
        viewport.follow(19, 0, (80, 10), 19, &Folds::default());
        assert_eq!(viewport.top, 10);
        // a tiny window keeps what margin it can
        let mut viewport = Viewport { top: 0, left: 0 };
        viewport.follow(10, 0, (80, 3), 100, &Folds::default());
        assert_eq!(viewport.top, 9);
    }
}
