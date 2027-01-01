//! Reading YAML: all of it but tags and keys that are more than a text.

use std::collections::HashMap;

use crate::mermaid::Error;
use crate::mermaid::json::{Value, unescaped};

const MAX_DEPTH: usize = 40;
/// What is used again counts each time.
const MAX_VALUES: usize = 20_000;

/// Reads `text`, which starts on the line `first` of the diagram.
pub fn read(text: &str, first: usize) -> Result<Value, Error> {
    let lines = text.lines().map(|line| {
        let text = line.trim_start_matches(' ');
        let indent = line.len() - text.len();
        Line {
            indent,
            text: text.trim_end(),
        }
    });
    let mut reader = Reader {
        lines: lines.collect(),
        at: 0,
        first,
        anchors: HashMap::new(),
        count: 0,
        depth: 0,
    };
    if reader.next().is_some_and(|line| line.text == "---") {
        reader.at += 1;
    }
    let value = reader.block()?;
    match reader.next() {
        None => Ok(value),
        Some(line) if line.text == "..." => Ok(value),
        Some(_) => Err(reader.error("this line does not fit in with those before it")),
    }
}

#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    indent: usize,
    text: &'a str,
}

struct Reader<'a> {
    lines: Vec<Line<'a>>,
    at: usize,
    first: usize,
    anchors: HashMap<String, Value>,
    count: usize,
    depth: usize,
}

impl<'a> Reader<'a> {
    fn error(&self, message: impl Into<String>) -> Error {
        Error::Invalid {
            line: self.first + self.at.min(self.lines.len().saturating_sub(1)),
            message: message.into(),
        }
    }

    /// The next line that says something, without its comment.
    fn next(&mut self) -> Option<Line<'a>> {
        loop {
            let line = *self.lines.get(self.at)?;
            let text = without_comment(line.text);
            if !text.is_empty() {
                return Some(Line { text, ..line });
            }
            self.at += 1;
        }
    }

    fn counted(&mut self, count: usize) -> Result<(), Error> {
        self.count += count;
        if self.count > MAX_VALUES {
            Err(Error::TooLarge)
        } else {
            Ok(())
        }
    }

    /// What starts on the next line: a list, an object or a text.
    fn block(&mut self) -> Result<Value, Error> {
        self.counted(1)?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        let value = match self.next() {
            None => return Err(self.error("the document is missing")),
            Some(line) if is_item(line.text) => self.list(line.indent)?,
            Some(line) if self.key(line.text)?.is_some() => self.object(line.indent)?,
            Some(line) => {
                self.at += 1;
                self.value(line.text, line.indent.checked_sub(1))?
            }
        };
        self.depth -= 1;
        Ok(value)
    }

    fn list(&mut self, indent: usize) -> Result<Value, Error> {
        let mut values = Vec::new();
        while let Some(line) = self.next() {
            if line.indent != indent || !is_item(line.text) {
                break;
            }
            let rest = line.text[1..].trim_start();
            if rest.is_empty() {
                self.at += 1;
                values.push(self.under(indent, false)?);
                continue;
            }
            let inner = indent + line.text.len() - rest.len();
            if is_item(rest) || self.key(rest)?.is_some() {
                // what follows the dash is the first line of a block that is further in
                self.lines[self.at] = Line {
                    indent: inner,
                    text: rest,
                };
                values.push(self.block()?);
            } else {
                self.at += 1;
                values.push(self.value(rest, Some(indent))?);
            }
        }
        Ok(Value::Array(values))
    }

    fn object(&mut self, indent: usize) -> Result<Value, Error> {
        let mut members = Vec::new();
        while let Some(line) = self.next() {
            if line.indent != indent || line.text == "..." {
                break;
            }
            let Some((key, rest)) = self.key(line.text)? else {
                break;
            };
            self.at += 1;
            let value = if rest.is_empty() {
                self.under(indent, true)?
            } else {
                self.value(rest, Some(indent))?
            };
            members.push((key, value));
        }
        Ok(Value::Object(members))
    }

    /// What is on the lines under one that only names it. A list can be no further in than the
    /// name it has.
    fn under(&mut self, indent: usize, is_named: bool) -> Result<Value, Error> {
        match self.next() {
            Some(line) if line.indent > indent => self.block(),
            Some(line) if is_named && line.indent == indent && is_item(line.text) => self.block(),
            _ => {
                self.counted(1)?;
                Ok(Value::Scalar("null".to_string()))
            }
        }
    }

    /// `key: rest`
    fn key(&self, text: &'a str) -> Result<Option<(String, &'a str)>, Error> {
        if text.starts_with('\t') {
            return Err(self.error("a tab can't indent a line"));
        }
        if text == "?" || text.starts_with("? ") {
            return Err(self.error("a key that is more than a text can't be read"));
        }
        let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (key, rest) = match quote {
            Some(quote) => {
                let Some(end) = closing(text, quote) else {
                    return Ok(None);
                };
                let rest = text[end + 1..].trim_start().strip_prefix(':');
                let Some(rest) = rest.filter(|rest| rest.is_empty() || rest.starts_with(' '))
                else {
                    return Ok(None);
                };
                (unquoted(&text[1..end], quote), rest)
            }
            None if text.starts_with(['[', '{', '#', '&', '*', '!', '|', '>']) => return Ok(None),
            None => match colon(text) {
                Some(at) => (text[..at].trim_end().to_string(), &text[at + 1..]),
                None => return Ok(None),
            },
        };
        Ok(Some((key, rest.trim_start())))
    }

    /// The value that starts with `text`, in something that is `around` deep. The line it is on
    /// has been moved past.
    fn value(&mut self, text: &'a str, around: Option<usize>) -> Result<Value, Error> {
        self.counted(1)?;
        let is_in = |line: Line| around.is_none_or(|around| line.indent > around);
        let Some(first) = text.chars().next() else {
            return Ok(Value::Scalar(String::new()));
        };
        match first {
            '!' => Err(self.wrong("a tag can't be read")),
            '&' => {
                let (name, rest) = text[1..].split_once(' ').unwrap_or((&text[1..], ""));
                let value = match (rest.trim_start(), around) {
                    (rest, _) if rest.starts_with('&') => {
                        return Err(self.wrong("a value has one '&name'"));
                    }
                    ("", around) => self.under(around.unwrap_or(0), around.is_some())?,
                    (rest, around) => self.value(rest, around)?,
                };
                self.counted(size(&value))?;
                self.anchors.insert(name.to_string(), value.clone());
                Ok(value)
            }
            '*' => {
                let Some(value) = self.anchors.get(&text[1..]).cloned() else {
                    return Err(self.wrong(format!("there is no '&{}'", &text[1..])));
                };
                self.counted(size(&value))?;
                Ok(value)
            }
            '|' | '>' => {
                let mut lines = Vec::new();
                while let Some(&line) = self.lines.get(self.at) {
                    if !line.text.is_empty() && !is_in(line) {
                        break;
                    }
                    lines.push(line.text);
                    self.at += 1;
                }
                Ok(Value::Scalar(lines.join("\n").trim().to_string()))
            }
            '[' | '{' | '"' | '\'' => {
                let here = self.at - 1;
                let mut text = text.to_string();
                let mut brackets = Brackets::default();
                brackets.take_in(&text);
                while brackets.is_open() {
                    let Some(line) = self.next() else {
                        self.at = here;
                        return Err(self.error(format!("'{first}' is not closed")));
                    };
                    brackets.take_in(line.text);
                    text.push(' ');
                    text.push_str(line.text);
                    self.at += 1;
                }
                let mut flow = Flow {
                    text: &text,
                    count: 0,
                    anchors: &mut self.anchors,
                };
                let value = flow.value(0);
                let value = value.filter(|_| flow.text.trim_start().is_empty());
                let count = flow.count;
                self.counted(count)?;
                let value = value.ok_or_else(|| self.wrong(format!("can't read '{text}'")))?;
                Ok(value)
            }
            _ => {
                let mut text = text.to_string();
                while let Some(line) = self.next().filter(|&line| is_in(line)) {
                    if self.key(line.text)?.is_some() {
                        return Err(self.error("this line is too far in"));
                    }
                    text.push(' ');
                    text.push_str(line.text);
                    self.at += 1;
                }
                Ok(Value::Scalar(text))
            }
        }
    }

    /// What is wrong on the line before.
    fn wrong(&mut self, message: impl Into<String>) -> Error {
        self.at = self.at.saturating_sub(1);
        self.error(message)
    }
}

/// How many values it takes the room of; a long text is more than one.
fn size(value: &Value) -> usize {
    let text = |text: &str| text.len() / 100;
    match value {
        Value::Scalar(own) => 1 + text(own),
        Value::Object(members) => {
            let members = members.iter().map(|(key, value)| text(key) + size(value));
            1 + members.sum::<usize>()
        }
        Value::Array(values) => 1 + values.iter().map(size).sum::<usize>(),
    }
}

fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

/// Where the `:` after a key is.
fn colon(text: &str) -> Option<usize> {
    let mut found = text.match_indices(':').map(|(at, _)| at);
    found.find(|at| text[at + 1..].is_empty() || text[at + 1..].starts_with(' '))
}

/// Where the text in quotes that `text` starts with ends.
fn closing(text: &str, quote: char) -> Option<usize> {
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if quote == '"' && c == '\\' {
            chars.next();
        } else if c == quote {
            if quote == '\'' && chars.next_if(|&(_, next)| next == quote).is_some() {
                continue;
            }
            return Some(at);
        }
    }
    None
}

fn unquoted(text: &str, quote: char) -> String {
    if quote == '"' {
        unescaped(text)
    } else {
        text.replace("''", "'")
    }
}

/// `text` up to a `#` after a space, outside of quotes.
fn without_comment(text: &str) -> &str {
    let (mut quote, mut before) = (None, ' ');
    for (at, c) in text.char_indices() {
        match quote {
            Some(open) => {
                if c == open && !(open == '"' && before == '\\') {
                    quote = None;
                }
            }
            None if c == '#' && before.is_whitespace() => return text[..at].trim_end(),
            // in a word it is no more than an apostrophe
            None if matches!(c, '"' | '\'')
                && (before.is_whitespace() || "[{,:".contains(before)) =>
            {
                quote = Some(c);
            }
            None => {}
        }
        before = c;
    }
    text
}

/// What is open at the end of the lines so far.
#[derive(Default)]
struct Brackets {
    depth: usize,
    quote: Option<char>,
}

impl Brackets {
    fn take_in(&mut self, text: &str) {
        let (mut is_escaped, mut before) = (false, ' ');
        for c in text.chars() {
            match self.quote {
                Some('"') if c == '\\' || is_escaped => is_escaped = !is_escaped,
                Some(quote) if c == quote => self.quote = None,
                Some(_) => {}
                None if matches!(c, '"' | '\'') && !before.is_alphanumeric() => {
                    self.quote = Some(c)
                }
                None if matches!(c, '[' | '{') => self.depth += 1,
                None if matches!(c, ']' | '}') => self.depth = self.depth.saturating_sub(1),
                None => {}
            }
            before = c;
        }
    }

    fn is_open(&self) -> bool {
        self.depth > 0 || self.quote.is_some()
    }
}

/// `[a, {b: c}]`, all on one line.
struct Flow<'a> {
    text: &'a str,
    count: usize,
    anchors: &'a mut HashMap<String, Value>,
}

impl Flow<'_> {
    fn eat(&mut self, token: char) -> bool {
        self.text = self.text.trim_start();
        let rest = self.text.strip_prefix(token);
        self.text = rest.unwrap_or(self.text);
        rest.is_some()
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        self.count += 1;
        if depth > MAX_DEPTH || self.count > MAX_VALUES {
            return None;
        }
        if self.eat('*') {
            let name = self.name().to_string();
            let value = self.anchors.get(&name)?;
            self.count += size(value);
            return (self.count <= MAX_VALUES).then(|| value.clone());
        }
        if self.eat('&') {
            let name = self.name().to_string();
            let value = self.value(depth + 1)?;
            self.count += size(&value);
            self.anchors.insert(name, value.clone());
            return Some(value);
        }
        if self.eat('[') {
            let mut values = Vec::new();
            while !self.eat(']') {
                values.push(self.value(depth + 1)?);
                if !self.eat(',') && !self.text.starts_with(']') {
                    return None;
                }
            }
            return Some(Value::Array(values));
        }
        if self.eat('{') {
            let mut members = Vec::new();
            while !self.eat('}') {
                let key = self.scalar(true)?;
                let value = if self.eat(':') {
                    self.value(depth + 1)?
                } else {
                    Value::Scalar("null".to_string())
                };
                members.push((key, value));
                if !self.eat(',') && !self.text.starts_with('}') {
                    return None;
                }
            }
            return Some(Value::Object(members));
        }
        self.scalar(false).map(Value::Scalar)
    }

    /// The name after a `&` or a `*`.
    fn name(&mut self) -> &str {
        let is_end = |c: char| c.is_whitespace() || ",[]{}".contains(c);
        let end = self.text.find(is_end).unwrap_or(self.text.len());
        let (name, rest) = self.text.split_at(end);
        self.text = rest;
        name
    }

    fn scalar(&mut self, is_key: bool) -> Option<String> {
        self.text = self.text.trim_start();
        let text = self.text;
        if let Some(quote) = text.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let end = closing(text, quote)?;
            self.text = text[end + 1..].trim_start();
            return Some(unquoted(&text[1..end], quote));
        }
        let end = text.find([',', ']', '}', '[', '{']).unwrap_or(text.len());
        let end = if is_key {
            colon(&text[..end]).unwrap_or(end)
        } else {
            end
        };
        let word = text[..end].trim();
        self.text = &text[end..];
        (!word.is_empty()).then(|| word.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As it would be in JSON, with every scalar as it is.
    fn written(value: &Value) -> String {
        match value {
            Value::Scalar(text) => text.clone(),
            Value::Object(members) => {
                let members = members
                    .iter()
                    .map(|(key, value)| format!("{key}={}", written(value)));
                format!("{{{}}}", members.collect::<Vec<_>>().join(" "))
            }
            Value::Array(values) => {
                format!(
                    "[{}]",
                    values.iter().map(written).collect::<Vec<_>>().join(" ")
                )
            }
        }
    }

    #[test]
    fn every_way_to_write_a_value_is_read() {
        for (text, expected) in [
            (
                "a: 1\nb:\n  c: x # y\n  d:\ne: z",
                "{a=1 b={c=x d=null} e=z}",
            ),
            (
                "on:\n- a\n- b: 1\n  c: 2\n-\n  - d\nf: http://x#y",
                "{on=[a {b=1 c=2} [d]] f=http://x#y}",
            ),
            ("- - a\n  - b\n- c", "[[a b] c]"),
            (
                "a: [1, {b: 'c''d', e}, \"f\\\"g\"]",
                "{a=[1 {b=c'd e=null} f\"g]}",
            ),
            ("a: [1,\n  2 # x\n  ]\n\"b c\": 3", "{a=[1 2] b c=3}"),
            (
                "a: |\n  x: 1\n\n  # y\nb: >-\n  z\n  w",
                "{a=x: 1\n\n# y b=z\nw}",
            ),
            ("a: one\n  two\nb: don't # x", "{a=one two b=don't}"),
            (
                "a: &x\n  b: 1\nc: *x\nd: &y 2\ne: *y",
                "{a={b=1} c={b=1} d=2 e=2}",
            ),
            ("---\n  # x\n  a: {}\n  b: []\n...", "{a={} b=[]}"),
            ("just text", "just text"),
        ] {
            let read = read(text, 1).map(|value| written(&value));
            assert_eq!(read.as_deref(), Ok(expected), "{text}");
        }
    }

    #[test]
    fn what_is_wrong_is_told_with_its_line() {
        for (text, line) in [
            ("a: 1\nb: !!str 2", 2),
            ("? a\n: b", 1),
            ("a: 1\n\n  b: 2", 3),
            ("a: 1\nb", 2),
            ("a:\n  b: 1\n c: 2", 3),
            ("a: [1, 2\nb: 3", 1),
            ("x: 1\na: *b", 2),
            ("a:\n\tb: 1", 2),
        ] {
            let found = match read(text, 1) {
                Err(Error::Invalid { line, .. }) => line,
                other => panic!("{text}: {other:?}"),
            };
            assert_eq!(found, line, "{text}");
        }
    }

    #[test]
    fn what_is_used_again_and_again_has_an_end() {
        let first = "a0: &a0 [1, 1, 1, 1, 1, 1, 1, 1, 1]\n".to_string();
        let text = (1..9).fold(first, |text, n| {
            let again = vec![format!("*a{}", n - 1); 9].join("\n  - ");
            text + &format!("a{n}: &a{n}\n  - {again}\n")
        });
        assert_eq!(read(&text, 1), Err(Error::TooLarge));
        assert!(read(&"- ".repeat(5000), 1).is_err());
        assert!(read(&format!("a: {}", "[".repeat(5000)), 1).is_err());
    }
}
