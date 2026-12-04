//! `/` and `?`: patterns in vim's default ("magic") syntax, run with the `regex` crate, and
//! finding matches line by line, wrapping around the buffer as vim's 'wrapscan' does; `:s`
//! replaces them.

use regex::{Captures, Regex, RegexBuilder};

use crate::text::{Buffer, Position};

/// A compiled search, as typed and in which direction it was started.
#[derive(Debug, Clone)]
pub struct Search {
    pub pattern: String,
    pub forward: bool,
    regex: Regex,
}

/// Where a search landed, and whether it went past an end of the buffer to get there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub start: Position,
    pub wrapped: bool,
}

impl Search {
    /// Compiles `pattern`. Case is ignored unless the pattern has a capital (smart case, as in
    /// LazyVim); `\c` / `\C` anywhere force it either way.
    pub fn new(pattern: &str, forward: bool) -> Result<Self, String> {
        let (translated, case) = translate(pattern);
        let has_capital = pattern.chars().any(char::is_uppercase);
        let ignore_case = case.unwrap_or(!has_capital);
        let regex = RegexBuilder::new(&translated)
            .case_insensitive(ignore_case)
            .build()
            .map_err(|_| format!("E486: Invalid pattern: {pattern}"))?;
        Ok(Self {
            pattern: pattern.to_string(),
            forward,
            regex,
        })
    }

    /// A search for the whole word `word` (`*` and `#`).
    pub fn for_word(word: &str, forward: bool) -> Self {
        let regex =
            Regex::new(&format!(r"\b{}\b", regex::escape(word))).expect("an escaped word compiles");
        Self {
            pattern: format!(r"\<{word}\>"),
            forward,
            regex,
        }
    }

    /// The `count`th match after `from` (before it, going backwards), wrapping around.
    pub fn find(
        &self,
        buffer: &Buffer,
        from: Position,
        forward: bool,
        count: usize,
    ) -> Option<Found> {
        let mut at = from;
        let mut wrapped = false;
        for _ in 0..count {
            let found = if forward {
                self.next_after(buffer, at)
            } else {
                self.previous_before(buffer, at)
            }?;
            wrapped |= found.wrapped;
            at = found.start;
        }
        Some(Found { start: at, wrapped })
    }

    /// The matches on `line`, as char column ranges.
    pub fn matches_on(&self, buffer: &Buffer, line: usize) -> Vec<(usize, usize)> {
        let text = buffer.line(line).to_string();
        self.regex
            .find_iter(&text)
            .filter(|found| !found.is_empty())
            .map(|found| (char_col(&text, found.start()), char_col(&text, found.end())))
            .collect()
    }

    /// `:s` on one line: the first match (every one when `all`) becomes `replacement`, where
    /// `&` is the match, `\1` ... `\9` its groups and `\r` / `\n` a line break. The new text and
    /// how many matches it replaced; `None` when nothing matched.
    pub fn substitute(&self, line: &str, replacement: &str, all: bool) -> Option<(String, usize)> {
        let mut replaced = 0;
        let limit = if all { 0 } else { 1 };
        let text = self.regex.replacen(line, limit, |captures: &Captures| {
            replaced += 1;
            expand(replacement, captures)
        });
        (replaced > 0).then(|| (text.into_owned(), replaced))
    }

    fn next_after(&self, buffer: &Buffer, from: Position) -> Option<Found> {
        let lines = buffer.line_count();
        // the rest of the cursor line, the lines after, then around from the top
        for step in 0..=lines {
            let line = (from.line + step) % lines;
            let wrapped = from.line + step >= lines;
            let start = self
                .matches_on(buffer, line)
                .into_iter()
                .map(|(start, _)| start)
                .find(|&start| step > 0 || start > from.col)
                .filter(|&start| step < lines || start <= from.col);
            if let Some(col) = start {
                return Some(Found {
                    start: Position::new(line, col),
                    wrapped,
                });
            }
        }
        None
    }

    fn previous_before(&self, buffer: &Buffer, from: Position) -> Option<Found> {
        let lines = buffer.line_count();
        for step in 0..=lines {
            let line = (from.line + lines * 2 - step) % lines;
            let wrapped = step > from.line;
            let start = self
                .matches_on(buffer, line)
                .into_iter()
                .map(|(start, _)| start)
                .rfind(|&start| step > 0 || start < from.col)
                .filter(|&start| step < lines || start >= from.col);
            if let Some(col) = start {
                return Some(Found {
                    start: Position::new(line, col),
                    wrapped,
                });
            }
        }
        None
    }
}

/// A `:s` replacement for one match, in vim's syntax.
fn expand(replacement: &str, captures: &Captures) -> String {
    let mut expanded = String::new();
    let mut chars = replacement.chars();
    while let Some(c) = chars.next() {
        match c {
            '&' => expanded.push_str(&captures[0]),
            '\\' => match chars.next() {
                Some(digit @ '0'..='9') => {
                    let group = digit.to_digit(10).map_or(0, |group| group as usize);
                    expanded.push_str(captures.get(group).map_or("", |found| found.as_str()));
                }
                // vim's \n puts a NUL; a line break is what people mean by it
                Some('r' | 'n') => expanded.push('\n'),
                Some('t') => expanded.push('\t'),
                Some(other) => expanded.push(other),
                None => expanded.push('\\'),
            },
            c => expanded.push(c),
        }
    }
    expanded
}

fn char_col(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

/// Vim's magic syntax in the `regex` crate's: `( ) { } + ? |` are literal unless escaped,
/// `\<` and `\>` are word edges, `~` is literal, `\c` / `\C` set the case (returned).
fn translate(pattern: &str) -> (String, Option<bool>) {
    let mut translated = String::new();
    let mut ignore_case = None;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(special @ ('(' | ')' | '{' | '}' | '+' | '?' | '|')) => {
                    translated.push(special)
                }
                Some('<' | '>') => translated.push_str(r"\b"),
                Some('c') => ignore_case = Some(true),
                Some('C') => ignore_case = Some(false),
                Some(other) => {
                    translated.push('\\');
                    translated.push(other);
                }
                None => translated.push_str(r"\\"),
            },
            '(' | ')' | '{' | '}' | '+' | '?' | '|' | '~' => {
                translated.push('\\');
                translated.push(c);
            }
            c => translated.push(c),
        }
    }
    (translated, ignore_case)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_syntax_becomes_rust_regex() {
        assert_eq!(translate("foo(x)"), (r"foo\(x\)".to_string(), None));
        assert_eq!(translate(r"a\+b\|c"), ("a+b|c".to_string(), None));
        assert_eq!(translate(r"\<word\>"), (r"\bword\b".to_string(), None));
        assert_eq!(translate(r"x\c"), ("x".to_string(), Some(true)));
        assert_eq!(translate(r"^\s*$"), (r"^\s*$".to_string(), None));
    }

    #[test]
    fn smart_case() {
        let buffer = Buffer::from_text("Foo foo");
        let lower = Search::new("foo", true).unwrap();
        assert_eq!(lower.matches_on(&buffer, 0), [(0, 3), (4, 7)]);
        let capital = Search::new("Foo", true).unwrap();
        assert_eq!(capital.matches_on(&buffer, 0), [(0, 3)]);
        let forced = Search::new(r"Foo\c", true).unwrap();
        assert_eq!(forced.matches_on(&buffer, 0).len(), 2);
    }

    #[test]
    fn finding_wraps_around_both_ways() {
        let buffer = Buffer::from_text("x a\nb\nx c x");
        let search = Search::new("x", true).unwrap();
        let at = |line, col| Position::new(line, col);
        let found = |from, forward, count| search.find(&buffer, from, forward, count);
        assert_eq!(
            found(at(0, 0), true, 1),
            Some(Found {
                start: at(2, 0),
                wrapped: false
            })
        );
        assert_eq!(
            found(at(2, 4), true, 1),
            Some(Found {
                start: at(0, 0),
                wrapped: true
            })
        );
        assert_eq!(
            found(at(0, 0), true, 2),
            Some(Found {
                start: at(2, 4),
                wrapped: false
            })
        );
        assert_eq!(
            found(at(2, 0), false, 1),
            Some(Found {
                start: at(0, 0),
                wrapped: false
            })
        );
        assert_eq!(
            found(at(0, 0), false, 1),
            Some(Found {
                start: at(2, 4),
                wrapped: true
            })
        );
    }

    #[test]
    fn a_lone_match_is_found_again_from_itself() {
        let buffer = Buffer::from_text("a x b");
        let search = Search::new("x", true).unwrap();
        let from = Position::new(0, 2);
        assert_eq!(search.find(&buffer, from, true, 1).unwrap().start, from);
        assert_eq!(search.find(&buffer, from, false, 1).unwrap().start, from);
        assert!(
            Search::new("zz", true)
                .unwrap()
                .find(&buffer, from, true, 1)
                .is_none()
        );
    }

    #[test]
    fn invalid_patterns_are_reported() {
        assert!(Search::new("[", true).is_err());
    }

    #[test]
    fn substitute_replaces_the_first_match_or_all() {
        let search = Search::new("a", true).unwrap();
        assert_eq!(
            search.substitute("a a", "b", false),
            Some(("b a".to_string(), 1))
        );
        assert_eq!(
            search.substitute("a a", "b", true),
            Some(("b b".to_string(), 2))
        );
        assert_eq!(search.substitute("x", "b", true), None);
    }

    #[test]
    fn substitute_expands_the_match_groups_and_line_breaks() {
        let search = Search::new(r"\(\w\+\)=\(\w\+\)", true).unwrap();
        assert_eq!(
            search.substitute("a=1", r"\2=\1 [&]\r\&\t", false),
            Some(("1=a [a=1]\n&\t".to_string(), 1))
        );
        let start = Search::new("^", true).unwrap();
        assert_eq!(
            start.substitute("x", "# ", true),
            Some(("# x".to_string(), 1))
        );
    }

    #[test]
    fn word_searches_match_whole_words() {
        let buffer = Buffer::from_text("let letter = let;");
        let search = Search::for_word("let", true);
        assert_eq!(search.matches_on(&buffer, 0), [(0, 3), (13, 16)]);
    }
}

#[cfg(test)]
mod key_tests {
    use crate::testing::assert_normal;

    #[test]
    fn slash_and_question_mark_move_to_matches() {
        assert_normal(&[
            ("|foo bar foo", "/foo<CR>", "foo bar |foo"),
            ("foo bar |foo", "/foo<CR>", "|foo bar foo"),
            ("|a\nb x\nc x", "/x<CR>n", "a\nb x\nc |x"),
            ("|a\nb x\nc x", "/x<CR>N", "a\nb x\nc |x"),
            ("a x\nb x\n|c", "?x<CR>", "a x\nb |x\nc"),
            ("a x\nb x\n|c", "?x<CR>n", "a |x\nb x\nc"),
            ("a x\nb x\n|c", "?x<CR>N", "a |x\nb x\nc"),
            ("|a x x x", "/x<CR>2n", "a x x |x"),
            ("|ab ab ab", "3/ab<CR>", "|ab ab ab"),
        ]);
    }

    #[test]
    fn patterns_use_vims_syntax_and_smart_case() {
        assert_normal(&[
            ("|foo(1) foo(2)", "/foo(<CR>", "foo(1) |foo(2)"),
            ("|x Ax ax", "/Ax<CR>", "x |Ax ax"),
            ("|x Ax ax", "/ax<CR>", "x |Ax ax"),
            (
                "|cat category cat",
                "/\\<lt>cat\\><CR>",
                "cat category |cat",
            ),
        ]);
    }

    #[test]
    fn search_works_with_operators_and_visual_mode() {
        assert_normal(&[
            ("|abc def abc", "d/def<CR>", "|def abc"),
            ("|abc def abc", "c/def<CR>X<Esc>", "|Xdef abc"),
            ("|a b a b", "v/b<CR>d", "| a b"),
            ("|a1b1c1", "d/1<CR>.", "|1c1"),
        ]);
    }

    #[test]
    fn star_and_hash_search_the_word_under_the_cursor() {
        assert_normal(&[
            ("|let a = let", "*", "let a = |let"),
            ("let a = |let", "#", "|let a = let"),
            ("|let letter let", "*", "let letter |let"),
            ("|let letter let", "*n", "|let letter let"),
        ]);
    }

    #[test]
    fn empty_patterns_reuse_the_last_and_escape_cancels() {
        assert_normal(&[
            ("|a b a", "/a<CR>/<CR>", "|a b a"),
            ("|one two", "/two<Esc>", "|one two"),
            ("|one two", "/tw<BS>wo<CR>", "one |two"),
            ("|ab\nzz", "/q<CR>", "|ab\nzz"),
        ]);
    }
}
