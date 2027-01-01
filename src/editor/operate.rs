//! Operators, `p`/`P` and Visual-mode selection handling.

use super::edit::swap_case;
use super::{Editor, Flash, position_after};
use crate::action::PutStyle;
use crate::text::{Cursor, Position};
use crate::vim::register::Register;
use crate::vim::{
    Mode, Motion, MotionContext, Operator, Range, TextObject, first_non_blank, indent, last_col,
};

/// The most bytes one put may add: a mistyped count must not fill the memory.
const MAX_PUT: usize = 64 << 20;

impl Editor {
    pub(super) fn operate_motion(
        &mut self,
        operator: Operator,
        motion: Motion,
        count: Option<usize>,
        register: Option<char>,
    ) {
        if let Motion::JumpLabels { nodes } = motion {
            self.start_jump_labels(nodes, Some((operator, register)));
            return;
        }
        let motion = self.change_word_motion(operator, motion);
        let Some(count) = self.rows_as_lines(motion, count) else {
            return;
        };
        let context = MotionContext {
            buffer: &self.doc.buffer,
            mode: self.mode,
            operator_pending: true,
            count,
            last_find: self.last_find,
            search: self.search.as_ref(),
            window: Some(self.window_lines()),
            mark: self.mark_for(motion),
        };
        let Some(target) = motion.apply(self.view.cursor, &context) else {
            match motion {
                Motion::SearchNext { .. } => self.report_search_failure(),
                Motion::ToMark { .. } => self.report_mark_not_set(),
                _ => {}
            }
            return;
        };
        let kind = motion.kind(&context);
        if let Motion::Find(find) = motion {
            self.last_find = Some(find);
        }
        let is_word_start = matches!(motion, Motion::NextWordStart(_));
        let range = Range::for_motion(
            &self.doc.buffer,
            self.view.cursor.pos,
            target.pos,
            kind,
            is_word_start,
        );
        // lines in a closed fold are taken with all of it
        let range = range.map(|range| match range {
            Range::Lines { first, last } => {
                let (first, last) = self.whole_folds(first, last);
                Range::Lines { first, last }
            }
            range => range,
        });
        if let Some(range) = range {
            let start = self.view.cursor.pos.min(target.pos);
            self.operate(operator, range, register, start);
        }
    }

    pub(super) fn operate_lines(
        &mut self,
        operator: Operator,
        count: Option<usize>,
        register: Option<char>,
    ) {
        let line = self.view.cursor.pos.line;
        // a closed fold counts as one line, and is taken whole
        let last = self.line_rows_away(line, count.unwrap_or(1) as isize - 1);
        let (first, last) = self.whole_folds(line, last);
        // as vim's `_` motion: to the last line's first non-blank
        let target = Position::new(last, first_non_blank(&self.doc.buffer, last));
        let start = self.view.cursor.pos.min(target);
        self.operate(operator, Range::Lines { first, last }, register, start);
    }

    pub(super) fn operate_selection(
        &mut self,
        operator: Operator,
        register: Option<char>,
        linewise: bool,
    ) {
        let (mode, anchor, cursor) = (self.mode, self.view.anchor, self.view.cursor.pos);
        let range = if mode == Mode::VisualBlock && linewise {
            // D, C, Y ... in a block: to the end of each of its lines
            Range::block(&self.doc.buffer, anchor, cursor, true)
        } else if mode == Mode::VisualBlock {
            self.block_selection()
        } else {
            let linewise = linewise || mode == Mode::VisualLine;
            Range::selection(&self.doc.buffer, anchor, cursor, linewise)
        };
        self.mode = Mode::Normal;
        let start = range_start(range, anchor.min(cursor));
        self.operate(operator, range, register, start);
        if let Operator::Indent | Operator::Outdent = operator {
            // LazyVim maps Visual `>`/`<` to `>gv`/`<gv`, so the selection stays for another shift
            self.mode = mode;
            // kept on its line, which `<` made shorter
            let col = anchor
                .col
                .min(last_col(&self.doc.buffer, anchor.line, mode));
            self.view.anchor = Position::new(anchor.line, col);
            self.place_cursor(cursor);
        }
    }

    pub(super) fn operate_text_object(
        &mut self,
        operator: Operator,
        object: TextObject,
        around: bool,
        count: Option<usize>,
        register: Option<char>,
    ) {
        let Some(range) = self.object_range(object, around, count) else {
            return;
        };
        if let Range::Chars { start, .. } = range
            && range.is_empty()
        {
            // `ci(` on `()` still starts typing between the brackets
            if operator == Operator::Change {
                self.mode = Mode::Insert;
                self.place_cursor(start);
            }
            return;
        }
        let start = range_start(range, self.view.cursor.pos);
        self.operate(operator, range, register, start);
    }

    /// Visual `iw`, `ip`...: the selection becomes the object; `ip` turns it into V-Line.
    pub(super) fn select_text_object(
        &mut self,
        object: TextObject,
        around: bool,
        count: Option<usize>,
    ) {
        let Some(range) = self.object_range(object, around, count) else {
            return;
        };
        match range {
            Range::Chars { start, end } if start < end => {
                self.mode = Mode::Visual;
                self.view.anchor = start;
                // the last char may be a line break, which the cursor stands on to select it
                let last = self
                    .doc
                    .buffer
                    .position_of(self.doc.buffer.char_index(end) - 1);
                self.view.cursor = Cursor::at(last);
            }
            Range::Chars { .. } | Range::Block { .. } => {}
            Range::Lines { first, last } => {
                self.mode = Mode::VisualLine;
                self.view.anchor = Position::new(first, 0);
                self.place_cursor(Position::new(last, 0));
            }
        }
    }

    /// `gv`: the last selection again, kept on the text if it has since shrunk.
    pub(super) fn select_last_selection(&mut self) {
        let Some((anchor, cursor, mode)) = self.view.last_visual else {
            self.status = Some("E20: Mark not set".to_string());
            return;
        };
        self.mode = mode;
        self.place_cursor(anchor);
        self.view.anchor = self.view.cursor.pos;
        self.place_cursor(cursor);
    }

    /// The text `object` covers at the cursor.
    fn object_range(
        &self,
        object: TextObject,
        around: bool,
        count: Option<usize>,
    ) -> Option<Range> {
        let cursor = self.view.cursor.pos;
        if let TextObject::Syntax(kind) = object {
            let (start, end) = self
                .doc
                .syntax_object(kind, cursor, around, count.unwrap_or(1))?;
            return Some(Range::Chars { start, end });
        }
        if object == TextObject::Hunk {
            let line = cursor.line;
            let lines = self
                .changed_lines
                .iter()
                .find(|lines| lines.contains(&line))?;
            return Some(Range::Lines {
                first: lines.start,
                last: lines.end - 1,
            });
        }
        let TextObject::SearchMatch { forward } = object else {
            return object.range(&self.doc.buffer, cursor, around, count.unwrap_or(1));
        };
        let (search, buffer) = (self.search.as_ref()?, &self.doc.buffer);
        let on_line = |line: usize| search.matches_on(buffer, line);
        let under = on_line(cursor.line)
            .into_iter()
            .find(|&(start, end)| start <= cursor.col && cursor.col < end);
        let (line, (start, end)) = match under {
            Some(found) => (cursor.line, found),
            None => {
                let next = search.find(buffer, cursor, forward, 1)?.start;
                let found = on_line(next.line)
                    .into_iter()
                    .find(|&(start, _)| start == next.col)?;
                (next.line, found)
            }
        };
        let range = Range::Chars {
            start: Position::new(line, start),
            end: Position::new(line, end),
        };
        (!range.is_empty()).then_some(range)
    }

    pub(super) fn swap_selection_ends(&mut self) {
        let cursor = self.view.cursor.pos;
        self.place_cursor(self.view.anchor);
        self.view.anchor = cursor;
    }

    pub(super) fn put(
        &mut self,
        before: bool,
        count: Option<usize>,
        register: Option<char>,
        style: PutStyle,
    ) {
        let content = match self.registers.get(register) {
            Ok(content) => content,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        self.status = self.registers.take_warning().or(self.status.take());
        if content.text.is_empty() {
            return;
        }
        let count = count.unwrap_or(1);
        let size = if content.block && !self.mode.is_visual() {
            self.size_of_block(&content.text, count)
        } else {
            content.text.len().saturating_mul(count)
        };
        if size > MAX_PUT {
            self.status = Some("E1240: Resulting text too long".to_string());
            return;
        }
        let mut text = content.text.repeat(count);
        if self.mode.is_visual() {
            self.replace_selection(&text, content.linewise, before);
        } else if content.block {
            self.put_block(&content.text, before, count);
        } else if content.linewise {
            let cursor_line = self.view.cursor.pos.line;
            if style == PutStyle::MatchIndent {
                let indent: String = self
                    .doc
                    .buffer
                    .line(cursor_line)
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .collect();
                text = indent::reindented(&text, &indent);
            }
            let line = cursor_line + usize::from(!before);
            self.insert_lines(line, &text);
            if style == PutStyle::CursorAfter {
                let after = line + text.matches('\n').count();
                if after <= self.doc.buffer.last_line() {
                    self.place_cursor(Position::new(after, 0));
                }
            }
        } else {
            let at = self.put_chars(&text, before);
            if style == PutStyle::CursorAfter {
                self.place_cursor(position_after(at, &text));
            }
        }
    }

    /// Text pasted into the terminal, as Neovim takes it: typed as-is in Insert mode (no
    /// autoindent), put after the cursor in Normal mode, in place of the selection in Visual.
    pub(super) fn paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.mode {
            // its own undo step, apart from the typing before and after it, as in Neovim
            Mode::Insert | Mode::Replace => {
                self.doc.buffer.commit_change(self.view.change_start);
                self.view.change_start = self.view.cursor.pos;
                self.insert(text);
                self.view.auto_indent_line = None;
                self.doc.buffer.commit_change(self.view.change_start);
            }
            Mode::Command => {
                self.command_line_edited();
                self.command_line
                    .extend(text.chars().filter(|&c| c != '\n'));
            }
            // `P`'s way, so the clipboard keeps the pasted text rather than the replaced one
            mode if mode.is_visual() => self.replace_selection(text, false, true),
            _ => {
                self.put_chars(text, false);
            }
        }
    }

    /// Puts `text` at the cursor (`before`) or after it; where it went.
    fn put_chars(&mut self, text: &str, before: bool) -> Position {
        let Position { line, col } = self.view.cursor.pos;
        let after_cursor = !before && self.doc.buffer.line_len(line) > 0;
        let at = Position::new(line, col + usize::from(after_cursor));
        self.insert_chars(at, text);
        at
    }

    /// `cw` on a word changes to its end and keeps the space after it, as in vim.
    fn change_word_motion(&self, operator: Operator, motion: Motion) -> Motion {
        let Motion::NextWordStart(kind) = motion else {
            return motion;
        };
        let Position { line, col } = self.view.cursor.pos;
        let on_word = self
            .doc
            .buffer
            .line(line)
            .get_char(col)
            .is_some_and(|c| !c.is_whitespace());
        if operator == Operator::Change && on_word {
            Motion::CurrentWordEnd(kind)
        } else {
            motion
        }
    }

    /// `start` is where the operated text begins as vim's `'[` mark has it: where `gc` leaves
    /// the cursor.
    pub(super) fn operate(
        &mut self,
        operator: Operator,
        range: Range,
        register: Option<char>,
        start: Position,
    ) {
        let takes_text = matches!(
            operator,
            Operator::Delete | Operator::Change | Operator::Yank
        );
        if takes_text {
            let content = self.content_of(range);
            let is_yank = operator == Operator::Yank;
            if let Err(message) = self.registers.store(register, content, is_yank) {
                self.status = Some(message);
                return;
            }
            if is_yank {
                self.start_flash(Flash::Text(range));
            }
            self.status = self.registers.take_warning().or(self.status.take());
        }
        // undo brings the cursor back to where the operated text began, as in vim
        if !self.doc.buffer.has_uncommitted_edits() {
            self.view.change_start = match range {
                // Neovim's gc moves the cursor to `'[` before it changes anything
                _ if operator == Operator::Comment => start,
                Range::Chars { start, .. } => start,
                Range::Lines { first, .. } | Range::Block { first, .. } => {
                    Position::new(first, self.view.cursor.pos.col)
                }
            };
        }
        match (operator, range) {
            (Operator::Indent, _) => self.shift_lines(range, false),
            (Operator::Outdent, _) => self.shift_lines(range, true),
            (Operator::Lowercase, _) => self.map_chars(range, |c| c.to_lowercase().collect()),
            (Operator::Uppercase, _) => self.map_chars(range, |c| c.to_uppercase().collect()),
            (Operator::SwapCase, _) => self.map_chars(range, swap_case),
            (Operator::Comment, _) => self.toggle_comment(range, start),
            (Operator::Reindent, _) => self.reindent(range),
            (Operator::Format { keep_cursor }, _) => self.wrap_lines(range, keep_cursor),
            (Operator::Yank, Range::Chars { start, .. }) => self.place_cursor(start),
            (Operator::Yank, Range::Block { first, .. }) => self.go_to_block_start(range, first),
            (Operator::Delete, Range::Block { first, last, .. }) => {
                self.delete_block(range, first, last);
            }
            (
                Operator::Change,
                Range::Block {
                    first, last, left, ..
                },
            ) => {
                self.delete_block(range, first, last);
                self.start_block_insert(first, last, left, false);
            }
            (Operator::Yank, Range::Lines { first, .. }) => {
                self.place_cursor(Position::new(first, self.view.cursor.pos.col));
            }
            (Operator::Delete, Range::Chars { start, end }) => {
                self.doc.buffer.remove(start, end);
                self.place_cursor(start);
            }
            (Operator::Delete, Range::Lines { first, last }) => {
                // Neovim keeps the column ('nostartofline'), unlike classic vim
                let col = self.view.cursor.pos.col;
                self.remove_lines(first, last);
                self.place_cursor(Position::new(first, col));
            }
            (Operator::Change, Range::Chars { start, end }) => {
                self.doc.buffer.remove(start, end);
                self.mode = Mode::Insert;
                self.place_cursor(start);
            }
            (Operator::Change, Range::Lines { first, last }) => {
                // the first line's indent stays, like Neovim's autoindent
                let indent: String = self
                    .doc
                    .buffer
                    .line(first)
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .collect();
                let end = Position::new(last, self.doc.buffer.line_len(last));
                self.doc.buffer.remove(Position::new(first, 0), end);
                self.doc.buffer.insert(Position::new(first, 0), &indent);
                self.mode = Mode::Insert;
                self.place_cursor(Position::new(first, indent.chars().count()));
            }
        }
    }

    /// `>`/`<` always act on whole lines; empty lines stay empty, as in vim.
    pub(super) fn shift_lines(&mut self, range: Range, outward: bool) {
        let (first, last) = match range {
            Range::Lines { first, last } | Range::Block { first, last, .. } => (first, last),
            // a range ending at the start of a line doesn't reach into that line
            Range::Chars { start, end } if end.col == 0 && end.line > start.line => {
                (start.line, end.line - 1)
            }
            Range::Chars { start, end } => (start.line, end.line),
        };
        let cursor_line = self.view.cursor.pos.line;
        let cursor_line_text = self.doc.buffer.line(cursor_line);
        let screen_col = indent::display_col(cursor_line_text.chars(), self.view.cursor.pos.col);
        for line in first..=last {
            if self.doc.buffer.line_len(line) == 0 {
                continue;
            }
            let indent: String = self
                .doc
                .buffer
                .line(line)
                .chars()
                .take_while(|c| c.is_whitespace())
                .collect();
            let shifted = indent::shifted(&indent, outward);
            if shifted != indent {
                let end = Position::new(line, indent.chars().count());
                self.doc.buffer.remove(Position::new(line, 0), end);
                self.doc.buffer.insert(Position::new(line, 0), &shifted);
            }
        }
        // Neovim keeps the cursor's screen column ('nostartofline')
        let col = indent::col_at_display(self.doc.buffer.line(cursor_line).chars(), screen_col);
        self.place_cursor(Position::new(cursor_line, col));
    }

    pub(super) fn content_of(&self, range: Range) -> Register {
        match range {
            Range::Chars { start, end } => Register {
                text: self.doc.buffer.text_between(start, end),
                linewise: false,
                block: false,
            },
            Range::Lines { first, last } => {
                let end = Position::new(last, self.doc.buffer.line_len(last));
                let text = self.doc.buffer.text_between(Position::new(first, 0), end) + "\n";
                Register {
                    text,
                    linewise: true,
                    block: false,
                }
            }
            Range::Block { first, last, .. } => {
                let lines: Vec<String> = (first..=last)
                    .map(|line| match range.on_line(&self.doc.buffer, line) {
                        Range::Chars { start, end } => self.doc.buffer.text_between(start, end),
                        _ => String::new(),
                    })
                    .collect();
                Register {
                    text: lines.join("\n"),
                    linewise: false,
                    block: true,
                }
            }
        }
    }

    /// Removes whole lines; removing every line leaves one empty line.
    pub(super) fn remove_lines(&mut self, first: usize, last: usize) {
        let line_count = self.doc.buffer.line_count();
        let (start, end) = if last + 1 < line_count {
            (Position::new(first, 0), Position::new(last + 1, 0))
        } else if first > 0 {
            let before = first - 1;
            let start = Position::new(before, self.doc.buffer.line_len(before));
            (start, Position::new(last, self.doc.buffer.line_len(last)))
        } else {
            (
                Position::new(0, 0),
                Position::new(last, self.doc.buffer.line_len(last)),
            )
        };
        self.doc.buffer.remove(start, end);
    }

    /// Puts `text` (whole lines, each ending in `\n`) so its first line becomes `line`.
    pub(super) fn insert_lines(&mut self, line: usize, text: &str) {
        if line < self.doc.buffer.line_count() {
            self.doc.buffer.insert(Position::new(line, 0), text);
        } else {
            let last = line - 1;
            let body = text.strip_suffix('\n').unwrap_or(text);
            let end_of_last = Position::new(last, self.doc.buffer.line_len(last));
            self.doc.buffer.insert(end_of_last, &format!("\n{body}"));
        }
        self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
    }

    /// Puts `text` at `at`; the cursor ends on its last char, or its start when it spans lines.
    fn insert_chars(&mut self, at: Position, text: &str) {
        self.doc.buffer.insert(at, text);
        if text.contains('\n') {
            self.place_cursor(at);
        } else {
            let last = at.col + text.chars().count() - 1;
            self.place_cursor(Position::new(at.line, last));
        }
    }

    /// Visual `p`/`P`: the selection is replaced; `p` keeps the replaced text in the unnamed
    /// register, `P` leaves the register as it was, as in Neovim.
    fn replace_selection(&mut self, text: &str, linewise: bool, before: bool) {
        let Some(range) = self.selection() else {
            return;
        };
        let replaced = self.content_of(range);
        // undo brings the cursor back to where the selection began, as in vim
        if !self.doc.buffer.has_uncommitted_edits() {
            let cursor = self.view.cursor.pos;
            self.view.change_start = match range {
                Range::Chars { start, .. } => start,
                Range::Lines { .. } if cursor.line < self.view.anchor.line => cursor,
                Range::Lines { first, .. } => Position::new(first, 0),
                Range::Block { first, .. } => match range.on_line(&self.doc.buffer, first) {
                    Range::Chars { start, .. } => start,
                    _ => Position::new(first, 0),
                },
            };
        }
        self.mode = Mode::Normal;
        match range {
            Range::Chars { start, end } => {
                self.doc.buffer.remove(start, end);
                if linewise {
                    let body = text.strip_suffix('\n').unwrap_or(text);
                    self.doc.buffer.insert(start, &format!("\n{body}\n"));
                    let line = start.line + 1;
                    self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
                } else {
                    self.insert_chars(start, text);
                }
            }
            Range::Lines { first, last } => {
                let lines = if linewise {
                    text.to_string()
                } else {
                    format!("{text}\n")
                };
                let is_every_line = first == 0 && last == self.doc.buffer.last_line();
                self.remove_lines(first, last);
                if is_every_line {
                    // the empty line left is no line of the text: the new ones take its place
                    let body = lines.strip_suffix('\n').unwrap_or(&lines);
                    self.doc.buffer.insert(Position::new(0, 0), body);
                    self.place_cursor(Position::new(0, first_non_blank(&self.doc.buffer, 0)));
                } else {
                    self.insert_lines(first, &lines);
                }
            }
            Range::Block { first, last, .. } => {
                self.delete_block(range, first, last);
                if linewise {
                    self.insert_lines(last + 1, text);
                } else {
                    self.put_block(text, true, 1);
                }
            }
        }
        if !before {
            self.registers
                .store(None, replaced, false)
                .expect("the unnamed register always takes text");
        }
    }
}

/// Where `range` begins, as vim's `'[` mark: a line range at its first line's start, a block
/// (and a selection of chars) at `chars_start`.
fn range_start(range: Range, chars_start: Position) -> Position {
    match range {
        Range::Chars { start, .. } => start,
        Range::Lines { first, .. } => Position::new(first, 0),
        Range::Block { .. } => chars_start,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, type_keys};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn undoing_a_put_over_a_selection_goes_back_to_its_start() {
        // where Neovim leaves the cursor
        let start = "|abc def\nghi jkl\nmno pqr";
        let (abc, ghi) = ("abc def\n", "ghi jkl\nmno pqr");
        for (keys, expected) in [
            ("yyVGpu", start.to_string()),
            ("yyjllVpu", format!("{abc}|{ghi}")),
            ("yyjllVhpu", format!("{abc}|{ghi}")),
            ("yyjllVjpu", format!("{abc}|{ghi}")),
            ("yyjllVjopu", format!("{abc}gh|i jkl\nmno pqr")),
            ("yyjllVkpu", format!("ab|c def\n{ghi}")),
            ("yyjllVkPu", format!("ab|c def\n{ghi}")),
            ("yiwwvjpu", format!("abc |def\n{ghi}")),
            ("yiwjwvbpu", format!("{abc}|{ghi}")),
            ("yyjllvkpu", format!("ab|c def\n{ghi}")),
            ("yiwjll<C-v>jhpu", format!("{abc}g|hi jkl\nmno pqr")),
            ("yyjll<C-v>khpu", format!("a|bc def\n{ghi}")),
        ] {
            assert_normal(&[(start, keys, &expected)]);
        }
    }

    #[test]
    fn putting_over_every_line_leaves_no_empty_one() {
        assert_normal(&[
            ("|a\nb", "yyVGp", "|a"),
            ("|a\nb", "yyVGP", "|a"),
            ("|  a\nb", "yyVG2p", "  |a\n  a"),
            ("|a\nb\nc", "yjVGp", "|a\nb"),
            ("|ab\nc", "ylVGp", "|a"),
            ("a\n|", "yykVGp", "|"),
            // not every line
            ("|a\nb", "yyjVp", "a\n|a"),
        ]);
        let undone = editor_after(Buffer::from_text("a\nb"), "yyVGpu");
        assert_eq!(undone.buffer().text(), "a\nb");
    }

    #[test]
    fn case_operators_take_a_motion_a_text_object_or_lines() {
        assert_normal(&[
            ("|abc def", "gUiw", "|ABC def"),
            ("a|bc def", "gUw", "a|BC def"),
            ("|ABC Def", "guiw", "|abc Def"),
            ("|aBc", "g~$", "|AbC"),
            ("a|b\ncd\nef", "gUU", "|AB\ncd\nef"),
            ("a|b\ncd\nef", "gUgU", "|AB\ncd\nef"),
            ("|ab\ncd\nef", "2guu", "|ab\ncd\nef"),
            ("|Ab\nCd\nef", "2guu", "|ab\ncd\nef"),
            ("|ab cd", "g~~", "|AB CD"),
            ("|abc def", "veU", "|ABC def"),
            ("|ABC def", "veu", "|abc def"),
            ("|abc def", "gUiw.", "|ABC def"),
            ("|abc def", "gUiwwg~iw", "ABC |DEF"),
        ]);
    }

    #[test]
    fn keys_yked_lacks_take_their_char_and_change_nothing() {
        for keys in ["qa", "@a"] {
            assert_eq!(
                type_keys("|abc", keys),
                ("|abc".to_string(), Mode::Normal),
                "{keys}"
            );
        }
    }

    #[test]
    fn delete_with_char_motions() {
        assert_normal(&[
            ("a|bc def", "dw", "a|def"),
            ("|foo bar", "dw", "|bar"),
            ("foo |bar", "dw", "foo| "),
            ("fo|o\n  bar", "dw", "f|o\n  bar"),
            ("|foo\n\nbar", "dw", "|\n\nbar"),
            ("|a b c d", "d2w", "|c d"),
            ("|a b c d", "2dw", "|c d"),
            ("|a b c d e f g", "2d2w", "|e f g"),
            ("|foo bar", "de", "| bar"),
            ("|foo bar", "d$", "|"),
            ("f|oo bar", "D", "|f"),
            ("foo b|ar", "d0", "|ar"),
            ("foo b|ar", "db", "foo |ar"),
            ("|a,b,c", "df,", "|b,c"),
            ("|a,b,c", "dt,", "|,b,c"),
            ("a,b,|c", "dF,", "a,b|c"),
            ("a,b,|c", "dT,", "a,b,|c"),
            ("|f(a) x", "d%", "| x"),
            ("|abc", "dfz", "|abc"),
        ]);
    }

    #[test]
    fn x_and_capital_x_delete_one_char() {
        assert_normal(&[
            ("a|bc", "x", "a|c"),
            ("ab|c", "x", "a|b"),
            ("|\nabc", "x", "|\nabc"),
            ("|abcd", "3x", "|d"),
            ("ab|c", "X", "a|c"),
            ("|abc", "X", "|abc"),
        ]);
    }

    #[test]
    fn delete_whole_lines() {
        assert_normal(&[
            ("a\n|b\nc", "dd", "a\n|c"),
            ("a\nb\n|c", "dd", "a\n|b"),
            ("|a", "dd", "|"),
            ("|a\nb\nc", "2dd", "|c"),
            ("|a\nb", "5dd", "|"),
            ("|a\n  b", "dd", "|  b"),
            ("a|bc\ndef", "dd", "d|ef"),
            ("abc|d\nef", "dd", "e|f"),
            ("a\n|b\nc", "dj", "|a"),
            ("|a\nb\nc", "dj", "|c"),
            ("a\n|b\nc", "dk", "|c"),
            ("|a\nb", "dk", "|a\nb"),
            ("a\n|b\nc", "dG", "|a"),
            ("a\n|b\nc", "dgg", "|c"),
        ]);
    }

    #[test]
    fn exclusive_motions_ending_at_a_line_start() {
        assert_normal(&[
            ("|a\nb\n\nc", "d}", "|\nc"),
            ("a|b\nc\n\nd", "d}", "|a\n\nd"),
        ]);
    }

    #[test]
    fn yank_and_put() {
        assert_normal(&[
            ("|ab", "yyp", "ab\n|ab"),
            ("|ab", "yyP", "|ab\nab"),
            ("|a\nb", "ddp", "b\n|a"),
            ("|ab", "xp", "b|a"),
            ("a|b", "xp", "a|b"),
            ("|ab cd", "ywP", "ab| ab cd"),
            ("|ab", "yl3p", "aaa|ab"),
            ("|a\nb", "yjGp", "a\nb\n|a\nb"),
            ("a|b", "y$", "a|b"),
            ("ab |cd", "yb", "|ab cd"),
            ("|ab\ncd", "yyj2p", "ab\ncd\n|ab\nab"),
            ("|", "p", "|"),
        ]);
    }

    #[test]
    fn gp_puts_and_leaves_the_cursor_after_the_text() {
        assert_normal(&[
            ("|ab cd", "yegp", "aab|b cd"),
            ("|ab cd", "yegP", "ab|ab cd"),
            ("|a\nb", "yygp", "a\na\n|b"),
            ("|a\nb", "yygP", "a\n|a\nb"),
            ("a\n|b", "yygp", "a\nb\n|b"),
        ]);
    }

    #[test]
    fn bracket_p_puts_lines_with_the_cursor_lines_indent() {
        assert_normal(&[
            ("|a\n  b\n    c", "yjjj]p", "a\n  b\n    c\n    |a\n      b"),
            ("|a\n  b\n    c", "yjjj[p", "a\n  b\n    |a\n      b\n    c"),
            ("    |a\nb", "yyj]p", "    a\nb\n|a"),
            ("|ab cd", "ye]p", "aa|bb cd"),
        ]);
    }

    #[test]
    fn named_registers() {
        assert_normal(&[
            ("|a\nb", "\"ayyj\"byy\"ap", "a\nb\n|a"),
            ("|a\nb", "\"ayyj\"Ayy\"ap", "a\nb\n|a\nb"),
            ("|a\nb", "yyj\"_ddp", "a\n|a"),
            ("|ab\ncd", "yyjdd\"0p", "ab\n|ab"),
        ]);
    }

    #[test]
    fn indent_and_outdent() {
        assert_normal(&[
            ("|a\nb", ">>", "|  a\nb"),
            ("|a\nb", ">j", "|  a\n  b"),
            ("|a\nb\nc", "2>>", "|  a\n  b\nc"),
            ("|a\n\nb", ">2j", "|  a\n\n  b"),
            ("    |a", "<lt><lt>", "  |a"),
            ("   |a", "<lt><lt>", "  |a"),
            (" |a", "<lt><lt>", "|a"),
            ("|a", "<lt><lt>", "|a"),
            ("   |a", ">>", "   | a"),
            ("\t|a", ">>", "  |  a"),
            ("|ab\ncd", "Vj><Esc>", "  ab\n|  cd"),
            ("|ab\ncd", "Vj>><Esc>", "    ab\n|    cd"),
            ("  |ab\n  cd", "vj<lt><Esc>", "ab\nc|d"),
            ("a|b", ">>u", "a|b"),
            ("|a\nb", "yy>>p", "  a\n|a\nb"),
        ]);
    }

    #[test]
    fn change() {
        assert_normal(&[
            ("|foo bar", "cwX<Esc>", "|X bar"),
            ("fo|o bar", "cwX<Esc>", "fo|X bar"),
            ("|foo bar", "c2wX<Esc>", "|X"),
            ("|  foo", "cwX<Esc>", "|Xfoo"),
            ("a|bc", "c$X<Esc>", "a|X"),
            ("a|bc", "CX<Esc>", "a|X"),
            ("  a|b", "ccX<Esc>", "  |X"),
            ("|a\nb\nc", "cjX<Esc>", "|X\nc"),
        ]);
    }

    #[test]
    fn visual_selections() {
        assert_normal(&[
            ("|abc", "vlyP", "a|babc"),
            ("|abc", "vld", "|c"),
            ("a|bc", "vhd", "|c"),
            ("|abc", "vlx", "|c"),
            ("|ab\ncd", "vjd", "|d"),
            ("|abc", "v$d", "|"),
            ("|ab\ncd", "v$d", "|cd"),
            ("ab|cd", "vhold", "|a"),
            ("|ab cd", "vey", "|ab cd"),
            ("ab |cd", "vby", "|ab cd"),
            ("|a b c", "v2ed", "|"),
            ("|abc", "vlcX<Esc>", "|Xc"),
            ("|ab", "vl<Esc>", "a|b"),
            ("|ab", "vD", "|"),
            ("|ab cd", "yewvep", "ab a|b"),
        ]);
    }

    #[test]
    fn gn_takes_the_next_match_of_the_search() {
        assert_normal(&[
            ("|a foo b foo", "/foo<CR>0dgn", "a | b foo"),
            ("|a foo b foo", "/foo<CR>0cgnX<Esc>w.", "a X b |X"),
            ("a f|oo b", "/foo<CR>ggdgn", "a | b"),
            ("a foo b fo|o", "/foo<CR>$dgN", "a foo b| "),
            ("|a foo", "/foo<CR>0gnd", "a| "),
            ("|abc", "dgn", "|abc"),
        ]);
        assert_eq!(
            type_keys("|a foo", "/foo<CR>0gn"),
            ("a fo|o".to_string(), Mode::Visual)
        );
    }

    #[test]
    fn gv_selects_the_last_selection_again() {
        assert_normal(&[
            ("|abc", "vl<Esc>0gvd", "|c"),
            ("|a\nb\nc", "Vj<Esc>Ggvd", "|c"),
            ("|abc", "vly$gvd", "|c"),
            ("|abc", "gv", "|abc"),
        ]);
        assert_eq!(
            type_keys("|ab", "vl<Esc>gv"),
            ("a|b".to_string(), Mode::Visual)
        );
    }

    #[test]
    fn visual_line_selections() {
        assert_normal(&[
            ("a\n|b\nc", "Vd", "a\n|c"),
            ("|a\nb\nc", "Vjd", "|c"),
            ("|a\nb\nc", "V2jd", "|"),
            ("|a\nb", "VyGp", "a\nb\n|a"),
            ("|ab\ncd", "vVd", "|cd"),
            ("|ab\ncd", "Vvd", "|b\ncd"),
            ("|a\nb", "yyjVp", "a\n|a"),
        ]);
    }

    #[test]
    fn shifting_a_selection_left_keeps_its_start_on_the_text() {
        let buffer = Buffer::from_text("        a\nb");
        let editor = editor_after(buffer, "$vj<lt><lt><lt><lt>d");
        assert_eq!(editor.buffer().text(), "");
    }

    #[test]
    fn keys_after_gp_at_the_line_end_stay_on_the_text() {
        assert_normal(&[("|a", "ylgpp", "aa|a"), ("|a", "ylgpP", "a|aa")]);
        for keys in [
            "x", "~", "rz", "D", "dw", "gJ", "i<Esc>", "a<Esc>", "s<Esc>", "v<Esc>", "gpp",
        ] {
            type_keys("|a", &format!("ylgp{keys}"));
        }
    }

    #[test]
    fn a_put_repeated_too_often_is_refused() {
        for keys in ["yl999999999999p", "yy999999999999p", "<C-v>ly999999999999p"] {
            let editor = editor_after(Buffer::from_text("ab"), keys);
            assert_eq!(editor.buffer().text(), "ab", "{keys}");
            assert_eq!(
                editor.status(),
                Some("E1240: Resulting text too long"),
                "{keys}"
            );
        }
    }

    #[test]
    fn a_block_is_put_as_often_as_the_count_says() {
        assert_normal(&[
            ("|ab\ncd", "<C-v>jy3P", "|aaaab\nccccd"),
            ("|abx\ncdy", "<C-v>jlyP", "|ababx\ncdcdy"),
            ("a|b\nc", "<C-v>y2p", "ab|bb\nc"),
        ]);
    }
}
