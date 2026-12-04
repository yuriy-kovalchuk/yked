//! Line and char commands: new lines with autoindent, `J`, `~`, `r`, `gc` comments.

use super::Editor;
use crate::syntax::Language;
use crate::text::Position;
use crate::vim::{Mode, Range, comment};

impl Editor {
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

    /// Leaving Insert on a line that only holds the indent it was given empties it, as in vim.
    pub(super) fn drop_unused_auto_indent(&mut self) {
        let line = self.view.cursor.pos.line;
        if self.is_unused_auto_indent(line) {
            let end = Position::new(line, self.doc.buffer.line_len(line));
            self.doc.buffer.remove(Position::new(line, 0), end);
        }
        self.view.auto_indent_line = None;
    }

    pub(super) fn join_lines(&mut self, count: Option<usize>) {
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
            let col = self.join_next_line(first);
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
        let end = (col + count.unwrap_or(1)).min(self.doc.buffer.line_len(line));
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

    /// `r`: fails (does nothing) when the line has fewer than `count` chars left.
    pub(super) fn replace_char(&mut self, ch: char, count: Option<usize>) {
        if let Some(range) = self.selection() {
            self.mode = Mode::Normal;
            self.map_chars(range, |c| {
                if c == '\n' {
                    c.to_string()
                } else {
                    ch.to_string()
                }
            });
            return;
        }
        let Position { line, col } = self.view.cursor.pos;
        let end = col + count.unwrap_or(1);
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
        };
        let text = self.doc.buffer.text_between(start, end);
        let mapped: String = text.chars().map(&map).collect();
        if mapped != text {
            self.doc.buffer.remove(start, end);
            self.doc.buffer.insert(start, &mapped);
        }
        self.place_cursor(start);
    }

    /// `gc`: the lines `range` touches are commented out, or back in, in the file's style.
    pub(super) fn toggle_comment(&mut self, range: Range) {
        let style = self
            .doc
            .buffer
            .path()
            .and_then(Language::for_path)
            .map_or("", |language| language.comment);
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
        self.place_cursor(Position::new(first, self.view.cursor.pos.col));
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
        let last = buffer.line_count() - 1;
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
        let line = lines.start.min(self.doc.buffer.line_count() - 1);
        self.place_cursor(Position::new(line, 0));
    }
}

/// The lines a selection touches; one ending on a line break doesn't reach the next line.
fn lines_of(range: Range) -> (usize, usize) {
    match range {
        Range::Lines { first, last } => (first, last),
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
        assert_eq!(in_file("a.rs", "  // |b();", "gcc"), "  b()|;");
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
}
