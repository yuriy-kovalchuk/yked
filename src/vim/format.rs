//! `=` (indent lines again) and `gq` / `gw` (wrap lines to the text width), on plain lines of
//! text. Neovim leaves both to a language's indent and format rules; without those, yked
//! follows brackets: a line opening one more `(` `[` `{` than it closes indents the next line
//! a level, a line starting with a closing one goes a level back.

use super::indent::{SHIFT_WIDTH, width};

/// The width `gq` wraps at: vim's when 'textwidth' isn't set.
pub const TEXT_WIDTH: usize = 79;

/// `lines` indented again, each from the line before it; `above` is the last non-blank line
/// above them, if any. `colon_opens`: a line ending in `:` opens a block too (Python, YAML).
/// Brackets after the `comment` leader (`//`, `#`) don't count.
pub fn reindent(
    above: Option<&str>,
    lines: &[String],
    colon_opens: bool,
    comment: &str,
) -> Vec<String> {
    let mut previous = above.map(str::to_string);
    lines
        .iter()
        .map(|line| {
            let body = line.trim_start();
            if body.is_empty() {
                return String::new();
            }
            let mut indent = previous.as_deref().map_or(0, |previous| {
                let own = width(&previous[..previous.len() - previous.trim_start().len()]);
                let opened = opens(previous, colon_opens, comment);
                (own as isize + opened * SHIFT_WIDTH as isize).max(0) as usize
            });
            if body.starts_with([')', ']', '}']) {
                indent = indent.saturating_sub(SHIFT_WIDTH);
            }
            let indented = " ".repeat(indent) + body.trim_end();
            previous = Some(indented.clone());
            indented
        })
        .collect()
}

/// Whether `line` opens a block (1), closes one it didn't start with (-1), or neither (0).
/// Brackets inside `"strings"` and in a `comment` don't count.
fn opens(line: &str, colon_opens: bool, comment: &str) -> isize {
    let body = line.trim().trim_start_matches([')', ']', '}']);
    let mut depth = 0isize;
    let mut in_string = false;
    let mut escaped = false;
    for (at, c) in body.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            _ if in_string => {}
            _ if !comment.is_empty() && body[at..].starts_with(comment) => break,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    if depth == 0 && colon_opens && body.ends_with(':') {
        return 1;
    }
    depth.signum()
}

/// `lines` wrapped to `TEXT_WIDTH`, paragraph by paragraph (blank lines between them stay).
/// Each paragraph keeps its first line's indent; when every line starts with the comment
/// `leader` (`//`, `#`), the words are wrapped inside the comment.
pub fn wrap(lines: &[String], leader: &str) -> Vec<String> {
    let mut wrapped = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    for line in lines.iter().map(String::as_str).chain([""]) {
        if line.trim().is_empty() {
            wrapped.extend(wrap_paragraph(&paragraph, leader));
            paragraph.clear();
            wrapped.push(String::new());
        } else {
            paragraph.push(line);
        }
    }
    wrapped.pop();
    wrapped
}

fn wrap_paragraph(lines: &[&str], leader: &str) -> Vec<String> {
    let Some(first) = lines.first() else {
        return Vec::new();
    };
    let indent = &first[..first.len() - first.trim_start().len()];
    let is_comment = !leader.is_empty()
        && lines
            .iter()
            .all(|line| line.trim_start().starts_with(leader));
    let prefix = if is_comment {
        format!("{indent}{leader} ")
    } else {
        indent.to_string()
    };
    let words = lines.iter().flat_map(|line| {
        let body = line.trim_start();
        let body = if is_comment {
            &body[leader.len()..]
        } else {
            body
        };
        body.split_whitespace()
    });
    let mut wrapped: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in words {
        let fits = width(&prefix) + current.chars().count() + 1 + word.chars().count();
        if !current.is_empty() && fits > TEXT_WIDTH {
            wrapped.push(format!("{prefix}{current}"));
            current.clear();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    wrapped.push(format!("{prefix}{current}"));
    wrapped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn reindent_follows_brackets() {
        let code = "fn a() {\nif b {\nc(\nd,\n);\n} else {\ne\n}\n\n}";
        assert_eq!(
            reindent(None, &lines(code), false, "//").join("\n"),
            "fn a() {\n  if b {\n    c(\n      d,\n    );\n  } else {\n    e\n  }\n\n}"
        );
        assert_eq!(
            reindent(Some("  x = {"), &lines("      a: \"{\",\n  }"), false, "//"),
            ["    a: \"{\",", "  }"]
        );
        assert_eq!(
            reindent(None, &lines("if a:\nb\n# (\nc"), true, "#"),
            ["if a:", "  b", "  # (", "  c"]
        );
    }

    #[test]
    fn wrap_fills_lines_up_to_the_width() {
        let long = vec!["word"; 20].join(" ");
        let wrapped = wrap(&[format!("  {long}")], "");
        assert_eq!(wrapped.len(), 2);
        assert!(wrapped.iter().all(|line| line.len() <= TEXT_WIDTH));
        assert!(wrapped.iter().all(|line| line.starts_with("  word")));
        assert_eq!(wrap(&lines("a\nb\n\nc"), ""), ["a b", "", "c"]);
        assert_eq!(wrap(&lines("  // a\n  //   b"), "//"), ["  // a b"]);
        assert_eq!(wrap(&lines("// a\nb"), "//"), ["// a b"]);
    }
}
