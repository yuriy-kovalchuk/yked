//! A JSON object as the rows of a table: every value with the way to it, `a.b[0]`.

use crate::mermaid::Error;
use crate::mermaid::json::{self, Value};
use crate::mermaid::source::Cursor;

/// The length of all ways together: each repeats the names it goes through.
const MAX_LENGTH: usize = 200_000;

/// Reads the object that comes next.
pub fn rows(cursor: &mut Cursor) -> Result<Vec<(String, String)>, Error> {
    if cursor.peek() != Some('{') {
        return Err(cursor.error("the data is an object in '{' and '}'"));
    }
    let object = json::read(cursor)?;
    let mut rows = Rows::default();
    rows.add(String::new(), &object)?;
    Ok(rows.rows)
}

#[derive(Default)]
struct Rows {
    rows: Vec<(String, String)>,
    length: usize,
}

impl Rows {
    fn add(&mut self, path: String, value: &Value) -> Result<(), Error> {
        let text = match value {
            Value::Object(members) if !members.is_empty() => {
                return members.iter().try_for_each(|(name, value)| {
                    let inner = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}.{name}")
                    };
                    self.add(inner, value)
                });
            }
            Value::Array(values) if !values.is_empty() => {
                let mut values = values.iter().enumerate();
                return values
                    .try_for_each(|(index, value)| self.add(format!("{path}[{index}]"), value));
            }
            Value::Object(_) => "{}",
            Value::Array(_) => "[]",
            Value::Scalar(text) => text,
        };
        self.length += path.len() + text.len();
        if self.length > MAX_LENGTH {
            return Err(Error::TooLarge);
        }
        self.rows.push((path, text.to_string()));
        Ok(())
    }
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
