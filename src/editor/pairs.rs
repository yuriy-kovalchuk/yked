//! Auto-pairs, as LazyVim's mini.pairs: typing `(` `[` `{` `"` `'` `` ` `` adds its closing
//! char after the cursor, typing that closer steps over it, `<BS>` between a pair deletes
//! both and `<CR>` between brackets opens an indented line. Nothing is added before a word
//! char or another opener, inside a string, after a backslash, for `'` after a letter
//! (`don't`), or when the line already has more closers than openers. `<Space>up` turns it
//! off.

use super::Editor;
use crate::text::Position;
use crate::vim::indent::{SHIFT_WIDTH, width};

/// Each opener and its closer.
const PAIRS: [(char, char); 6] = [
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('"', '"'),
    ('\'', '\''),
    ('`', '`'),
];

/// Next chars that mean "don't pair" (LazyVim's `skip_next`).
fn blocks_pairing(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '%' | '\'' | '[' | '"' | '.' | '`' | '$')
}

impl Editor {
    /// Types `c` in INSERT mode; true when auto-pairs took care of it (added a pair, or
    /// stepped over a closer), false when it is typed as it is.
    pub(super) fn type_paired(&mut self, c: char) -> bool {
        if !self.auto_pairs {
            return false;
        }
        let (before, next) = self.chars_around_cursor();
        let is_closer = PAIRS.iter().any(|&(_, close)| close == c);
        if is_closer && next == Some(c) {
            let pos = self.view.cursor.pos;
            self.place_cursor(Position::new(pos.line, pos.col + 1));
            return true;
        }
        let Some(&(_, close)) = PAIRS.iter().find(|&&(open, _)| open == c) else {
            return false;
        };
        let after_backslash = before == Some('\\');
        let after_letter = c == '\'' && before.is_some_and(char::is_alphanumeric);
        if after_backslash
            || after_letter
            || next.is_some_and(blocks_pairing)
            || self.in_string()
            || (c != close && next == Some(close) && self.line_has_unbalanced(c, close))
        {
            return false;
        }
        let pos = self.view.cursor.pos;
        self.doc.buffer.insert(pos, &format!("{c}{close}"));
        self.place_cursor(Position::new(pos.line, pos.col + 1));
        true
    }

    /// `<BS>` between an opener and its closer deletes both; true when it did.
    pub(super) fn delete_pair(&mut self) -> bool {
        if !self.auto_pairs {
            return false;
        }
        let (Some(before), Some(next)) = self.chars_around_cursor() else {
            return false;
        };
        if !PAIRS.contains(&(before, next)) {
            return false;
        }
        let Position { line, col } = self.view.cursor.pos;
        let start = Position::new(line, col - 1);
        self.doc.buffer.remove(start, Position::new(line, col + 1));
        self.place_cursor(start);
        true
    }

    /// `<CR>` between brackets: the closer goes on a line of its own, the cursor on an
    /// indented line between; true when it did.
    pub(super) fn open_pair(&mut self) -> bool {
        if !self.auto_pairs {
            return false;
        }
        let (Some(before), Some(next)) = self.chars_around_cursor() else {
            return false;
        };
        if !matches!((before, next), ('(', ')') | ('[', ']') | ('{', '}')) {
            return false;
        }
        let Position { line, col } = self.view.cursor.pos;
        let text = self.doc.buffer.line(line).to_string();
        let indent: String = text
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let inner = " ".repeat(width(&indent) + SHIFT_WIDTH);
        self.doc
            .buffer
            .insert(Position::new(line, col), &format!("\n{inner}\n{indent}"));
        self.place_cursor(Position::new(line + 1, inner.chars().count()));
        self.view.auto_indent_line = Some(line + 1);
        true
    }

    /// `<Space>up`: auto-pairs on or off.
    pub(super) fn toggle_auto_pairs(&mut self) {
        self.auto_pairs = !self.auto_pairs;
        let state = if self.auto_pairs { "on" } else { "off" };
        self.status = Some(format!("Auto pairs {state}"));
    }

    /// The chars just before and just after the cursor on its line.
    fn chars_around_cursor(&self) -> (Option<char>, Option<char>) {
        let Position { line, col } = self.view.cursor.pos;
        let text = self.doc.buffer.line(line);
        let before = col.checked_sub(1).and_then(|at| text.get_char(at));
        let next = text.get_char(col).filter(|c| *c != '\n' && *c != '\r');
        (before, next)
    }

    /// Whether the cursor is inside a string, by the syntax colours (LazyVim's `skip_ts`).
    fn in_string(&self) -> bool {
        let pos = self.view.cursor.pos;
        self.doc
            .highlights(pos.line..pos.line + 1)
            .iter()
            .any(|span| span.name.starts_with("string") && span.start < pos && pos < span.end)
    }

    /// Whether the cursor's line has more `close` than `open` (LazyVim's `skip_unbalanced`).
    fn line_has_unbalanced(&self, open: char, close: char) -> bool {
        let text = self.doc.buffer.line(self.view.cursor.pos.line);
        let count = |c: char| text.chars().filter(|&other| other == c).count();
        count(close) > count(open)
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, type_keys};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn openers_add_their_closer_and_closers_step_over_it() {
        assert_eq!(type_keys("|", "if("), ("f(|)".to_string(), Mode::Insert));
        assert_eq!(type_keys("|", "i\"a"), ("\"a|\"".to_string(), Mode::Insert));
        assert_normal(&[
            ("|", "if(x)<Esc>", "f(x|)"),
            ("|", "i[1, 2]<Esc>", "[1, 2|]"),
            ("|", "i\"hi\"<Esc>", "\"hi|\""),
            ("|", "i{}<Esc>", "{|}"),
        ]);
    }

    #[test]
    fn no_pair_where_it_would_get_in_the_way() {
        assert_normal(&[
            // before a word
            ("|x", "i(<Esc>", "|(x"),
            // an apostrophe after a letter
            ("|", "idon't<Esc>", "don'|t"),
            // after a backslash
            ("|", "i\\(<Esc>", "\\|("),
            // the line already has a closer too many
            ("|)", "i(<Esc>", "|()"),
        ]);
    }

    #[test]
    fn backspace_deletes_both_and_enter_opens_the_pair() {
        assert_normal(&[
            ("|", "i(<BS>x<Esc>", "|x"),
            ("|", "i\"<BS><Esc>", "|"),
            ("|", "ifn f() {<CR>x<Esc>", "fn f() {\n  |x\n}"),
            ("  |", "A[<CR><Esc>", "  [\n|\n  ]"),
        ]);
    }

    #[test]
    fn space_up_turns_auto_pairs_off_and_on() {
        let editor = editor_after(Buffer::from_text(""), " upi(<Esc>");
        assert_eq!(editor.buffer().text(), "(");
        assert_eq!(editor.status(), Some("Auto pairs off"));
        let editor = editor_after(Buffer::from_text(""), " up upi(<Esc>");
        assert_eq!(editor.buffer().text(), "()");
    }
}
