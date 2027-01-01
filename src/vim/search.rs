//! `/` and `?`: patterns in vim's default ("magic") syntax, run with the `regex` crate, and
//! finding matches line by line, wrapping around the buffer as vim's 'wrapscan' does; `:s`
//! replaces them.

use regex::{Captures, Regex, RegexBuilder};

use crate::text::{Buffer, Position};

/// A compiled search, as typed.
#[derive(Debug, Clone)]
pub struct Search {
    pub pattern: String,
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
    pub fn new(pattern: &str) -> Result<Self, String> {
        let (translated, case) = translate(pattern);
        let has_capital = pattern.chars().any(char::is_uppercase);
        let ignore_case = case.unwrap_or(!has_capital);
        let regex = RegexBuilder::new(&translated)
            .case_insensitive(ignore_case)
            .build()
            .map_err(|_| format!("E486: Invalid pattern: {pattern}"))?;
        Ok(Self {
            pattern: pattern.to_string(),
            regex,
        })
    }

    /// A search for the whole word `word` (`*` and `#`).
    pub fn for_word(word: &str) -> Self {
        let regex =
            Regex::new(&format!(r"\b{}\b", regex::escape(word))).expect("an escaped word compiles");
        Self {
            pattern: format!(r"\<{word}\>"),
            regex,
        }
    }

    /// A search for `text` anywhere, inside longer words too (`g*` and `g#`).
    pub fn for_text(text: &str) -> Self {
        let regex = Regex::new(&regex::escape(text)).expect("escaped text compiles");
        Self {
            pattern: text.to_string(),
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
        let mut first = None;
        let mut left = count;
        let mut gone = 0;
        while left > 0 {
            let found = if forward {
                self.next_after(buffer, at)
            } else {
                self.previous_before(buffer, at)
            }?;
            wrapped |= found.wrapped;
            at = found.start;
            left -= 1;
            if first == Some(at) {
                // once around all the matches: a huge count only goes the last part of a round
                left %= gone;
            }
            first = first.or(Some(at));
            gone += 1;
        }
        Some(Found { start: at, wrapped })
    }

    /// The matches on `line`, as char column ranges.
    pub fn matches_on(&self, buffer: &Buffer, line: usize) -> Vec<(usize, usize)> {
        let mut matches = self.spans_on(buffer, line);
        matches.retain(|(start, end)| start != end);
        matches
    }

    /// The matches on `line`, those of no text (`^`, `$`) too, as `:s` and `:g` take them.
    pub fn spans_on(&self, buffer: &Buffer, line: usize) -> Vec<(usize, usize)> {
        let text = buffer.line(line).to_string();
        // columns are counted on from the match before, not from the line's start each time
        let (mut byte, mut col) = (0, 0);
        let mut col_of = |at: usize| {
            col += text[byte..at].chars().count();
            byte = at;
            col
        };
        self.regex
            .find_iter(&text)
            .map(|found| (col_of(found.start()), col_of(found.end())))
            .collect()
    }

    /// The first match on `line` from char column `col` on, as a char column range. What is
    /// before `col` is seen by `^` and word edges only.
    pub fn span_from(&self, buffer: &Buffer, line: usize, col: usize) -> Option<(usize, usize)> {
        let text = buffer.line(line).to_string();
        let ends = text.char_indices().map(|(byte, _)| byte);
        let from = ends.chain([text.len()]).nth(col)?;
        let found = self.regex.find_at(&text, from)?;
        let start = col + text[from..found.start()].chars().count();
        Some((start, start + found.as_str().chars().count()))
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

    /// `:s` with the `c` flag: the line with only the match that begins at char `start`
    /// replaced by `replacement`, and how many matches (always one) it replaced.
    pub fn substitute_at(
        &self,
        line: &str,
        start: usize,
        replacement: &str,
    ) -> Option<(String, usize)> {
        let byte = line
            .char_indices()
            .nth(start)
            .map_or(line.len(), |(byte, _)| byte);
        // searched in the whole line, so `^` and word edges see what comes before
        let captures = self.regex.captures_at(line, byte)?;
        let found = captures.get(0)?;
        if found.start() != byte {
            return None;
        }
        let new = expand(replacement, &captures);
        Some((format!("{}{new}{}", &line[..byte], &line[found.end()..]), 1))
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
    let mut case = Case::default();
    let mut chars = replacement.chars();
    while let Some(c) = chars.next() {
        match c {
            '&' => case.push(&mut expanded, captures[0].chars()),
            '\\' => match chars.next() {
                Some(digit @ '0'..='9') => {
                    let group = digit.to_digit(10).map_or(0, |group| group as usize);
                    let text = captures.get(group).map_or("", |found| found.as_str());
                    case.push(&mut expanded, text.chars());
                }
                // vim's \n puts a NUL; a line break is what people mean by it
                Some('r' | 'n') => case.push(&mut expanded, ['\n'].into_iter()),
                Some('t') => case.push(&mut expanded, ['\t'].into_iter()),
                Some('u') => case.next = Some(true),
                Some('l') => case.next = Some(false),
                Some('U') => case.rest = Some(true),
                Some('L') => case.rest = Some(false),
                Some('e' | 'E') => case = Case::default(),
                Some(other) => case.push(&mut expanded, [other].into_iter()),
                None => expanded.push('\\'),
            },
            c => case.push(&mut expanded, [c].into_iter()),
        }
    }
    expanded
}

/// The case changes `\u` / `\l` / `\U` / `\L` ask for (`true`: upper case); `\e` and `\E`
/// end them. A one-char change goes over a running one (`\U\l&` on `ab` gives `aB`).
#[derive(Default)]
struct Case {
    /// The next char only.
    next: Option<bool>,
    /// Every char until `\e` or `\E`.
    rest: Option<bool>,
}

impl Case {
    /// Appends `text` with the case changes applied; the one-char change is then used up.
    fn push(&mut self, out: &mut String, text: impl Iterator<Item = char>) {
        for c in text {
            match self.next.take().or(self.rest) {
                Some(true) => out.extend(c.to_uppercase()),
                Some(false) => out.extend(c.to_lowercase()),
                None => out.push(c),
            }
        }
    }
}

/// `~` in a replacement stands for the previous one; `\~` is a plain `~`.
pub fn with_previous(replacement: &str, previous: &str) -> String {
    let mut expanded = String::new();
    let mut chars = replacement.chars();
    while let Some(c) = chars.next() {
        match c {
            '~' => expanded.push_str(previous),
            '\\' => match chars.next() {
                Some('~') => expanded.push('~'),
                Some(other) => {
                    expanded.push('\\');
                    expanded.push(other);
                }
                None => expanded.push('\\'),
            },
            c => expanded.push(c),
        }
    }
    expanded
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
                Some('<') => translated.push_str(r"\b{start}"),
                Some('>') => translated.push_str(r"\b{end}"),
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
        assert_eq!(
            translate(r"\<word\>"),
            (r"\b{start}word\b{end}".to_string(), None)
        );
        assert_eq!(translate(r"x\c"), ("x".to_string(), Some(true)));
        assert_eq!(translate(r"^\s*$"), (r"^\s*$".to_string(), None));
    }

    #[test]
    fn smart_case() {
        let buffer = Buffer::from_text("Foo foo");
        let lower = Search::new("foo").unwrap();
        assert_eq!(lower.matches_on(&buffer, 0), [(0, 3), (4, 7)]);
        let capital = Search::new("Foo").unwrap();
        assert_eq!(capital.matches_on(&buffer, 0), [(0, 3)]);
        let forced = Search::new(r"Foo\c").unwrap();
        assert_eq!(forced.matches_on(&buffer, 0).len(), 2);
    }

    #[test]
    fn finding_wraps_around_both_ways() {
        let buffer = Buffer::from_text("x a\nb\nx c x");
        let search = Search::new("x").unwrap();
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
        let search = Search::new("x").unwrap();
        let from = Position::new(0, 2);
        assert_eq!(search.find(&buffer, from, true, 1).unwrap().start, from);
        assert_eq!(search.find(&buffer, from, false, 1).unwrap().start, from);
        assert!(
            Search::new("zz")
                .unwrap()
                .find(&buffer, from, true, 1)
                .is_none()
        );
    }

    #[test]
    fn invalid_patterns_are_reported() {
        assert!(Search::new("[").is_err());
    }

    #[test]
    fn substitute_replaces_the_first_match_or_all() {
        let search = Search::new("a").unwrap();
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
        let search = Search::new(r"\(\w\+\)=\(\w\+\)").unwrap();
        assert_eq!(
            search.substitute("a=1", r"\2=\1 [&]\r\&\t", false),
            Some(("1=a [a=1]\n&\t".to_string(), 1))
        );
        let start = Search::new("^").unwrap();
        assert_eq!(
            start.substitute("x", "# ", true),
            Some(("# x".to_string(), 1))
        );
    }

    #[test]
    fn substitute_changes_the_case_of_the_replacement() {
        let word = Search::new(r"\(\w\+\)").unwrap();
        let once = |search: &Search, text: &str, replacement: &str| {
            search
                .substitute(text, replacement, false)
                .map(|(new, _)| new)
        };
        assert_eq!(once(&word, "abc def", r"\u\1"), Some("Abc def".to_string()));
        assert_eq!(once(&word, "ABC DEF", r"\l\1"), Some("aBC DEF".to_string()));
        let all = Search::new(r"\w\+").unwrap();
        assert_eq!(
            all.substitute("abc def", r"\u\0", true),
            Some(("Abc Def".to_string(), 2))
        );
        assert_eq!(once(&all, "ab cd", r"\U&"), Some("AB cd".to_string()));
        assert_eq!(once(&all, "AB CD", r"\L&"), Some("ab CD".to_string()));
        assert_eq!(
            all.substitute("ab cd", r"\L&", true),
            Some(("ab cd".to_string(), 2))
        );
        assert_eq!(once(&all, "ab", r"XY\UEab"), Some("XYEAB".to_string()));
        assert_eq!(once(&all, "ab", r"XY\eab"), Some("XYab".to_string()));
        assert_eq!(once(&all, "ab", r"\u\Uab"), Some("AB".to_string()));
    }

    #[test]
    fn a_tilde_in_a_replacement_is_the_previous_one() {
        assert_eq!(with_previous("a~b", "X"), "aXb");
        assert_eq!(with_previous(r"a\~b", "X"), "a~b");
        assert_eq!(with_previous(r"\1~", "X"), r"\1X");
        assert_eq!(with_previous("~", "a&b"), "a&b");
    }

    #[test]
    fn word_searches_match_whole_words() {
        let buffer = Buffer::from_text("let letter = let;");
        let search = Search::for_word("let");
        assert_eq!(search.matches_on(&buffer, 0), [(0, 3), (13, 16)]);
    }
}

#[cfg(test)]
mod key_tests {
    use super::Search;
    use crate::testing::assert_normal;
    use crate::text::{Buffer, Position};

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

    #[test]
    fn word_edges_are_a_start_or_an_end() {
        let spans = |pattern: &str, text: &str| {
            Search::new(pattern)
                .unwrap()
                .spans_on(&Buffer::from_text(text), 0)
        };
        assert_eq!(spans(r"\<", "ab cd"), [(0, 0), (3, 3)]);
        assert_eq!(spans(r"\>", "ab cd"), [(2, 2), (5, 5)]);
        assert_eq!(spans(r"\<cd\>", "cde cd"), [(4, 6)]);
    }

    #[test]
    fn a_long_line_with_many_matches_is_searched_quickly() {
        let buffer = Buffer::from_text(&"é ".repeat(200_000));
        let started = std::time::Instant::now();
        assert_eq!(
            Search::new("é").unwrap().spans_on(&buffer, 0).len(),
            200_000
        );
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn a_huge_count_goes_round_the_matches() {
        let buffer = Buffer::from_text("a a a");
        let found =
            Search::new("a")
                .unwrap()
                .find(&buffer, Position::new(0, 0), true, 3_000_000_001);
        assert_eq!(found.unwrap().start, Position::new(0, 2));
    }
}
