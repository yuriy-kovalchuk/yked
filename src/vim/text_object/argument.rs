//! `ia` / `aa`, LazyVim's mini.ai argument: one comma-separated part of what the brackets
//! around the cursor hold (a call's argument, a list's item). Commas inside nested brackets
//! and quotes don't count.

use super::Range;
use crate::text::{Buffer, Position};

const OPENERS: [char; 3] = ['(', '[', '{'];
const CLOSERS: [char; 3] = [')', ']', '}'];

/// The argument under the cursor in the `count`th brackets around it; `around` takes its
/// comma and the blanks after it too (before it, for the last one).
pub fn range(buffer: &Buffer, cursor: Position, around: bool, count: usize) -> Option<Range> {
    let chars: Vec<char> = buffer.text().chars().collect();
    let at = buffer.char_index(cursor).min(chars.len().saturating_sub(1));
    // on an opening bracket, its own contents
    let mut inside = if chars.get(at).is_some_and(|c| OPENERS.contains(c)) {
        at + 1
    } else {
        at
    };
    let mut open = 0;
    for _ in 0..count.max(1) {
        open = opener_before(&chars, inside)?;
        inside = open;
    }
    let parts = parts(&chars, open)?;
    let index = parts
        .iter()
        .position(|&(_, end)| at <= end)
        .unwrap_or(parts.len() - 1);
    let trimmed = |(start, end): (usize, usize)| {
        let start = (start..end).find(|&i| !chars[i].is_whitespace())?;
        let end = (start..end).rev().find(|&i| !chars[i].is_whitespace())? + 1;
        Some((start, end))
    };
    let (start, end) = trimmed(parts[index])?;
    let (start, end) = match (around, parts.get(index + 1), index.checked_sub(1)) {
        (false, _, _) => (start, end),
        // up to the next argument
        (true, Some(&next), _) => (start, trimmed(next).map_or(next.1, |(next, _)| next)),
        // the last one: from the end of the one before
        (true, None, Some(before)) => (trimmed(parts[before]).map_or(start, |(_, end)| end), end),
        (true, None, None) => (start, end),
    };
    Some(Range::Chars {
        start: buffer.position_of(start),
        end: buffer.position_of(end),
    })
}

/// Where the unclosed opening bracket before char `at` is.
fn opener_before(chars: &[char], at: usize) -> Option<usize> {
    let mut depth = 0;
    for index in (0..at).rev() {
        let c = chars[index];
        if CLOSERS.contains(&c) {
            depth += 1;
        } else if OPENERS.contains(&c) {
            if depth == 0 {
                return Some(index);
            }
            depth -= 1;
        }
    }
    None
}

/// The parts between the bracket at `open` and its closer, split at the commas of its own
/// level: each part's first char and the char after its last (its comma or the closer).
fn parts(chars: &[char], open: usize) -> Option<Vec<(usize, usize)>> {
    let (mut depth, mut quote, mut start) = (0, None, open + 1);
    let mut parts = Vec::new();
    let mut index = open + 1;
    while index < chars.len() {
        let c = chars[index];
        match quote {
            Some(_) if c == '\\' => index += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if matches!(c, '"' | '\'' | '`') => quote = Some(c),
            None if OPENERS.contains(&c) => depth += 1,
            None if CLOSERS.contains(&c) && depth == 0 => {
                parts.push((start, index));
                return Some(parts);
            }
            None if CLOSERS.contains(&c) => depth -= 1,
            None if c == ',' && depth == 0 => {
                parts.push((start, index));
                start = index + 1;
            }
            None => {}
        }
        index += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn arguments_are_the_parts_between_commas() {
        assert_normal(&[
            ("f(a, b|b, c)", "dia", "f(a, |, c)"),
            ("f(a, b|b, c)", "daa", "f(a, |c)"),
            // the last one takes the comma before it
            ("f(a, b, |c)", "daa", "f(a, b|)"),
            ("f(|a)", "daa", "f(|)"),
            // nested brackets and quotes keep their commas
            ("f(|g(1, 2), \"x, y\")", "dia", "f(|, \"x, y\")"),
            ("f(g(1, 2), \"x|, y\")", "dia", "f(g(1, 2), |)"),
            ("[1,\n  |2,\n  3]", "dia", "[1,\n  |,\n  3]"),
            // on the bracket: its first argument; a count goes out a level
            ("|(a, b)", "dia", "(|, b)"),
            ("f(a, g(|x, y))", "d2aa", "f(a|)"),
            ("no |brackets", "dia", "no |brackets"),
        ]);
    }
}
