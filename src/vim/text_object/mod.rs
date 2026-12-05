//! Text objects (`iw`, `a"`, `i(`, `ip`, `it`): text around the cursor that an operator or a
//! Visual selection takes. Brackets, quotes and tags follow LazyVim's mini.ai: when the cursor
//! isn't inside one, the next one is used.
//!
//! Adding one: a `TextObject` variant, its arm in `TextObject::range`, a binding, test rows.

mod argument;
mod bracket;
mod paragraph;
mod quote;
mod sentence;
mod tag;
mod word;

pub use bracket::BracketKind;
pub use quote::QuoteKind;

use super::{Range, WordKind};
use crate::text::{Buffer, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextObject {
    Word(WordKind),
    Paragraph,
    /// `is` / `as`.
    Sentence,
    /// `trim_inner`: the opening-bracket keys (`i(`) leave the whitespace just inside the
    /// brackets alone, as mini.ai does; the closing ones (`i)`) take it too.
    Bracket {
        kind: BracketKind,
        trim_inner: bool,
    },
    Quote(QuoteKind),
    Tag,
    /// `ia` / `aa`: a comma-separated part of what the brackets around the cursor hold.
    Argument,
    /// `if` / `af`, `ic` / `ac`: a function or class from the syntax tree. The editor finds
    /// it, as the document holds the tree; `range` gives `None`.
    Syntax(crate::syntax::SyntaxObject),
    /// `gn` / `gN`: the match of the last search under the cursor, or the next / previous
    /// one. The editor finds it, as it holds the search; `range` gives `None`.
    SearchMatch {
        forward: bool,
    },
    /// `ih`: the lines changed since the last commit around the cursor, as gitsigns has it.
    /// The editor finds them, as the session hands it the changes; `range` gives `None`.
    Hunk,
}

impl TextObject {
    /// The text the object covers from `cursor`; `around` is the `a` form, `i` otherwise.
    /// An inner object may be empty (`ci(` on `()`).
    pub fn range(
        self,
        buffer: &Buffer,
        cursor: Position,
        around: bool,
        count: usize,
    ) -> Option<Range> {
        match self {
            TextObject::Word(kind) => Some(word::range(buffer, cursor, kind, around, count)),
            TextObject::Paragraph => Some(paragraph::range(buffer, cursor.line, around, count)),
            TextObject::Sentence => sentence::range(buffer, cursor, around, count),
            TextObject::Bracket { kind, trim_inner } => {
                bracket::range(buffer, cursor, kind, around, trim_inner, count)
            }
            TextObject::Quote(kind) => quote::range(buffer, cursor, kind, around),
            TextObject::Tag => tag::range(buffer, cursor, around, count),
            TextObject::Argument => argument::range(buffer, cursor, around, count),
            TextObject::SearchMatch { .. } | TextObject::Syntax(_) | TextObject::Hunk => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn words() {
        assert_normal(&[
            ("foo b|ar baz", "diw", "foo | baz"),
            ("foo b|ar baz", "daw", "foo |baz"),
            ("foo bar b|az", "daw", "foo ba|r"),
            ("foo |  bar", "diw", "foo|bar"),
            ("foo |  bar", "daw", "fo|o"),
            ("a b| c d", "d2aw", "a |b"),
            ("a b| c d", "d3iw", "a b|d"),
            ("foo.b|ar", "diW", "|"),
            ("foo.b|ar baz", "daW", "|baz"),
            ("foo.b|ar", "diw", "foo|."),
            ("foo b|ar baz", "viwd", "foo | baz"),
        ]);
    }

    #[test]
    fn paragraphs() {
        assert_normal(&[
            ("a\n|b\n\nc", "dip", "|\nc"),
            ("a\n|b\n\nc", "dap", "|c"),
            ("a\n\n|c", "dap", "|a"),
            ("a\n|\n\nc", "dip", "a\n|c"),
            ("a\n|b\n\nc\n\nd", "d2ap", "|d"),
            ("a\n|b\n\nc", "vipd", "|\nc"),
        ]);
    }

    #[test]
    fn sentences() {
        assert_normal(&[
            ("One. T|wo. Three.", "dis", "One. | Three."),
            ("One. T|wo. Three.", "das", "One. |Three."),
            ("One. Two. Th|ree.", "das", "One. Two|."),
            ("O|ne. Two.", "d2as", "|"),
            ("One.  |  Two.", "dis", "One.|Two."),
            ("One. T|wo.\nThree.", "dis", "One.| \nThree."),
            ("One. T|wo.\nThree.", "das", "One|.\nThree."),
            ("One. T|wo.", "vasd", "One|."),
            ("a\n|\nb", "dis", "a\n|\nb"),
        ]);
    }

    #[test]
    fn brackets() {
        assert_normal(&[
            ("f(a, |b)", "di(", "f(|)"),
            ("f(a, |b)", "da(", "|f"),
            ("f( a |b )", "di(", "f( | )"),
            ("f( a |b )", "di)", "f(|)"),
            ("f( a |b )", "da(", "|f"),
            ("|f(a) g(b)", "di(", "f(|) g(b)"),
            ("x |y f(a)", "di(", "x y f(|)"),
            ("f(a(|b)c)", "d2i(", "f(|)"),
            ("f(a(|b)c)", "di(", "f(a(|)c)"),
            ("{\n  |a\n}", "di{", "{\n | \n}"),
            ("{\n  |a\n}", "da{", "|"),
            ("{\n  a\n|}", "di{", "{\n | \n}"),
            ("[1, |2]", "di[", "[|]"),
            ("<a|b>", "di<lt>", "<|>"),
            ("f(a, |b)", "dib", "f(|)"),
            ("x {a} (|b)", "dab", "x {a}| "),
            ("f(|)", "ci(Z<Esc>", "f(|Z)"),
            ("f(a, |b)", "vi(d", "f(|)"),
            ("f(a, |b)", "va(d", "|f"),
            ("|f(a", "di(", "|f(a"),
        ]);
    }

    #[test]
    fn quotes() {
        assert_normal(&[
            ("x = \"a|bc\" y", "di\"", "x = \"|\" y"),
            ("x = \"a|bc\" y", "da\"", "x = | y"),
            ("|x = \"abc\" y", "di\"", "x = \"|\" y"),
            ("x = \"abc\" |y \"def\"", "di\"", "x = \"abc\" y \"|\""),
            ("x = \"abc\" |y", "di\"", "x = \"abc\" |y"),
            ("x = \"|\"", "ci\"Z<Esc>", "x = \"|Z\""),
            ("a 'b|c' d", "da'", "a | d"),
            ("x = \"a|bc\"", "yi\"P", "x = \"ab|cabc\""),
            ("say \"a|b\" now", "da\"", "say | now"),
            ("a `b|c` d", "di`", "a `|` d"),
            ("a 'b|c' d", "diq", "a '|' d"),
        ]);
    }

    #[test]
    fn edge_cases_match_lazyvim() {
        assert_normal(&[
            ("f|(a)", "di(", "f(|)"),
            ("f(a|)", "di(", "f(|)"),
            ("{(|a)}", "di{", "{|}"),
            ("{ x (|a) }", "da{", "|"),
            ("f(\n  a,\n  |b\n)", "di(", "f(\n | \n)"),
            ("f(\n  a,\n  |b\n)", "di)", "f(|)"),
            ("f(\n  a,\n  |b\n)", "da(", "|f"),
            ("x = |\"abc\"", "di\"", "x = \"|\""),
            ("x = \"abc|\"", "di\"", "x = \"|\""),
            ("|", "diw", "|"),
            ("a\n|b", "dip", "|"),
            ("|a\n\n", "dap", "|"),
            ("f(a) |x", "di(", "f(a) |x"),
            ("(a) (b|) (c)", "d2i(", "(a) (b) (|)"),
            ("<a>x</a> |<b>y</b>", "dit", "<a>x</a> <b>|</b>"),
            ("<a>\n  |x\n</a>", "dit", "<a>|</a>"),
            ("foo |bar", "viwy$p", "foo barba|r"),
            ("[a, (b|)]", "dib", "[a, (|)]"),
            ("[a, (b|)]", "d2ib", "[|]"),
            ("\"a\\\"|b\"", "di\"", "\"a\\\"|b\""),
            ("say 'it''s' |ok", "di'", "say 'it''s' |ok"),
        ]);
    }

    #[test]
    fn tags() {
        assert_normal(&[
            ("<a>|x</a>", "dit", "<a>|</a>"),
            ("<a>|x</a>", "dat", "|"),
            ("<a><b>|x</b></a>", "d2it", "<a>|</a>"),
            (
                "<div class=\"c\">a|b</div>",
                "dit",
                "<div class=\"c\">|</div>",
            ),
        ]);
    }
}
