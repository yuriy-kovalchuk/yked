//! Indentation, following LazyVim's settings: `expandtab`, `shiftwidth=2`, `tabstop=2`,
//! `shiftround`. One global setting for now; per-language settings can come with a config file.

/// Columns one indent level takes (`shiftwidth`).
pub const SHIFT_WIDTH: usize = 2;
/// Columns a tab char advances to the next multiple of (`tabstop`).
pub const TAB_STOP: usize = 2;

/// Spaces the Tab key inserts at char column `col`: up to the next tab stop.
pub fn tab_spaces(col: usize) -> String {
    " ".repeat(TAB_STOP - col % TAB_STOP)
}

/// Screen column of char column `col` in `line`, counting tabs to their stop.
pub fn display_col(line: impl Iterator<Item = char>, col: usize) -> usize {
    line.take(col).fold(0, advance)
}

/// The char column of `line` at screen column `width` (or the line's end if shorter).
pub fn col_at_display(line: impl Iterator<Item = char>, width: usize) -> usize {
    let mut shown = 0;
    let mut col = 0;
    for c in line {
        if shown >= width {
            break;
        }
        shown = advance(shown, c);
        col += 1;
    }
    col
}

/// The screen column after `c`, drawn at column `shown`.
pub fn advance(shown: usize, c: char) -> usize {
    match c {
        '\t' => shown + TAB_STOP - shown % TAB_STOP,
        _ => shown + 1,
    }
}

/// How many screen columns `indent` (a line's leading whitespace) takes.
pub fn width(indent: &str) -> usize {
    indent.chars().fold(0, advance)
}

/// `text` (whole lines) moved so its first line's indent becomes `target`, the others keeping
/// their indent relative to it, written with spaces; empty lines stay empty (`]p`).
pub fn reindented(text: &str, target: &str) -> String {
    let leading = |line: &str| line.len() - line.trim_start().len();
    let first = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .map_or(0, |line| width(&line[..leading(line)]));
    let target = width(target);
    text.split_inclusive('\n')
        .map(|line| {
            let body = line.trim_start_matches([' ', '\t']);
            if body.trim().is_empty() {
                return body.to_string();
            }
            let own = width(&line[..line.len() - body.len()]);
            " ".repeat((own + target).saturating_sub(first)) + body
        })
        .collect()
}

/// `indent` (a line's leading whitespace) moved one level in or out, rounded to a whole
/// level as with `shiftround`, and written with spaces as with `expandtab`.
pub fn shifted(indent: &str, outward: bool) -> String {
    let width = indent.chars().fold(0, advance);
    let levels = if outward {
        width.div_ceil(SHIFT_WIDTH).saturating_sub(1)
    } else {
        width / SHIFT_WIDTH + 1
    };
    " ".repeat(levels * SHIFT_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_convert_between_chars_and_screen() {
        assert_eq!(display_col("\tab".chars(), 1), 2);
        assert_eq!(col_at_display("  ab".chars(), 2), 2);
        assert_eq!(col_at_display("a".chars(), 5), 1);
    }

    #[test]
    fn reindented_lines_keep_their_relative_indent() {
        assert_eq!(reindented("a\n  b\n", "    "), "    a\n      b\n");
        assert_eq!(reindented("    a\n\n      b\n", "  "), "  a\n\n    b\n");
        assert_eq!(reindented("  a\n b\n", ""), "a\nb\n");
    }

    #[test]
    fn tab_fills_to_the_next_stop() {
        assert_eq!(tab_spaces(0), "  ");
        assert_eq!(tab_spaces(1), " ");
        assert_eq!(tab_spaces(4), "  ");
    }

    #[test]
    fn shifting_rounds_to_whole_levels() {
        assert_eq!(shifted("", false), "  ");
        assert_eq!(shifted("  ", false), "    ");
        assert_eq!(shifted("   ", false), "    ");
        assert_eq!(shifted("    ", true), "  ");
        assert_eq!(shifted("   ", true), "  ");
        assert_eq!(shifted(" ", true), "");
        assert_eq!(shifted("", true), "");
    }

    #[test]
    fn tabs_count_to_their_stop_and_become_spaces() {
        assert_eq!(shifted("\t", false), "    ");
        assert_eq!(shifted(" \t", true), "");
    }
}
