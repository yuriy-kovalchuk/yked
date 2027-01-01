//! Reading JSON, as strict as it is meant to be.

use super::Error;
use super::source::Cursor;

const MAX_DEPTH: usize = 40;

/// A document, or a part of one: of JSON, or of YAML, which holds no more than that.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A text, a number or a word, as it is shown.
    Scalar(String),
    Object(Vec<(String, Value)>),
    Array(Vec<Value>),
}

/// Reads the value that comes next.
pub fn read(cursor: &mut Cursor) -> Result<Value, Error> {
    value(cursor, 0)
}

fn value(cursor: &mut Cursor, depth: usize) -> Result<Value, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::TooLarge);
    }
    match cursor.peek() {
        Some('{') => {
            let members = members(cursor, '}', |cursor| {
                let name = string(cursor)?;
                skip(cursor);
                if !cursor.eat(":") {
                    return Err(cursor.unexpected());
                }
                skip(cursor);
                Ok((name, value(cursor, depth + 1)?))
            });
            return members.map(Value::Object);
        }
        Some('[') => {
            return members(cursor, ']', |cursor| value(cursor, depth + 1)).map(Value::Array);
        }
        Some('"') => return string(cursor).map(Value::Scalar),
        _ => {}
    }
    let here = cursor.clone();
    let word = cursor.take_while(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let is_number =
        word.starts_with(|c: char| c.is_ascii_digit() || c == '-') && word.parse::<f64>().is_ok();
    if !is_number && !["true", "false", "null"].contains(&word) {
        return Err(here.unexpected());
    }
    Ok(Value::Scalar(word.to_string()))
}

/// What an object or an array holds, from what opens it up to its `close`.
fn members<T>(
    cursor: &mut Cursor,
    close: char,
    mut member: impl FnMut(&mut Cursor) -> Result<T, Error>,
) -> Result<Vec<T>, Error> {
    let close = close.encode_utf8(&mut [0; 4]).to_string();
    let mut members = Vec::new();
    cursor.take(1);
    skip(cursor);
    if cursor.eat(&close) {
        return Ok(members);
    }
    loop {
        skip(cursor);
        members.push(member(cursor)?);
        skip(cursor);
        if cursor.eat(&close) {
            return Ok(members);
        }
        if !cursor.eat(",") {
            return Err(cursor.unexpected());
        }
    }
}

fn skip(cursor: &mut Cursor) {
    cursor.take_while(char::is_whitespace);
}

fn string(cursor: &mut Cursor) -> Result<String, Error> {
    let here = cursor.clone();
    if !cursor.eat("\"") {
        return Err(here.unexpected());
    }
    let mut is_escaped = false;
    let text = cursor.take_while(|c| {
        let is_end = !is_escaped && c == '"';
        is_escaped = !is_escaped && c == '\\';
        !is_end
    });
    if !cursor.eat("\"") {
        return Err(here.error("a text is not closed"));
    }
    Ok(unescaped(text))
}

/// `text` with the characters its `\n` and `\u0041` stand for; all kinds of space are one.
pub fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    let hex = |chars: &mut std::str::Chars| {
        let digits = chars.as_str().get(..4)?;
        let code = u16::from_str_radix(digits, 16).ok()?;
        *chars = chars.as_str()[4..].chars();
        Some(code)
    };
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let mut codes: Vec<u16> = hex(&mut chars).into_iter().collect();
                // what is not among the first 65,536 is written as two
                let mut ahead = chars.clone();
                if codes
                    .first()
                    .is_some_and(|code| (0xd800..0xdc00).contains(code))
                    && (ahead.next(), ahead.next()) == (Some('\\'), Some('u'))
                    && let Some(second) = hex(&mut ahead)
                    && (0xdc00..0xe000).contains(&second)
                {
                    codes.push(second);
                    chars = ahead;
                }
                let read = char::decode_utf16(codes).next().and_then(Result::ok);
                out.push(read.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some('n' | 'r' | 't' | 'b' | 'f') => out.push(' '),
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}
