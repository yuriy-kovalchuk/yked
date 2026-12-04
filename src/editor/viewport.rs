use super::Editor;
use crate::action::Scroll;
use crate::text::{Cursor, Position};
use crate::vim::last_col;

impl Editor {
    /// Vim's scrolling keys (`Ctrl+D`, `Ctrl+F`, `Ctrl+E`, `zz` ...) in the active window.
    pub(super) fn scroll(&mut self, scroll: Scroll, count: Option<usize>) {
        let height = self.text_height();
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
            Scroll::CursorToTop => self.put_cursor_line(count, |_| 0),
            Scroll::CursorToMiddle => self.put_cursor_line(count, |height| height / 2),
            Scroll::CursorToBottom => {
                self.put_cursor_line(count, |height| height.saturating_sub(1))
            }
        }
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
    fn scroll_half_page(&mut self, down: bool, lines: usize, height: usize) {
        let last = self.doc.buffer.line_count() - 1;
        let line = self.view.cursor.pos.line;
        let mut viewport = self.view.viewport.get();
        if down {
            let lowest_top = last.saturating_sub(height.saturating_sub(1));
            viewport.top = (viewport.top + lines).min(lowest_top.max(viewport.top));
            self.keep_column_on((line + lines).min(last));
        } else {
            viewport.top = viewport.top.saturating_sub(lines);
            self.keep_column_on(line.saturating_sub(lines));
        }
        self.view.viewport.set(viewport);
    }

    /// `zt` / `zz` / `zb`: the cursor's line (line `count` if given) goes `rows(height)` rows
    /// down the window.
    fn put_cursor_line(&mut self, count: Option<usize>, rows: impl Fn(usize) -> usize) {
        if let Some(count) = count {
            let line = (count.max(1) - 1).min(self.doc.buffer.line_count() - 1);
            self.keep_column_on(line);
        }
        let mut viewport = self.view.viewport.get();
        viewport.top = self
            .view
            .cursor
            .pos
            .line
            .saturating_sub(rows(self.text_height()));
        self.view.viewport.set(viewport);
    }

    /// How many lines of text the active window shows: its height less its tab bar.
    fn text_height(&self) -> usize {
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
    /// Scrolls just enough to keep (`line`, `screen_col`) inside a `width` x `height` area.
    pub fn follow(&mut self, line: usize, screen_col: usize, width: usize, height: usize) {
        self.top = scroll_to(self.top, line, height);
        self.left = scroll_to(self.left, screen_col, width);
    }
}

fn scroll_to(start: usize, target: usize, size: usize) -> usize {
    if size == 0 || target < start {
        target
    } else if target >= start + size {
        target + 1 - size
    } else {
        start
    }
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
        assert_eq!(scrolled("l<C-d>"), (10, 1, 10));
        assert_eq!(scrolled("<C-d><C-d><C-u>"), (10, 0, 10));
        assert_eq!(scrolled("5<C-d>"), (5, 0, 5));
        assert_eq!(scrolled("<C-u>"), (0, 0, 0));
        // the view stops once the last line shows; the cursor goes on to it
        assert_eq!(scrolled("<C-d><C-d><C-d><C-d><C-d>"), (49, 0, 29));
    }

    #[test]
    fn pages_and_lines_scroll_the_view_and_keep_the_cursor_on_it() {
        assert_eq!(scrolled("<C-f>"), (19, 0, 19));
        assert_eq!(scrolled("2<C-f>"), (38, 0, 38));
        assert_eq!(scrolled("<C-f><C-b>"), (19, 0, 0));
        assert_eq!(scrolled("<C-e>"), (1, 0, 1));
        assert_eq!(scrolled("3<C-e><C-y>"), (3, 0, 2));
    }

    #[test]
    fn z_keys_put_the_cursor_line_at_the_top_middle_or_bottom() {
        assert_eq!(scrolled("30Gzt"), (29, 0, 29));
        assert_eq!(scrolled("30Gzz"), (29, 0, 19));
        assert_eq!(scrolled("30Gzb"), (29, 0, 9));
        assert_eq!(scrolled("40zt"), (39, 0, 39));
        assert_eq!(scrolled("3Gzz"), (2, 0, 0));
    }

    #[test]
    fn scrolling_in_visual_mode_extends_the_selection() {
        let text = vec!["abc"; 50].join("\n");
        let editor = editor_after(Buffer::from_text(&text), "V<C-d>");
        assert_eq!(editor.mode(), Mode::VisualLine);
        assert_eq!(editor.cursor().pos, Position::new(10, 0));
    }

    #[test]
    fn stays_put_while_the_cursor_is_visible() {
        let mut viewport = Viewport { top: 5, left: 0 };
        viewport.follow(10, 3, 80, 10);
        assert_eq!(viewport, Viewport { top: 5, left: 0 });
    }

    #[test]
    fn scrolls_the_minimum_to_reveal_the_cursor() {
        let mut viewport = Viewport { top: 5, left: 10 };
        viewport.follow(15, 2, 80, 10);
        assert_eq!(viewport, Viewport { top: 6, left: 2 });
        viewport.follow(0, 100, 80, 10);
        assert_eq!(viewport, Viewport { top: 0, left: 21 });
    }
}
