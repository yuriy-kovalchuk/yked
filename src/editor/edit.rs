//! Line and char commands: new lines with autoindent, `J`, `~`, `r`, `gc` comments.

use super::Editor;
use crate::text::{Position, counted};
use crate::vim::number;
use crate::vim::{Mode, Range, WordKind, comment, first_non_blank, format, word_class};

/// `Ctrl+O` in INSERT mode: where the cursor was, and whether it was past the line's end
/// (NORMAL mode puts it on the last char; typing goes on after it again).
#[derive(Debug, Clone, Copy)]
pub(super) struct InsertCommand {
    from: Position,
    at_line_end: bool,
}

impl Editor {
    /// `Ctrl+W`: the blanks and then the word before the cursor are deleted, stopping first
    /// where typing began on this line; at a line's start, it joins the line above. Neovim
    /// makes this its own undo step.
    pub(super) fn delete_word_before(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        if col == 0 {
            self.break_insert_undo();
            self.delete_backward();
            return;
        }
        let chars: Vec<char> = self.doc.buffer.line(line).chars().take(col).collect();
        let mut start = col;
        while start > 0 && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        if start > 0 {
            let class = |c: char| word_class(c, WordKind::Word);
            let kind = class(chars[start - 1]);
            while start > 0 && class(chars[start - 1]) == kind {
                start -= 1;
            }
        }
        self.delete_before(self.insert_stop(start));
    }

    /// `Ctrl+U`: everything before the cursor back to where typing began on this line; when
    /// nothing was typed there, back to the indent, then the line's start; at a line's
    /// start, it joins the line above.
    pub(super) fn delete_line_before(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        if col == 0 {
            self.break_insert_undo();
            self.delete_backward();
            return;
        }
        let indent = first_non_blank(&self.doc.buffer, line);
        let start = match self.view.insert_start {
            Some(start) if start.line == line && start.col < col => start.col,
            _ if indent < col => indent,
            _ => 0,
        };
        self.delete_before(start);
    }

    /// Where `Ctrl+W` stops on its way back to `start`: where typing began, when that is
    /// between the two.
    fn insert_stop(&self, start: usize) -> usize {
        let Position { line, col } = self.view.cursor.pos;
        match self.view.insert_start {
            Some(begin) if begin.line == line && begin.col < col && begin.col > start => begin.col,
            _ => start,
        }
    }

    /// Deletes the cursor's line from column `start` to the cursor, as an undo step of its
    /// own (Neovim's `<C-G>u` before `Ctrl+W` / `Ctrl+U`).
    fn delete_before(&mut self, start: usize) {
        self.break_insert_undo();
        let line = self.view.cursor.pos.line;
        let start = Position::new(line, start);
        self.doc.buffer.remove(start, self.view.cursor.pos);
        self.place_cursor(start);
        if self.view.insert_start.is_some_and(|begin| begin > start) {
            self.view.insert_start = Some(start);
        }
    }

    /// What was typed so far becomes an undo step; what comes next starts another.
    fn break_insert_undo(&mut self) {
        self.doc.buffer.commit_change(self.view.change_start);
        self.view.change_start = self.view.cursor.pos;
    }

    /// `Ctrl+R {reg}`: the register's text, typed in at the cursor.
    pub(super) fn insert_register(&mut self, name: char) {
        match self.registers.get(Some(name)) {
            Ok(register) => self.insert(&register.text),
            Err(error) => self.status = Some(error),
        }
    }

    /// `Ctrl+O`: NORMAL mode for one command; the cursor stays where it is (on the last char
    /// when it was past the line's end).
    pub(super) fn start_insert_command(&mut self) {
        let from = self.view.cursor.pos;
        let at_line_end = from.col > 0 && from.col == self.doc.buffer.line_len(from.line);
        self.drop_unused_auto_indent();
        self.mode = Mode::Normal;
        self.place_cursor(from);
        self.view.insert_command = Some(InsertCommand {
            from: self.view.cursor.pos,
            at_line_end,
        });
    }

    /// Whether `Ctrl+O` is waiting for its command to be done.
    pub fn waits_for_insert_command(&self) -> bool {
        self.view.insert_command.is_some()
    }

    /// After each complete command while `Ctrl+O` waits: back in NORMAL mode, typing goes
    /// on (after the line's end again if the cursor didn't move); a command that started
    /// typing itself, or left NORMAL mode for good, ends the wait.
    pub fn end_insert_command(&mut self) {
        let Some(command) = self.view.insert_command else {
            return;
        };
        match self.mode {
            Mode::Normal => {
                self.view.insert_command = None;
                let pos = self.view.cursor.pos;
                self.set_mode(Mode::Insert);
                if command.at_line_end && pos == command.from {
                    let end = self.doc.buffer.line_len(pos.line);
                    self.place_cursor(Position::new(pos.line, end));
                    self.view.insert_start = Some(self.view.cursor.pos);
                }
            }
            // a selection, or a `:` command being typed: wait until it is done
            mode if mode.is_visual() || mode == Mode::Command => {}
            _ => self.view.insert_command = None,
        }
    }

    /// Enter in Insert mode: the new line starts with the current line's indent, as with
    /// Neovim's 'autoindent'. A line that only holds such an indent is emptied first.
    pub(super) fn insert_newline(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        let indent = self.indent_of(line);
        if self.is_unused_auto_indent(line) {
            self.doc
                .buffer
                .remove(Position::new(line, 0), self.view.cursor.pos);
            self.place_cursor(Position::new(line, 0));
        }
        // spacing right after the cursor would stack onto the new indent, so it goes
        let spacing = self
            .doc
            .buffer
            .line(line)
            .chars()
            .skip(col)
            .take_while(|c| c.is_whitespace())
            .count();
        if spacing > 0 {
            let pos = self.view.cursor.pos;
            self.doc
                .buffer
                .remove(pos, Position::new(line, pos.col + spacing));
        }
        self.insert(&format!("\n{indent}"));
        self.view.auto_indent_line = (!indent.is_empty()).then_some(line + 1);
    }

    /// A char typed in REPLACE mode takes the place of the one under the cursor; past the
    /// line's end it is added.
    pub(super) fn type_over(&mut self, c: char) {
        let pos = self.view.cursor.pos;
        let old = self.doc.buffer.line(pos.line).get_char(pos.col);
        let old = old.filter(|&old| old != '\n' && old != '\r');
        if old.is_some() {
            let next = Position::new(pos.line, pos.col + 1);
            self.doc.buffer.remove(pos, next);
        }
        self.view.replaced.push(old);
        self.insert(c.encode_utf8(&mut [0; 4]));
    }

    /// `<BS>` in REPLACE mode: the cursor steps back and the char typed over comes back; over
    /// text not typed in this REPLACE, it only moves.
    pub(super) fn untype_over(&mut self) {
        let Position { line, col } = self.view.cursor.pos;
        if col == 0 {
            return;
        }
        let back = Position::new(line, col - 1);
        if let Some(old) = self.view.replaced.pop() {
            self.doc.buffer.remove(back, self.view.cursor.pos);
            if let Some(old) = old {
                self.doc.buffer.insert(back, old.encode_utf8(&mut [0; 4]));
            }
        }
        self.place_cursor(back);
    }

    /// `o`/`O`.
    pub(super) fn open_line(&mut self, above: bool) {
        let line = self.view.cursor.pos.line;
        let indent = self.indent_of(line);
        let new_line = if above {
            self.doc
                .buffer
                .insert(Position::new(line, 0), &format!("{indent}\n"));
            line
        } else {
            let end = Position::new(line, self.doc.buffer.line_len(line));
            self.doc.buffer.insert(end, &format!("\n{indent}"));
            line + 1
        };
        self.mode = Mode::Insert;
        self.place_cursor(Position::new(new_line, indent.chars().count()));
        self.view.auto_indent_line = (!indent.is_empty()).then_some(new_line);
    }

    /// `Alt+J` / `Alt+K`: the cursor's line (the selected lines in Visual mode) swaps with
    /// the line below / above and is indented again, as LazyVim's `:move` then `==`. The
    /// cursor and the selection go along; NORMAL mode puts the cursor on the first non-blank.
    pub(super) fn move_lines(&mut self, down: bool) {
        let (cursor, anchor) = (self.view.cursor.pos, self.view.anchor);
        let (first, last) = if self.mode.is_visual() {
            (cursor.line.min(anchor.line), cursor.line.max(anchor.line))
        } else {
            (cursor.line, cursor.line)
        };
        if (down && last >= self.doc.buffer.last_line()) || (!down && first == 0) {
            return;
        }
        let (from, to) = if down {
            (first, last + 1)
        } else {
            (first - 1, last)
        };
        let mut lines = self.lines_text(from, to);
        if down {
            lines.rotate_right(1);
        } else {
            lines.rotate_left(1);
        }
        self.replace_lines_text(from, to, &lines);
        let shifted = |line: usize| if down { line + 1 } else { line - 1 };
        let (first, last) = (shifted(first), shifted(last));
        let indent_before = first_non_blank(&self.doc.buffer, shifted(cursor.line));
        self.reindent(Range::Lines { first, last });
        let line = shifted(cursor.line);
        match self.mode {
            Mode::Normal => {}
            mode if mode.is_visual() => {
                self.view.anchor = Position::new(shifted(anchor.line), anchor.col);
                self.place_cursor(Position::new(line, cursor.col));
            }
            // typing goes on where it was, the indent's change taken into account
            _ => {
                let indent_after = first_non_blank(&self.doc.buffer, line);
                let col = (cursor.col + indent_after).saturating_sub(indent_before);
                self.place_cursor(Position::new(line, col));
            }
        }
    }

    /// `gco` / `gcO`: a new line below / above, commented in the file's style, typing after
    /// the comment marker (`// |`, `<!-- | -->`), as LazyVim.
    pub(super) fn add_comment_line(&mut self, above: bool) {
        let style = self.doc.language().map_or("", |language| language.comment);
        self.open_line(above);
        let Some((before, after)) = style.split_once("%s") else {
            return;
        };
        self.insert(before);
        let at = self.view.cursor.pos;
        self.insert(after);
        self.place_cursor(at);
        self.view.auto_indent_line = None;
    }

    /// Leaving Insert on a line that only holds the indent it was given empties it, as in vim.
    pub(super) fn drop_unused_auto_indent(&mut self) {
        let line = self.view.cursor.pos.line;
        if self.is_unused_auto_indent(line) {
            let end = Position::new(line, self.doc.buffer.line_len(line));
            self.doc.buffer.remove(Position::new(line, 0), end);
        }
        self.view.auto_indent_line = None;
    }

    pub(super) fn join_lines(&mut self, count: Option<usize>, spaces: bool) {
        let (first, joins) = match self.selection() {
            Some(range) => {
                let (first, last) = lines_of(range);
                (first, (last - first).max(1))
            }
            None => (self.view.cursor.pos.line, count.unwrap_or(2).max(2) - 1),
        };
        self.mode = Mode::Normal;
        if first + 1 >= self.doc.buffer.line_count() {
            return;
        }
        for _ in 0..joins {
            if first + 1 >= self.doc.buffer.line_count() {
                break;
            }
            let col = if spaces {
                self.join_next_line(first)
            } else {
                let len = self.doc.buffer.line_len(first);
                let next_line = Position::new(first + 1, 0);
                self.doc.buffer.remove(Position::new(first, len), next_line);
                len
            };
            self.place_cursor(Position::new(first, col));
        }
    }

    /// Joins the line after `line` onto it, as `J` does: its indent goes, and one space
    /// separates the two unless the line is empty or ends in a space, or the next part is
    /// empty or starts with `)`. Returns where the two parts meet.
    fn join_next_line(&mut self, line: usize) -> usize {
        let len = self.doc.buffer.line_len(line);
        let next: Vec<char> = self.doc.buffer.line(line + 1).chars().collect();
        let indent = next.iter().take_while(|c| c.is_whitespace()).count();
        let ends_in_space = len > 0 && self.doc.buffer.line(line).char(len - 1).is_whitespace();
        let rest = next.get(indent).copied();
        self.doc
            .buffer
            .remove(Position::new(line, len), Position::new(line + 1, indent));
        let needs_space = len > 0 && !ends_in_space && rest.is_some_and(|c| c != ')');
        if needs_space {
            self.doc.buffer.insert(Position::new(line, len), " ");
        }
        len
    }

    pub(super) fn toggle_case(&mut self, count: Option<usize>) {
        if let Some(range) = self.selection() {
            self.mode = Mode::Normal;
            self.map_chars(range, swap_case);
            return;
        }
        let Position { line, col } = self.view.cursor.pos;
        let end = col
            .saturating_add(count.unwrap_or(1))
            .min(self.doc.buffer.line_len(line));
        if col >= end {
            return;
        }
        let range = Range::Chars {
            start: self.view.cursor.pos,
            end: Position::new(line, end),
        };
        self.map_chars(range, swap_case);
        self.place_cursor(Position::new(line, end));
    }

    /// `Ctrl+A` / `Ctrl+X`: the number at or after the cursor on its line goes up by `delta`;
    /// the cursor ends on its last digit. In Visual mode, the first number of each selected
    /// line (from the selection's start on its first line).
    pub(super) fn add_to_number(&mut self, delta: i64, progressive: bool) {
        let Some(range) = self.selection() else {
            let Position { line, col } = self.view.cursor.pos;
            if let Some(end) = self.add_on_line(line, col, delta) {
                self.place_cursor(Position::new(line, end));
            }
            return;
        };
        let (first, last) = lines_of(range);
        // where each line's number may start: in a block, its columns
        let from = |buffer: &crate::text::Buffer, line: usize| match range {
            Range::Chars { start, .. } if line == start.line => start.col,
            Range::Block { .. } => match range.on_line(buffer, line) {
                Range::Chars { start, .. } => start.col,
                _ => 0,
            },
            _ => 0,
        };
        let start = Position::new(first, from(&self.doc.buffer, first));
        self.mode = Mode::Normal;
        let mut step = 0;
        for line in first..=last {
            let from = from(&self.doc.buffer, line);
            let times = if progressive { step + 1 } else { 1 };
            if self
                .add_on_line(line, from, delta.saturating_mul(times))
                .is_some()
            {
                step += 1;
            }
        }
        self.place_cursor(start);
    }

    /// Adds `delta` to the first number on `line` that ends after column `from`; where the
    /// new number's last char is, or `None` when there is no number.
    fn add_on_line(&mut self, line: usize, from: usize, delta: i64) -> Option<usize> {
        let text: Vec<char> = self.doc.buffer.line(line).chars().collect();
        let number = number::find(&text, from)?;
        let new = number.added(&text, delta);
        let start = Position::new(line, number.start);
        self.doc
            .buffer
            .remove(start, Position::new(line, number.end));
        self.doc.buffer.insert(start, &new);
        Some(number.start + new.chars().count() - 1)
    }

    /// `r`: fails (does nothing) when the line has fewer than `count` chars left.
    pub(super) fn replace_char(&mut self, ch: char, count: Option<usize>) {
        if let Some(range) = self.selection() {
            self.mode = Mode::Normal;
            self.map_chars(range, |c| {
                if matches!(c, '\n' | '\r') {
                    c.to_string()
                } else {
                    ch.to_string()
                }
            });
            return;
        }
        let Position { line, col } = self.view.cursor.pos;
        let end = col.saturating_add(count.unwrap_or(1));
        if end > self.doc.buffer.line_len(line) {
            return;
        }
        let range = Range::Chars {
            start: self.view.cursor.pos,
            end: Position::new(line, end),
        };
        self.map_chars(range, |_| ch.to_string());
        self.place_cursor(Position::new(line, end - 1));
    }

    /// Rewrites each char of `range` (line breaks included) and leaves the cursor at its start.
    pub(super) fn map_chars(&mut self, range: Range, map: impl Fn(char) -> String) {
        let (start, end) = match range {
            Range::Chars { start, end } => (start, end),
            Range::Lines { first, last } => (
                Position::new(first, 0),
                Position::new(last, self.doc.buffer.line_len(last)),
            ),
            Range::Block { first, last, .. } => {
                // one closure type for every line, so the call doesn't recurse into new ones
                let map: &dyn Fn(char) -> String = &map;
                for line in first..=last {
                    self.map_chars(range.on_line(&self.doc.buffer, line), map);
                }
                let top = range.on_line(&self.doc.buffer, first);
                if let Range::Chars { start, .. } = top {
                    self.place_cursor(start);
                }
                return;
            }
        };
        let text = self.doc.buffer.text_between(start, end);
        let mapped: String = text.chars().map(&map).collect();
        if mapped != text {
            self.doc.buffer.remove(start, end);
            self.doc.buffer.insert(start, &mapped);
        }
        self.place_cursor(start);
    }

    /// `gc`: the lines `range` touches are commented out, or back in, in the file's style;
    /// the cursor goes to `start` (the column it had there, after the change), as Neovim.
    pub(super) fn toggle_comment(&mut self, range: Range, start: Position) {
        let style = self.doc.language().map_or("", |language| language.comment);
        if style.is_empty() {
            self.status = Some("No comment style is known for this file".to_string());
            return;
        }
        let (first, last) = lines_of(range);
        let lines: Vec<String> = (first..=last)
            .map(|line| self.doc.buffer.line(line).to_string())
            .collect();
        let toggled = comment::toggle(&lines, style);
        for (line, (old, new)) in (first..).zip(lines.iter().zip(toggled)) {
            if *old != new {
                let end = Position::new(line, self.doc.buffer.line_len(line));
                self.doc.buffer.remove(Position::new(line, 0), end);
                self.doc.buffer.insert(Position::new(line, 0), &new);
            }
        }
        self.place_cursor(start);
    }

    /// `=`: the lines `range` touches indented again; the cursor goes to the first one's
    /// first non-blank char.
    pub(super) fn reindent(&mut self, range: Range) {
        let (first, last) = lines_of(range);
        let above = (0..first)
            .rev()
            .map(|line| self.doc.buffer.line(line).to_string())
            .find(|text| !text.trim().is_empty());
        let language = self.doc.language();
        let colon_opens =
            language.is_some_and(|language| ["Python", "YAML"].contains(&language.name));
        let comment = language.map_or("", |language| comment_leader(language.comment));
        let lines = self.lines_text(first, last);
        let indented = format::reindent(above.as_deref(), &lines, colon_opens, comment);
        self.replace_lines_text(first, last, &indented);
        self.place_cursor(Position::new(
            first,
            first_non_blank(&self.doc.buffer, first),
        ));
    }

    /// The spaces and tabs at the end of every line go; the cursor keeps its line.
    pub(super) fn trim_trailing_spaces(&mut self) {
        let mut trimmed = 0;
        for line in 0..self.doc.buffer.line_count() {
            let text = self.doc.buffer.line(line).to_string();
            let kept = text.trim_end_matches([' ', '\t']).chars().count();
            let end = Position::new(line, self.doc.buffer.line_len(line));
            if kept < end.col {
                self.doc.buffer.remove(Position::new(line, kept), end);
                trimmed += 1;
            }
        }
        self.place_cursor(self.view.cursor.pos);
        self.status = Some(if trimmed == 0 {
            "No trailing spaces".to_string()
        } else {
            format!("Trimmed {}", counted(trimmed, "line"))
        });
    }

    /// `gq` / `gw` (`keep_cursor`): the lines `range` touches wrapped to the text width; `gq`
    /// leaves the cursor on the last of them.
    pub(super) fn wrap_lines(&mut self, range: Range, keep_cursor: bool) {
        let (first, last) = lines_of(range);
        let before = self.view.cursor.pos;
        let leader = self
            .doc
            .language()
            .map_or("", |language| comment_leader(language.comment));
        let wrapped = format::wrap(&self.lines_text(first, last), leader);
        self.replace_lines_text(first, last, &wrapped);
        if keep_cursor {
            self.place_cursor(before);
        } else {
            let line = first + wrapped.len() - 1;
            self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
        }
    }

    /// Lines `first..=last` become `lines`, when they differ.
    fn replace_lines_text(&mut self, first: usize, last: usize, lines: &[String]) {
        if self.lines_text(first, last) == lines {
            return;
        }
        let end = Position::new(last, self.doc.buffer.line_len(last));
        self.doc.buffer.remove(Position::new(first, 0), end);
        self.doc
            .buffer
            .insert(Position::new(first, 0), &lines.join("\n"));
    }

    /// The text of lines `first..=last`.
    fn lines_text(&self, first: usize, last: usize) -> Vec<String> {
        (first..=last)
            .map(|line| self.doc.buffer.line(line).to_string())
            .collect()
    }

    fn indent_of(&self, line: usize) -> String {
        self.doc
            .buffer
            .line(line)
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect()
    }

    fn is_unused_auto_indent(&self, line: usize) -> bool {
        self.view.auto_indent_line == Some(line)
            && self.doc.buffer.line(line).chars().all(char::is_whitespace)
    }

    /// Puts `with` in place of whole `lines` (an empty range inserts before `lines.start`) as
    /// one undo step, for rolling back a change; the cursor goes to the first of them.
    pub fn replace_line_range(&mut self, lines: std::ops::Range<usize>, with: &[String]) {
        self.set_mode(Mode::Normal);
        let before = self.view.cursor.pos;
        let buffer = &mut self.doc.buffer;
        let last = buffer.last_line();
        let joined = with.join("\n");
        let (start, end, text) = if lines.end <= last {
            // whole lines with their line breaks
            let text = if with.is_empty() {
                String::new()
            } else {
                format!("{joined}\n")
            };
            (
                Position::new(lines.start, 0),
                Position::new(lines.end, 0),
                text,
            )
        } else if lines.start > 0 {
            // up to the end, which has no line break: take the one before instead
            let start = Position::new(lines.start - 1, buffer.line_len(lines.start - 1));
            let text = if with.is_empty() {
                String::new()
            } else {
                format!("\n{joined}")
            };
            (start, Position::new(last, buffer.line_len(last)), text)
        } else {
            (
                Position::new(0, 0),
                Position::new(last, buffer.line_len(last)),
                joined,
            )
        };
        if start != end {
            buffer.remove(start, end);
        }
        if !text.is_empty() {
            buffer.insert(start, &text);
        }
        buffer.commit_change(before);
        self.doc.sync_syntax();
        self.place_cursor(Position::new(lines.start, 0));
    }
}

/// What starts a comment line in `style` (`// %s` gives `//`).
fn comment_leader(style: &str) -> &str {
    style.split("%s").next().unwrap_or("").trim()
}

/// The lines a selection touches; one ending on a line break doesn't reach the next line.
fn lines_of(range: Range) -> (usize, usize) {
    match range {
        Range::Lines { first, last } | Range::Block { first, last, .. } => (first, last),
        Range::Chars { start, end } if end.col == 0 && end.line > start.line => {
            (start.line, end.line - 1)
        }
        Range::Chars { start, end } => (start.line, end.line),
    }
}

pub(super) fn swap_case(c: char) -> String {
    if c.is_lowercase() {
        c.to_uppercase().collect()
    } else if c.is_uppercase() {
        c.to_lowercase().collect()
    } else {
        c.to_string()
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, marked};
    use crate::text::{Buffer, Position};

    #[test]
    fn ctrl_w_and_ctrl_u_delete_back_stopping_where_typing_began() {
        assert_normal(&[
            ("|foo bar", "A<C-w><Esc>", "foo| "),
            // the first Ctrl+W stops where typing began, the next goes on
            ("|foo", "A bar<C-w><C-w><Esc>", "fo|o"),
            ("|foo", "A bar<C-w><C-w><C-w><Esc>", "|"),
            // punctuation is a word of its own
            ("|foo.bar", "A<C-w><C-w><Esc>", "fo|o"),
            // at a line's start: joins the line above
            ("a\n|b", "i<C-w><Esc>", "|ab"),
            ("  foo |bar", "A baz<C-u><Esc>", "  foo ba|r"),
            ("  foo bar|", "A<C-u><Esc>", " | "),
            ("  |", "A<C-u><Esc>", "|"),
            ("a\n|b", "i<C-u><Esc>", "|ab"),
        ]);
        // each is an undo step of its own, as in Neovim
        let editor = editor_after(Buffer::from_text(""), "ifoo bar<C-w>baz<Esc>u");
        assert_eq!(editor.buffer().text(), "foo bar");
    }

    #[test]
    fn ctrl_r_types_a_register_in() {
        assert_normal(&[
            ("|foo", "yiwA <C-r>\"<Esc>", "foo fo|o"),
            ("|foo", "yiwA <C-r>0<C-r>0<Esc>", "foo foofo|o"),
        ]);
        let editor = editor_after(Buffer::from_text("a"), "i<C-r>!<Esc>");
        assert!(editor.status().unwrap().starts_with("E354"));
    }

    #[test]
    fn ctrl_o_runs_one_normal_command_then_typing_goes_on() {
        assert_normal(&[
            ("|abc", "A<C-o>0X<Esc>", "|Xabc"),
            // the cursor didn't move: typing goes on after the line's end
            ("|abc", "A<C-o>zzX<Esc>", "abc|X"),
            ("|abc def", "i<C-o>dwX<Esc>", "|Xdef"),
            ("|a\nb", "i<C-o>jX<Esc>", "a\n|Xb"),
            ("|abc", "i<C-o>2lX<Esc>", "ab|Xc"),
        ]);
        let (_, mode) = crate::testing::type_keys("|abc", "i<C-o>");
        assert_eq!(mode, crate::vim::Mode::Normal);
        let (_, mode) = crate::testing::type_keys("|abc", "i<C-o>l");
        assert_eq!(mode, crate::vim::Mode::Insert);
    }

    #[test]
    fn alt_j_and_alt_k_move_lines_down_and_up() {
        assert_normal(&[
            ("a\n|b\nc", "<M-k>", "|b\na\nc"),
            ("|a\nb\nc", "<M-j>", "b\n|a\nc"),
            ("|a\nb\nc", "2<M-j>", "b\nc\n|a"),
            ("|a\nb", "<M-k>", "|a\nb"),
            ("a\n|b", "<M-j>", "a\n|b"),
            // a selection moves whole and stays selected
            ("|a\nb\nc", "Vj<M-j><Esc>", "c\na\n|b"),
            ("|a\nb\nc", "Vj<M-j>d", "|c"),
            // while typing, typing goes on where it was
            ("|ab\ncd", "a<M-j>x<Esc>", "cd\na|xb"),
        ]);
        let editor = editor_after(Buffer::from_text("a\nb"), "<M-j>u");
        assert_eq!(editor.buffer().text(), "a\nb");
    }

    #[test]
    fn gco_and_gc_capital_o_add_a_comment_line_to_type_in() {
        assert_eq!(
            in_file("x.rs", "|let a = 1;", "gcox<Esc>"),
            "let a = 1;\n// |x"
        );
        assert_eq!(in_file("x.rs", "  |f();", "gcOx<Esc>"), "  // |x\n  f();");
        assert_eq!(in_file("x.html", "|<p>", "gcox<Esc>"), "<p>\n<!-- |x -->");
        // with no comment style, just a new line
        assert_eq!(in_file("x", "|a", "gcox<Esc>"), "a\n|x");
        // gc still waits for a motion
        assert_eq!(in_file("x.rs", "|a\nb", "gcj"), "|// a\n// b");
    }

    #[test]
    fn function_and_class_text_objects_come_from_the_syntax_tree() {
        let code = "struct A {\n    x: u8,\n}\nfn f() {\n    let |a = 1;\n    g();\n}\n";
        assert_eq!(
            in_file("x.rs", code, "dif"),
            "struct A {\n    x: u8,\n}\nfn f() {\n   | \n}\n"
        );
        assert_eq!(
            in_file("x.rs", code, "daf"),
            "struct A {\n    x: u8,\n}\n|\n"
        );
        // not inside a class: the next one; before any function: the next one
        let top = "|struct A {\n    x: u8,\n}\nfn f() {\n    g();\n}";
        assert_eq!(
            in_file("x.rs", top, "dic"),
            "struct A {\n   | \n}\nfn f() {\n    g();\n}"
        );
        assert_eq!(in_file("x.rs", top, "daf"), "struct A {\n    x: u8,\n}\n|");
        assert_eq!(
            in_file("x.py", "def f():\n    |return 1\n", "dif"),
            "def f():\n   | \n"
        );
        // no grammar: nothing
        assert_eq!(in_file("x", "fn f() { |a }", "daf"), "fn f() { |a }");
    }

    #[test]
    fn gc_leaves_the_cursor_where_neovim_does() {
        // gcc: on the first non-blank; gc{motion}: at the start of what it covered
        assert_eq!(
            in_file("x.rs", "    let a|bc = 1;", "gcc"),
            "    |// let abc = 1;"
        );
        assert_eq!(in_file("x.rs", "    // let a|bc;", "gcc"), "    |let abc;");
        assert_eq!(
            in_file("x.rs", "    let a|bc = 1;\n    b();", "gcj"),
            "    // le|t abc = 1;\n    // b();"
        );
        assert_eq!(
            in_file("x.rs", "a();\n    |b();", "gcip"),
            "|// a();\n//     b();"
        );
        assert_eq!(
            in_file("x.rs", "    let a|bc = 1;", "gccu"),
            "    |let abc = 1;"
        );
    }

    /// The marked text after typing `keys` into `text` in a file called `name`.
    fn in_file(name: &str, text: &str, keys: &str) -> String {
        let (mut buffer, pos) = crate::testing::parse_marked(text);
        buffer.set_path(std::path::PathBuf::from(name));
        let editor = crate::editor::Editor::with_cursor(buffer, pos);
        let mut session = crate::session::Session::new(editor);
        for key in crate::testing::keys(keys) {
            session.handle_key(key);
        }
        let editor = session.editor();
        marked(editor.buffer(), editor.cursor().pos)
    }

    #[test]
    fn gc_comments_lines_in_the_files_style_and_back() {
        assert_eq!(
            in_file("a.rs", "fn a() {\n  |b();\n}", "gcc"),
            "fn a() {\n  |// b();\n}"
        );
        // as Neovim: to the first non-blank, where the comment began
        assert_eq!(in_file("a.rs", "  // |b();", "gcc"), "  |b();");
        assert_eq!(in_file("a.py", "|a\n  b\nc", "gcj"), "|# a\n#   b\nc");
        assert_eq!(in_file("a.py", "|a\n  b\nc", "2gcc"), "|# a\n#   b\nc");
        assert_eq!(in_file("a.py", "a\n|b\n\nc", "gcip"), "|# a\n# b\n\nc");
        assert_eq!(in_file("a.html", "|<p>", "gcc"), "|<!-- <p> -->");
        assert_eq!(in_file("a.rs", "a\n|b\nc", "Vkgc"), "|// a\n// b\nc");
        assert_eq!(in_file("a.rs", "|a\nb", "gccj."), "// a\n|// b");
        assert_eq!(in_file("a.rs", "|a", "gccu"), "|a");
    }

    #[test]
    fn gc_says_so_when_the_file_has_no_comment_style() {
        let mut buffer = Buffer::from_text("a");
        buffer.set_path(std::path::PathBuf::from("a.json"));
        let editor = editor_after(buffer, "gcc");
        assert_eq!(editor.buffer().text(), "a");
        assert_eq!(
            editor.status(),
            Some("No comment style is known for this file")
        );
    }

    #[test]
    fn line_ranges_are_replaced_as_one_undo_step() {
        let replaced = |text: &str, lines: std::ops::Range<usize>, with: &[&str]| {
            let mut editor = editor_after(Buffer::from_text(text), "");
            let with: Vec<String> = with.iter().map(|line| line.to_string()).collect();
            editor.replace_line_range(lines, &with);
            let after = editor.buffer().text();
            editor.apply(&crate::action::Action::Undo);
            assert_eq!(
                editor.buffer().text(),
                text,
                "one undo brings {text:?} back"
            );
            after
        };
        assert_eq!(replaced("a\nB\nc", 1..2, &["b"]), "a\nb\nc");
        assert_eq!(replaced("a\nnew\nc", 1..2, &[]), "a\nc");
        assert_eq!(replaced("a\nc", 1..1, &["b"]), "a\nb\nc");
        assert_eq!(replaced("a\nb\nX\nY", 2..4, &["c"]), "a\nb\nc");
        assert_eq!(replaced("a\nb\nX", 2..3, &[]), "a\nb");
        assert_eq!(replaced("a\nb", 2..2, &["c"]), "a\nb\nc");
        assert_eq!(replaced("X\nY", 0..2, &["a", "b"]), "a\nb");

        let mut editor = editor_after(Buffer::from_text("a\nB\nc"), "G");
        editor.replace_line_range(1..2, &["b".to_string()]);
        assert_eq!(editor.cursor().pos, Position::new(1, 0));
    }

    #[test]
    fn insert_at_line_ends() {
        assert_normal(&[
            ("a|bc", "Ax<Esc>", "abc|x"),
            ("  a|bc", "Ix<Esc>", "  |xabc"),
        ]);
    }

    #[test]
    fn new_lines_keep_the_indent() {
        assert_normal(&[
            ("  a|b", "ox<Esc>", "  ab\n  |x"),
            ("  a|b", "Ox<Esc>", "  |x\n  ab"),
            ("  a|b", "ox<CR>y<Esc>", "  ab\n  x\n  |y"),
            ("  a|b", "A<CR>x<Esc>", "  ab\n  |x"),
            ("  a|bc", "i<CR><Esc>", "  a\n | bc"),
            ("  a| bc", "i<CR><Esc>", "  a\n | bc"),
            ("|ab", "ox<Esc>u", "|ab"),
        ]);
    }

    #[test]
    fn an_unused_indent_is_dropped() {
        assert_normal(&[
            ("  a|b", "o<Esc>", "  ab\n|"),
            ("  a|b\nc", "o<Esc>", "  ab\n|\nc"),
            ("a|b", "o<Esc>", "ab\n|"),
            ("  a|b", "o<CR>y<Esc>", "  ab\n\n  |y"),
            ("  a|b", "A<CR><Esc>", "  ab\n|"),
        ]);
    }

    #[test]
    fn join() {
        assert_normal(&[
            ("a|\nb", "J", "a| b"),
            ("|a\n  b", "J", "a| b"),
            ("|a \nb", "J", "a |b"),
            ("|a\n)b", "J", "a|)b"),
            ("|\nb", "J", "|b"),
            ("|a\nb\nc", "3J", "a b| c"),
            ("|a", "J", "|a"),
            ("|a\nb\nc\nd", "VjjJ", "a b| c\nd"),
            ("|a\n\nb", "J", "|a\nb"),
            ("|a\n   \nb", "J", "|a\nb"),
            ("|a\nb\nc", "Ju", "|a\nb\nc"),
        ]);
    }

    #[test]
    fn equals_indents_lines_again_by_their_brackets() {
        assert_eq!(
            in_file("a.rs", "|fn a() {\nb();\n    }", "=G"),
            "|fn a() {\n  b();\n}"
        );
        assert_eq!(
            in_file("a.rs", "fn a() {\n|b();\n}", "=="),
            "fn a() {\n  |b();\n}"
        );
        assert_eq!(in_file("a.rs", "{\n|a\nb\n}", "Vj="), "{\n  |a\n  b\n}");
        assert_eq!(in_file("a.py", "|if a:\nb", "=j"), "|if a:\n  b");
        assert_eq!(in_file("a.rs", "{\n|a\n}", "==u"), "{\n|a\n}");
    }

    #[test]
    fn gq_and_gw_wrap_lines_to_the_text_width() {
        let long = vec!["word"; 20].join(" ");
        let wrapped = in_file("a.txt", &format!("|{long}"), "gqq");
        let (first, second) = (["word"; 16].join(" "), ["word"; 4].join(" "));
        assert_eq!(wrapped, format!("{first}\n|{second}"));
        let kept = in_file("a.txt", &format!("wo|rd {long}"), "gww");
        assert!(kept.starts_with("wo|rd word"), "{kept}");
        assert_eq!(in_file("a.txt", "|a\nb\n\nc", "gqip"), "|a b\n\nc");
        assert_eq!(in_file("a.rs", "|// a\n// b", "gqj"), "|// a b");
        assert_eq!(in_file("a.txt", "|a\nb", "Vjgq"), "|a b");
    }

    #[test]
    fn capital_r_types_over_the_text() {
        assert_normal(&[
            ("|abcd", "Rxy<Esc>", "x|ycd"),
            ("a|b", "Rxyz<Esc>", "axy|z"),
            ("|abc", "Rxy<BS><Esc>", "|xbc"),
            ("|abc", "Rxy<BS><BS><Esc>", "|abc"),
            ("a|b", "Rxyz<BS><BS><Esc>", "a|x"),
            ("a|bc", "R<BS>x<Esc>", "|xbc"),
            ("|ab\ncd", "Rx<CR>y<Esc>", "x\n|y\ncd"),
            ("|abc", "Rxy<Esc>u", "|abc"),
            ("|abcd", "Rx<Esc>l.", "x|xcd"),
        ]);
        assert_eq!(
            crate::testing::type_keys("|ab", "Rx"),
            ("x|b".to_string(), crate::vim::Mode::Replace)
        );
    }

    #[test]
    fn g_j_joins_without_adding_or_removing_spaces() {
        assert_normal(&[
            ("|a\n  b", "gJ", "a|  b"),
            ("|a \nb", "gJ", "a |b"),
            ("|a\nb\nc", "3gJ", "ab|c"),
            ("|a\nb\nc", "VjgJ", "a|b\nc"),
        ]);
    }

    #[test]
    fn ctrl_a_and_ctrl_x_add_to_the_number_at_or_after_the_cursor() {
        assert_normal(&[
            ("|x = 9;", "<C-a>", "x = 1|0;"),
            ("x = 1|23", "<C-x>", "x = 12|2"),
            ("|x = 5", "3<C-a>", "x = |8"),
            ("|x = 1", "5<C-x>", "x = -|4"),
            ("x = |-3", "<C-a>", "x = -|2"),
            ("|a-1", "<C-a>", "a|0"),
            ("|007", "<C-a>", "00|8"),
            ("|0x0f", "<C-a>", "0x1|0"),
            ("|0xFF", "<C-a>", "0x10|0"),
            ("|0b101", "<C-a>", "0b11|0"),
            ("|no number", "<C-a>", "|no number"),
            ("1 |x", "<C-a>", "1 |x"),
            ("|x 1", "<C-a>.", "x |3"),
            ("|1\n1\n1", "Vjj<C-a>", "|2\n2\n2"),
            ("|1\n1\n1", "Vjjg<C-a>", "|2\n3\n4"),
            ("|a 1 2\nb 1", "wwvj<C-x>", "a 1 |1\nb 0"),
        ]);
    }

    #[test]
    fn toggle_case() {
        assert_normal(&[
            ("|abC", "~", "A|bC"),
            ("|abC", "3~", "AB|c"),
            ("|ab", "5~", "A|B"),
            ("a|bc", "vl~", "a|BC"),
            ("|a-b", "~~~", "A-|B"),
        ]);
    }

    #[test]
    fn replace() {
        assert_normal(&[
            ("|abc", "rx", "|xbc"),
            ("|abc", "3rx", "xx|x"),
            ("|ab", "3rx", "|ab"),
            ("|abc", "vlrx", "|xxc"),
            ("|ab\ncd", "Vjrx", "|xx\nxx"),
            ("|abc", "r<Esc>", "|abc"),
        ]);
    }

    #[test]
    fn a_constructor_is_a_function_and_no_class() {
        let code = "class A {\n    A() {\n        |go();\n    }\n    void b() {}\n}\n";
        assert_eq!(in_file("x.java", code, "dac"), "|\n");
        assert_eq!(
            in_file("x.java", code, "daf"),
            "class A {\n   | \n    void b() {}\n}\n"
        );
    }

    #[test]
    fn only_whole_types_are_classes() {
        let code = "enum E {\n    A,\n    |B\n};\nint x;\n";
        assert_eq!(in_file("x.c", code, "dac"), "|;\nint x;\n");
        let code = "enum E {\n    A,\n    |B\n}\n";
        assert_eq!(in_file("X.java", code, "dac"), "|\n");
        let code = "struct S<T: Cl|one> {\n    a: T,\n}\n";
        assert_eq!(in_file("x.rs", code, "dac"), "|\n");
        let code = "class A {\n    Object b = Str|ing.class;\n}\n";
        assert_eq!(in_file("X.java", code, "dac"), "|\n");
    }

    #[test]
    fn a_huge_count_of_r_and_tilde_is_no_overflow() {
        let huge = "9".repeat(30);
        assert_normal(&[
            ("a|bc", &format!("{huge}rx"), "a|bc"),
            ("a|bc", &format!("{huge}~"), "aB|C"),
        ]);
    }

    #[test]
    fn a_click_while_typing_over_starts_anew() {
        let mut editor = editor_after(Buffer::from_text("abcdef"), "Rxy");
        editor.click(Position::new(0, 4));
        let editor = crate::testing::typed_into(editor, "<BS>");
        assert_eq!(editor.buffer().text(), "xycdef");
        assert_eq!(editor.cursor().pos, Position::new(0, 3));
    }
}
