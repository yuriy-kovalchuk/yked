//! Visual block mode (`Ctrl+V`): deleting, changing and yanking a rectangle, `I` / `A` / `c`
//! typing on every line of it, and putting a yanked block back as a column.

use super::Editor;
use crate::text::{END_OF_LINE, Position};
use crate::vim::indent::{col_at_display, display_col};
use crate::vim::{Mode, Range};

/// Text being typed on a block's first line, to be typed on its other lines at `<Esc>`.
#[derive(Debug, Clone, Copy)]
pub(super) struct BlockInsert {
    /// Where typing began on the first line.
    at: Position,
    /// The first line's length then, to tell what was typed.
    first_len: usize,
    /// The block's last line.
    last: usize,
    /// The screen column the text goes in at on the other lines.
    col: usize,
    /// `$A`: at each line's end instead.
    to_end: bool,
    /// `A`: lines shorter than `col` get spaces up to it; otherwise they are left out.
    pads: bool,
}

impl Editor {
    /// The Visual block between the anchor and the cursor; after `$`, to each line's end.
    pub(super) fn block_selection(&self) -> Range {
        let to_end = self.view.cursor.preferred_col == END_OF_LINE;
        Range::block(
            &self.doc.buffer,
            self.view.anchor,
            self.view.cursor.pos,
            to_end,
        )
    }

    /// The cursor to the block's top left corner.
    pub(super) fn go_to_block_start(&mut self, range: Range, first: usize) {
        if let Range::Chars { start, .. } = range.on_line(&self.doc.buffer, first) {
            self.place_cursor(start);
        }
    }

    /// Takes the block's chars out of each of its lines.
    pub(super) fn delete_block(&mut self, range: Range, first: usize, last: usize) {
        for line in first..=last {
            if let Range::Chars { start, end } = range.on_line(&self.doc.buffer, line)
                && start < end
            {
                self.doc.buffer.remove(start, end);
            }
        }
        self.go_to_block_start(range, first);
    }

    /// `I` / `A` in Visual block mode: typing at the block's left edge / after its right one
    /// (each line's end after `$`), on every line once `<Esc>` is pressed.
    pub(super) fn block_insert(&mut self, append: bool) {
        let Range::Block {
            first,
            last,
            left,
            right,
        } = self.block_selection()
        else {
            return;
        };
        let to_end = right == usize::MAX;
        let col = if append && !to_end { right + 1 } else { left };
        if append && to_end {
            self.mode = Mode::Insert;
            let len = self.doc.buffer.line_len(first);
            self.place_cursor(Position::new(first, len));
            self.begin_block_insert(last, col, true, true);
        } else {
            self.start_block_insert(first, last, col, append);
        }
    }

    /// INSERT mode at screen column `col` of line `first`, to type the same on the lines
    /// down to `last` at `<Esc>`; `pads` short lines with spaces up to `col`.
    pub(super) fn start_block_insert(&mut self, first: usize, last: usize, col: usize, pads: bool) {
        let at = self.at_screen_col(first, col, pads);
        self.mode = Mode::Insert;
        self.place_cursor(at.unwrap_or(Position::new(first, self.doc.buffer.line_len(first))));
        self.begin_block_insert(last, col, false, pads);
    }

    fn begin_block_insert(&mut self, last: usize, col: usize, to_end: bool, pads: bool) {
        let at = self.view.cursor.pos;
        self.view.block_insert = Some(BlockInsert {
            at,
            first_len: self.doc.buffer.line_len(at.line),
            last,
            col,
            to_end,
            pads,
        });
    }

    /// At `<Esc>` after a block's `I`, `A` or `c`: what was typed on the first line (if it
    /// stayed one line) goes on the block's other lines too; where it began, if it did.
    pub(super) fn finish_block_insert(&mut self) -> Option<Position> {
        let insert = self.view.block_insert.take()?;
        let at = insert.at;
        // `<BS>` may have joined the line to the one above: there may be no line `at` any more
        if self.view.cursor.pos.line != at.line {
            return None;
        }
        let added = self
            .doc
            .buffer
            .line_len(at.line)
            .checked_sub(insert.first_len)?;
        if added == 0 {
            return None;
        }
        let typed = self
            .doc
            .buffer
            .text_between(at, Position::new(at.line, at.col + added));
        for line in at.line + 1..=insert.last.min(self.doc.buffer.last_line()) {
            let target = if insert.to_end {
                Some(Position::new(line, self.doc.buffer.line_len(line)))
            } else {
                self.at_screen_col(line, insert.col, insert.pads)
            };
            if let Some(target) = target {
                self.doc.buffer.insert(target, &typed);
            }
        }
        Some(at)
    }

    /// Where screen column `col` of `line` is; a line too short for it is `pad`ded with
    /// spaces up to it, or left out (`None`).
    fn at_screen_col(&mut self, line: usize, col: usize, pad: bool) -> Option<Position> {
        let text = self.doc.buffer.line(line);
        let width = display_col(text.chars(), text.len_chars());
        if width < col {
            if !pad {
                return None;
            }
            let end = Position::new(line, self.doc.buffer.line_len(line));
            self.doc.buffer.insert(end, &" ".repeat(col - width));
            return Some(Position::new(line, self.doc.buffer.line_len(line)));
        }
        Some(Position::new(line, col_at_display(text.chars(), col)))
    }

    /// At most how many bytes [`put_block`](Self::put_block) adds: every row can be padded to the
    /// cursor's column and the block's width.
    pub(super) fn size_of_block(&self, text: &str, count: usize) -> usize {
        let Position { line, col } = self.view.cursor.pos;
        let before = display_col(self.doc.buffer.line(line).chars(), col + 1);
        let rows: Vec<&str> = text.split('\n').collect();
        let copies = (widest(&rows) * rows.len() + text.len()).saturating_mul(count);
        copies.saturating_add(before * rows.len())
    }

    /// `p` / `P` of a yanked block: its lines go one under another from the cursor's column
    /// (after it for `p`), lines added at the end as needed; where text follows, the block's
    /// lines are padded to its width so that text stays in a column. With a `count`, as many
    /// copies go side by side.
    pub(super) fn put_block(&mut self, text: &str, before: bool, count: usize) {
        let Position { line, col } = self.view.cursor.pos;
        let cursor_line = self.doc.buffer.line(line);
        let mut screen_col = display_col(cursor_line.chars(), col);
        if !before && col < cursor_line.len_chars() {
            screen_col = display_col(cursor_line.chars(), col + 1);
        }
        let rows: Vec<&str> = text.split('\n').collect();
        let width = widest(&rows);
        for (offset, row) in rows.iter().enumerate() {
            let target = line + offset;
            if target > self.doc.buffer.last_line() {
                let last = self.doc.buffer.last_line();
                let end = Position::new(last, self.doc.buffer.line_len(last));
                self.doc.buffer.insert(end, "\n");
            }
            let at = self
                .at_screen_col(target, screen_col, true)
                .expect("padded lines always reach the column");
            let has_text_after = at.col < self.doc.buffer.line_len(target);
            let padding = " ".repeat(width - row.chars().count());
            let copies = format!("{row}{padding}").repeat(count);
            // nothing to keep in a column: the last copy needs no padding
            let end = if has_text_after { 0 } else { padding.len() };
            self.doc.buffer.insert(at, &copies[..copies.len() - end]);
        }
        let top = self.doc.buffer.line(line);
        self.place_cursor(Position::new(line, col_at_display(top.chars(), screen_col)));
    }

    /// `O` in Visual block mode: the cursor goes to the other corner on its own line.
    pub(super) fn swap_block_corner(&mut self) {
        let (anchor, cursor) = (self.view.anchor, self.view.cursor.pos);
        let col_of = |pos: Position| display_col(self.doc.buffer.line(pos.line).chars(), pos.col);
        let (anchor_col, cursor_col) = (col_of(anchor), col_of(cursor));
        let at = |line: usize, col: usize| {
            Position::new(
                line,
                col_at_display(self.doc.buffer.line(line).chars(), col),
            )
        };
        self.view.anchor = at(anchor.line, cursor_col);
        let new_cursor = at(cursor.line, anchor_col);
        self.place_cursor(new_cursor);
    }
}

/// How many chars the longest of `rows` has.
fn widest(rows: &[&str]) -> usize {
    rows.iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, type_keys};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn a_block_is_deleted_yanked_and_put_back_as_a_column() {
        assert_normal(&[
            ("|abc\nabc\nabc", "<C-v>jld", "|c\nc\nabc"),
            ("a|bcd\nabcd", "<C-v>jlx", "a|d\nad"),
            ("|abc\nab\na", "l<C-v>jjld", "|c\n\n"),
            ("|abc\nabc", "<C-v>j$d", "|\n"),
            ("|ab\ncd", "<C-v>jyP", "|aab\nccd"),
            ("|ab\ncd", "<C-v>jy$p", "ab|a\ncdc"),
            ("|ab\ncd", "<C-v>jdp", "b|a\ndc"),
            ("|xy\nz", "<C-v>jy$p", "xy|x\nz z"),
            ("|ab\nx", "<C-v>yjp", "ab\nx|a"),
            ("|ab\ncd", "<C-v>jlD", "|\n"),
        ]);
    }

    #[test]
    fn i_a_and_c_type_on_every_line_of_the_block() {
        assert_normal(&[
            ("|abc\nabc\nabc", "l<C-v>jjI-<Esc>", "a|-bc\na-bc\na-bc"),
            ("|abc\nabc", "<C-v>jlA-<Esc>", "ab|-c\nab-c"),
            ("|abc\na", "l<C-v>jA-<Esc>", "ab|-c\na -"),
            ("|abc\nabcd", "<C-v>j$A;<Esc>", "abc|;\nabcd;"),
            ("|abc\nabc", "l<C-v>jcX<Esc>", "a|Xc\naXc"),
            ("|abc\na\nabc", "l<C-v>jjI-<Esc>", "a|-bc\na-\na-bc"),
            ("|abc\n\nabc", "l<C-v>jjI-<Esc>", "a|-bc\n\na-bc"),
            ("|abc\nabc", "<C-v>jI<CR><Esc>", "\n|abc\nabc"),
            ("|abc\nabc", "<C-v>jI-<Esc>u", "|abc\nabc"),
        ]);
    }

    #[test]
    fn keys_that_act_on_the_whole_block() {
        assert_normal(&[
            ("|ab\nab", "<C-v>jU", "|Ab\nAb"),
            ("|ab\nab", "<C-v>j~", "|Ab\nAb"),
            ("|ab\nab", "<C-v>jrx", "|xb\nxb"),
            ("|1 1\n1 1", "l<C-v>jl<C-a>", "1| 2\n1 2"),
            ("|a\nb", "<C-v>j><Esc>", "  a\n|  b"),
            ("ab|c\nabc", "<C-v>jhOhd", "a|c\nac"),
        ]);
        assert_eq!(
            type_keys("|ab\ncd", "<C-v>j"),
            ("ab\n|cd".to_string(), Mode::VisualBlock)
        );
        assert_eq!(
            type_keys("|ab", "<C-v>v"),
            ("|ab".to_string(), Mode::Visual)
        );
        assert_eq!(
            type_keys("|ab", "v<C-v><C-v>"),
            ("|ab".to_string(), Mode::Normal)
        );
    }

    #[test]
    fn a_block_insert_that_joins_its_line_to_the_one_above_ends_there() {
        for keys in ["<C-v>I<BS><Esc>", "<C-v>c<BS><Esc>", "<C-v>I<C-u><Esc>"] {
            let editor = crate::testing::editor_after(
                crate::text::Buffer::from_text("a\nb"),
                &format!("G0{keys}"),
            );
            assert_eq!(editor.buffer().line_count(), 1, "{keys}");
        }
    }

    #[test]
    fn a_padded_block_put_too_many_times_is_refused() {
        let text = format!("{}{}", "x".repeat(10_000), "\n".repeat(3_000));
        let editor = editor_after(Buffer::from_text(&text), "<C-v>G$y1000P");
        assert!(editor.status().unwrap().contains("too long"));
        assert_eq!(editor.buffer().text(), text);
    }
}
