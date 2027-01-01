//! The way to a part of a document: `jobs.build.steps[0]["a key"]`, and nothing for all of it.

use crate::mermaid::json::{self, Value};
use crate::mermaid::source::Cursor;

/// The path of `key` in the object at `path`.
pub fn in_object(path: &str, key: &str) -> String {
    let is_plain =
        !key.is_empty() && !key.contains(|c: char| c.is_whitespace() || ".[],@\"".contains(c));
    match (is_plain, path) {
        (true, "") => key.to_string(),
        (true, _) => format!("{path}.{key}"),
        _ => {
            let key = key.replace('\\', "\\\\").replace('"', "\\\"");
            format!("{path}[\"{key}\"]")
        }
    }
}

/// The path of the item `at` in the list at `path`.
pub fn in_list(path: &str, at: usize) -> String {
    format!("{path}[{at}]")
}

/// Reads the path that comes next, whichever way it is written.
pub fn read(cursor: &mut Cursor) -> Option<String> {
    let mut path = String::new();
    let has_root = cursor.eat("$");
    if has_root {
        cursor.eat(".");
    }
    let mut is_named = has_root;
    loop {
        if cursor.eat("[") {
            if cursor.peek() == Some('"') {
                let Ok(Value::Scalar(key)) = json::read(cursor) else {
                    return None;
                };
                path = in_object(&path, &key);
            } else {
                let at = cursor.take_while(|c| c.is_ascii_digit());
                path = in_list(&path, at.parse().ok()?);
            }
            if !cursor.eat("]") {
                return None;
            }
            cursor.eat(".");
        } else {
            let key = cursor.take_while(|c| !c.is_whitespace() && !".[],@\"{}:".contains(c));
            if key.is_empty() {
                return is_named.then_some(path);
            }
            path = in_object(&path, key);
            cursor.eat(".");
        }
        is_named = true;
    }
}
