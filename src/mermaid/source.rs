//! What every diagram's text has: a title and settings before it, comments, statements. And
//! [`Cursor`], which reads a statement piece by piece.

use super::Error;
use super::config::Config;
use super::label::entity_length;

/// A diagram's text without its front matter, directives and comments.
#[derive(Debug, Default, PartialEq)]
pub struct Source {
    /// The word it starts with: `flowchart`, `sequenceDiagram`.
    pub kind: String,
    /// What follows that word; the lines left out are empty, so lines keep their numbers.
    pub body: String,
    /// The line `body` starts on, from 1.
    pub line: usize,
    pub title: Option<String>,
    pub config: Config,
    /// The time it is drawn at, in milliseconds since 1970.
    pub now: i64,
    /// How many diagrams it is in.
    pub depth: usize,
}

impl Source {
    pub fn read(text: &str) -> Self {
        let mut source = Self::default();
        let mut lines = text.lines().enumerate().peekable();
        let mut is_front_matter = false;
        let mut is_directive = false;
        // a setting is on the line it has in the text
        let (mut yaml, mut yaml_lines) = (String::new(), 0);
        let (mut directive, mut directive_line) = (String::new(), 1);
        let mut directives = Vec::new();
        while let Some((index, line)) = lines.next() {
            let trimmed = line.trim();
            let has_started = !source.kind.is_empty();
            if is_directive || trimmed.starts_with("%%{") {
                if !is_directive {
                    directive_line = index + 1;
                }
                let end = trimmed.find("}%%");
                is_directive = end.is_none();
                let part = &trimmed[..end.unwrap_or(trimmed.len())];
                directive += part.strip_prefix("%%{").unwrap_or(part);
                directive.push('\n');
                if !is_directive {
                    directives.push((std::mem::take(&mut directive), directive_line));
                }
            } else if !has_started && trimmed == "---" {
                is_front_matter = !is_front_matter;
                continue;
            } else if is_front_matter {
                yaml.extend(std::iter::repeat_n('\n', index - yaml_lines));
                yaml += line;
                yaml.push('\n');
                yaml_lines = index + 1;
                continue;
            } else if trimmed.starts_with("%%") {
                // a comment
            } else if has_started {
                source.body.push_str(line);
            } else if !trimmed.is_empty() {
                let end = trimmed
                    .find(|c: char| c.is_whitespace() || matches!(c, ';' | ':'))
                    .unwrap_or(trimmed.len());
                source.kind = trimmed[..end].to_string();
                source.body = trimmed[end..].trim_start_matches(':').to_string();
                source.line = index + 1;
                if lines.peek().is_some() {
                    source.body.push('\n');
                }
                continue;
            }
            if has_started {
                source.body.push('\n');
            }
        }
        // what a directive says goes over what is before the diagram
        source.config.read_yaml(&yaml);
        for (directive, line) in &directives {
            source.config.read_directive(directive, *line);
        }
        let title = source.config.get("title").map(str::to_string);
        source.title = title.filter(|title| !title.is_empty());
        source
    }

    pub fn cursor(&self) -> Cursor<'_> {
        Cursor {
            text: &self.body,
            at: 0,
            first_line: self.line,
        }
    }
}

/// `text` without the quotes around it.
pub fn unquoted(text: &str) -> &str {
    for quote in ['"', '\''] {
        let inner = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote));
        if let Some(inner) = inner {
            return inner;
        }
    }
    text
}

/// The word a line starts with, and what follows it.
pub fn first_word(line: &str) -> (&str, &str) {
    let (word, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
    (word, rest.trim())
}

/// `text` cut at each `separator` that is not in quotes.
pub fn split_outside_quotes(text: &str, separator: char) -> impl Iterator<Item = &str> {
    let mut is_quoted = false;
    text.split(move |c| {
        is_quoted ^= c == '"';
        c == separator && !is_quoted
    })
    .map(str::trim)
}

/// The settings between the braces of `@{ shape: rect, "label": "a, b" }`.
pub fn settings(text: &str) -> Vec<(String, String)> {
    let mut quote = None;
    let parts = text.split(|c| {
        match quote {
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            _ => {}
        }
        quote.is_none() && matches!(c, ',' | '\n')
    });
    parts
        .filter_map(|part| {
            let (name, value) = part.split_once(':')?;
            let clean = |text: &str| unquoted(text.trim()).trim().to_string();
            Some((clean(name), clean(value)))
        })
        .collect()
}

/// A place in a diagram's text, moving on as it is read.
#[derive(Debug, Clone)]
pub struct Cursor<'a> {
    text: &'a str,
    at: usize,
    first_line: usize,
}

impl<'a> Cursor<'a> {
    /// The name that comes next, or "". A dash or dot in it is followed by more of the name;
    /// others start a link.
    pub fn name(&mut self) -> &'a str {
        let rest = self.rest();
        let mut end = 0;
        for (at, c) in rest.char_indices() {
            let next = rest[at + c.len_utf8()..].chars().next();
            let goes_on =
                matches!(c, '-' | '.') && at > 0 && next.is_some_and(char::is_alphanumeric);
            let is_name = c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace());
            if !is_name && !goes_on {
                break;
            }
            end = at + c.len_utf8();
        }
        self.at += end;
        &rest[..end]
    }

    /// Moves past the one of `words` that comes next, and the spaces after it. A word that a sign
    /// follows is the name of something.
    pub fn keyword(&mut self, words: &[&'static str]) -> Option<&'static str> {
        let word = self.clone().take_while(|c| c.is_ascii_alphabetic());
        let found = words.iter().find(|&&other| other == word)?;
        let after = &self.rest()[word.len()..];
        let next = after.trim_start_matches([' ', '\t']);
        let goes_on = |c: char| c.is_alphanumeric() || !c.is_ascii() || "_`\"[*".contains(c);
        if next.len() == after.len() || !next.starts_with(goes_on) {
            return None;
        }
        self.at += self.rest().len() - next.len();
        Some(found)
    }

    /// The next `length` bytes, which are whole chars.
    pub fn take(&mut self, length: usize) -> &'a str {
        let taken = &self.rest()[..length];
        self.at += length;
        taken
    }

    /// Text in quotes, if it comes next.
    pub fn quoted(&mut self) -> Option<&'a str> {
        let inner = self.rest().strip_prefix('"')?;
        let end = inner.find('"')?;
        self.at += end + 2;
        Some(&inner[..end])
    }

    /// Moves past one of the texts for who can't see the drawing, if it comes next: `accTitle: x`,
    /// `accDescr: x`, or `accDescr { x }` over any number of lines.
    pub fn skips_description(&mut self) -> bool {
        let mut ahead = self.clone();
        let is_long = ahead.eat("accDescr");
        if !is_long && !ahead.eat("accTitle") {
            return false;
        }
        ahead.skip_spaces();
        let is_block = is_long && ahead.peek() == Some('{');
        if !is_block && ahead.peek() != Some(':') {
            return false;
        }
        if !is_block || ahead.until("}").is_none() {
            ahead.line();
        }
        *self = ahead;
        true
    }

    pub fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    pub fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub fn is_done(&self) -> bool {
        self.rest().is_empty()
    }

    /// Moves past `token` if it comes next.
    pub fn eat(&mut self, token: &str) -> bool {
        let is_next = self.rest().starts_with(token);
        if is_next {
            self.at += token.len();
        }
        is_next
    }

    /// Takes the chars that come next as long as `is_wanted`.
    pub fn take_while(&mut self, is_wanted: impl FnMut(char) -> bool) -> &'a str {
        let rest = self.rest();
        let mut is_wanted = is_wanted;
        let end = rest.find(|c| !is_wanted(c)).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    pub fn skip_spaces(&mut self) {
        self.take_while(|c| matches!(c, ' ' | '\t' | '\r'));
    }

    /// To the next statement: over spaces, line ends and semicolons.
    pub fn skip_to_statement(&mut self) {
        self.take_while(|c| c.is_whitespace() || c == ';');
    }

    /// The rest of the line, without the spaces around it.
    pub fn line(&mut self) -> &'a str {
        self.take_while(|c| c != '\n').trim()
    }

    /// The rest of the line, or up to a semicolon, which ends a statement.
    pub fn directive(&mut self) -> &'a str {
        self.take_while(|c| !matches!(c, '\n' | ';')).trim()
    }

    /// A statement that has text in it: a semicolon in quotes, or one that ends the name of a
    /// character (`#9829;`), belongs to the text.
    pub fn statement(&mut self) -> &'a str {
        let line = self.rest().split('\n').next().unwrap_or_default();
        let mut is_quoted = false;
        // where the last name of a character could start
        let mut name = None;
        let end = line.char_indices().find_map(|(at, c)| {
            match c {
                '"' => is_quoted = !is_quoted && line[at + 1..].contains('"'),
                '#' | '&' => name = Some(at),
                ';' if !is_quoted => {
                    let is_name = name
                        .take()
                        .and_then(|start| {
                            entity_length(&line[start..]).map(|length| start + length)
                        })
                        .is_some_and(|end| end == at + 1);
                    return (!is_name).then_some(at);
                }
                _ => {}
            }
            None
        });
        let statement = &line[..end.unwrap_or(line.len())];
        self.at += statement.len();
        statement.trim()
    }

    /// The text up to `token`, moving past it, where a token in quotes is text; `None` when it
    /// never comes.
    pub fn until_outside_quotes(&mut self, token: char) -> Option<&'a str> {
        let mut is_quoted = false;
        let is_end = |c| {
            is_quoted ^= c == '"';
            c == token && !is_quoted
        };
        let Some(end) = self.rest().find(is_end) else {
            // a quote that is never closed is a char as others are
            return self.until(token.encode_utf8(&mut [0; 4]));
        };
        let text = &self.rest()[..end];
        self.at += end + token.len_utf8();
        Some(text)
    }

    /// The text up to `token`, moving past it; `None` when it never comes.
    pub fn until(&mut self, token: &str) -> Option<&'a str> {
        let end = self.rest().find(token)?;
        let text = &self.rest()[..end];
        self.at += end + token.len();
        Some(text)
    }

    /// The line of the diagram's text this is on, from 1.
    pub fn line_number(&self) -> usize {
        self.first_line + self.text[..self.at].matches('\n').count()
    }

    /// What is wrong here.
    pub fn error(&self, message: impl Into<String>) -> Error {
        Error::Invalid {
            line: self.line_number(),
            message: message.into(),
        }
    }

    /// That what comes next makes no sense.
    pub fn unexpected(&self) -> Error {
        let next: String = self.rest().lines().next().unwrap_or("").trim().into();
        if next.is_empty() {
            return self.error("something is missing at the end of the line");
        }
        let short: String = next.chars().take(30).collect();
        self.error(format!("can't read '{short}'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_settings_and_comments_are_no_part_of_the_body() {
        let text = "---\ntitle: \"My graph\"\nconfig:\n  theme: dark\n---\n%% note\nflowchart LR\n\
                    a %% kept\n%%{init: {\n}}%%\nb";
        let source = Source::read(text);
        assert_eq!(source.kind, "flowchart");
        assert_eq!(source.title.as_deref(), Some("My graph"));
        assert_eq!(source.line, 7);
        assert_eq!(source.body, " LR\na %% kept\n\n\nb\n");
    }

    #[test]
    fn settings_keep_commas_in_quotes() {
        let read = settings(r#" shape: rect, "label": "a, b: c" "#);
        let expected = [("shape", "rect"), ("label", "a, b: c")];
        assert_eq!(read, expected.map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn an_error_names_its_line() {
        let source = Source::read("graph\na\n???");
        let mut cursor = source.cursor();
        cursor.until("a\n");
        let message = "can't read '???'".to_string();
        assert_eq!(cursor.unexpected(), Error::Invalid { line: 3, message });
    }
}
