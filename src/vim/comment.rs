//! `gc`: Neovim's comment toggle (its runtime/lua/vim/_comment.lua), in a language's style.

/// `lines` commented out at their smallest indent, or back in when every non-blank one
/// already is. `style` is Neovim's 'commentstring': the text around `%s` (`// %s`,
/// `<!-- %s -->`).
pub fn toggle(lines: &[String], style: &str) -> Vec<String> {
    let (left, right) = style.split_once("%s").unwrap_or((style, ""));
    let non_blank = lines.iter().filter(|line| !is_blank(line));
    if non_blank
        .clone()
        .all(|line| is_commented(line, left, right))
    {
        return lines
            .iter()
            .map(|line| uncomment(line, left, right))
            .collect();
    }
    let indent = non_blank
        .map(|line| indent_of(line))
        .min_by_key(|indent| indent.chars().count())
        .unwrap_or_default();
    lines
        .iter()
        .map(|line| comment(line, indent, left, right))
        .collect()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn is_commented(line: &str, left: &str, right: &str) -> bool {
    let body = line.trim();
    body.strip_prefix(left.trim())
        .is_some_and(|rest| rest.ends_with(right.trim()))
}

/// A blank line gets just the comment marks, so no space is left trailing.
fn comment(line: &str, indent: &str, left: &str, right: &str) -> String {
    if is_blank(line) {
        return format!("{indent}{}{}", left.trim(), right.trim());
    }
    let text: String = line.chars().skip(indent.chars().count()).collect();
    format!("{indent}{left}{text}{right}")
}

/// The marks as written in the style first (`// `), then without their spaces (`//`).
fn uncomment(line: &str, left: &str, right: &str) -> String {
    let unwrapped = unwrap(line, left, right).or_else(|| unwrap(line, left.trim(), right.trim()));
    let Some((indent, text, trail)) = unwrapped else {
        return line.to_string();
    };
    if is_blank(text) {
        return text.to_string();
    }
    format!("{indent}{text}{trail}")
}

/// The indent, the text between the marks and the spacing after them.
fn unwrap<'a>(line: &'a str, left: &str, right: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let indent = indent_of(line);
    let rest = line[indent.len()..].strip_prefix(left)?;
    if right.is_empty() {
        return Some((indent, rest, ""));
    }
    let body = rest.trim_end();
    let text = body.strip_suffix(right)?;
    Some((indent, text, &rest[body.len()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toggled(lines: &[&str], style: &str) -> Vec<String> {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        toggle(&lines, style)
    }

    #[test]
    fn lines_are_commented_at_their_smallest_indent() {
        assert_eq!(
            toggled(&["  a", "    b", "", "  c"], "// %s"),
            ["  // a", "  //   b", "  //", "  // c"]
        );
    }

    #[test]
    fn lines_that_are_all_commented_come_back() {
        assert_eq!(
            toggled(&["  // a", "  //   b", "  //", "//c"], "// %s"),
            ["  a", "    b", "", "c"]
        );
    }

    #[test]
    fn one_uncommented_line_comments_them_all() {
        assert_eq!(toggled(&["# a", "b"], "# %s"), ["# # a", "# b"]);
    }

    #[test]
    fn a_style_with_an_end_wraps_each_line() {
        assert_eq!(toggled(&["<p>"], "<!-- %s -->"), ["<!-- <p> -->"]);
        assert_eq!(toggled(&["<!-- <p> -->  "], "<!-- %s -->"), ["<p>  "]);
        assert_eq!(toggled(&["/*x*/"], "/* %s */"), ["x"]);
    }

    #[test]
    fn blank_lines_alone_stay_as_they_are() {
        assert_eq!(toggled(&["", "  "], "// %s"), ["", "  "]);
    }
}
