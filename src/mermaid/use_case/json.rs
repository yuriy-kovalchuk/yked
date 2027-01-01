//! Reading a JSON object as the rows of a table: every value with the way to it, `a.b[0]`.

use crate::mermaid::Error;
use crate::mermaid::source::Cursor;

const MAX_DEPTH: usize = 40;
/// The length of all ways together: each repeats the names it goes through.
const MAX_LENGTH: usize = 200_000;

/// Reads the object that comes next.
pub fn rows(cursor: &mut Cursor) -> Result<Vec<(String, String)>, Error> {
    let mut reader = Reader {
        rows: Vec::new(),
        length: 0,
    };
    if cursor.peek() != Some('{') {
        return Err(cursor.error("the data is an object in '{' and '}'"));
    }
    reader.value(cursor, String::new(), 0)?;
    Ok(reader.rows)
}

struct Reader {
    rows: Vec<(String, String)>,
    length: usize,
}

impl Reader {
    fn row(&mut self, path: String, value: &str) -> Result<(), Error> {
        self.length += path.len() + value.len();
        if self.length > MAX_LENGTH {
            return Err(Error::TooLarge);
        }
        self.rows.push((path, value.to_string()));
        Ok(())
    }

    fn value(&mut self, cursor: &mut Cursor, path: String, depth: usize) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        if cursor.eat("{") {
            return self.members(cursor, path, depth, '}');
        }
        if cursor.eat("[") {
            return self.members(cursor, path, depth, ']');
        }
        if cursor.peek() == Some('"') {
            let text = string(cursor)?;
            return self.row(path, &text);
        }
        let here = cursor.clone();
        let word = cursor.take_while(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        let is_number = word.starts_with(|c: char| c.is_ascii_digit() || c == '-')
            && word.parse::<f64>().is_ok();
        if !is_number && !["true", "false", "null"].contains(&word) {
            return Err(here.unexpected());
        }
        self.row(path, word)
    }

    /// What an object or an array holds, after what opens it.
    fn members(
        &mut self,
        cursor: &mut Cursor,
        path: String,
        depth: usize,
        close: char,
    ) -> Result<(), Error> {
        let close = close.encode_utf8(&mut [0; 4]).to_string();
        let is_object = close == "}";
        skip(cursor);
        if cursor.eat(&close) {
            return self.row(path, if is_object { "{}" } else { "[]" });
        }
        for index in 0.. {
            skip(cursor);
            let inner = if is_object {
                let name = string(cursor)?;
                skip(cursor);
                if !cursor.eat(":") {
                    return Err(cursor.unexpected());
                }
                skip(cursor);
                if path.is_empty() {
                    name
                } else {
                    format!("{path}.{name}")
                }
            } else {
                format!("{path}[{index}]")
            };
            self.value(cursor, inner, depth + 1)?;
            skip(cursor);
            if cursor.eat(&close) {
                break;
            }
            if !cursor.eat(",") {
                return Err(cursor.unexpected());
            }
        }
        Ok(())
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
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let code = chars.by_ref().take(4).collect::<String>();
                let code = u32::from_str_radix(&code, 16).ok().and_then(char::from_u32);
                out.push(code.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some('n' | 'r' | 't' | 'b' | 'f') => out.push(' '),
            Some(c) => out.push(c),
            None => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::source::Source;

    fn read(text: &str) -> Result<Vec<(String, String)>, Error> {
        let source = Source::read(&format!("x {text}"));
        let mut cursor = source.cursor();
        cursor.skip_spaces();
        rows(&mut cursor)
    }

    #[test]
    fn every_value_has_the_way_to_it() {
        let text = r#"{"2": "b\"\u0041", "a": {"c": [1.5, {"d": null}, []]}, "e": {}}"#;
        let expected = [
            ("2", "b\"A"),
            ("a.c[0]", "1.5"),
            ("a.c[1].d", "null"),
            ("a.c[2]", "[]"),
            ("e", "{}"),
        ];
        let expected = expected.map(|(path, value)| (path.to_string(), value.to_string()));
        assert_eq!(read(text).unwrap(), expected);
        for wrong in [
            "[1]",
            "{a: 1}",
            r#"{"a": x}"#,
            r#"{"a": 1"#,
            r#"{"a" 1}"#,
            r#"{"a": 1,}"#,
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert!(read(&format!("{{\"a\": {}", "[".repeat(50))).is_err());
    }
}
