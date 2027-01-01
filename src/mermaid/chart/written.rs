//! Boxes and links as flowcharts write them, which other charts do too: `(text)` and `-- text -->`.

use super::Line;
use crate::mermaid::Error;
use crate::mermaid::source::{Cursor, unquoted};
use crate::mermaid::svg::Head;

/// What opens and closes each shape a node's text is written in; of those that start alike the
/// longer first.
const BRACKETS: [(&str, &str, &str); 16] = [
    ("(((", ")))", "dbl-circ"),
    ("((", "))", "circle"),
    ("([", "])", "stadium"),
    ("(-", "-)", "ellipse"),
    ("[(", ")]", "cyl"),
    ("[[", "]]", "subproc"),
    ("[/", "/]", "lean-r"),
    ("[/", "\\]", "trap-b"),
    ("[\\", "\\]", "lean-l"),
    ("[\\", "/]", "trap-t"),
    ("{{", "}}", "hex"),
    (">", "]", "odd"),
    ("(", ")", "rounded"),
    ("[", "]", "rect"),
    ("{", "}", "diam"),
    ("[|", "|]", "rect"),
];

/// A link as it is written.
#[derive(Debug, Clone, Default)]
pub struct Arrow {
    pub line: Line,
    pub start: Head,
    pub end: Head,
    pub length: usize,
    pub text: String,
}

/// The text in brackets after a node's name, and the shape they stand for.
pub fn bracketed(cursor: &mut Cursor) -> Option<(String, &'static str)> {
    // of the shapes that open alike, the one that closes first
    let mut found: Option<(Cursor, &str, &str, &str)> = None;
    for (open, close, shape) in BRACKETS {
        if found.as_ref().is_some_and(|&(.., opened)| opened != open) {
            break;
        }
        let mut ahead = cursor.clone();
        if !ahead.eat(open) {
            continue;
        }
        ahead.take_while(char::is_whitespace);
        let text = if ahead.eat("\"") {
            let text = ahead.until("\"");
            ahead.take_while(char::is_whitespace);
            text.filter(|_| ahead.eat(close))
        } else {
            ahead.until(close).filter(|text| !text.contains('\n'))
        };
        let is_first = |found: &(Cursor, _, _, _)| ahead.rest().len() > found.0.rest().len();
        if let Some(text) = text
            && found.as_ref().is_none_or(is_first)
        {
            found = Some((ahead, text, shape, open));
        }
    }
    let (ahead, text, shape, _) = found?;
    *cursor = ahead;
    Some((text.to_string(), shape))
}

/// The link that comes next; `None` when nothing that looks like one does.
pub fn arrow(cursor: &mut Cursor) -> Result<Option<Arrow>, Error> {
    let mut ahead = cursor.clone();
    let start = match ahead.peek() {
        Some('<') => Head::Arrow,
        Some('x') => Head::Cross,
        Some('o') => Head::Circle,
        _ => Head::None,
    };
    if start != Head::None {
        ahead.take_while(one());
    }
    let Some(mut arrow) = body(&mut ahead) else {
        return Ok(None);
    };
    if arrow.length == 0 {
        // opened, with its text before it is closed: `-- text -->`
        arrow = around_text(cursor, &mut ahead, arrow.line)?;
    }
    arrow.start = start;
    *cursor = ahead;
    let before = cursor.clone();
    cursor.skip_spaces();
    if cursor.eat("|") {
        let Some(text) = cursor.until_outside_quotes('|') else {
            return Err(cursor.error("the link's text has no closing '|'"));
        };
        arrow.text = unquoted(text.trim()).to_string();
    } else {
        *cursor = before;
    }
    Ok(Some(arrow))
}

/// A link that is open at `here`, with its text up to where it is closed.
fn around_text(here: &Cursor, ahead: &mut Cursor, line: Line) -> Result<Arrow, Error> {
    let closing = match line {
        Line::Thick => "==",
        Line::Dotted => ".-",
        _ => "--",
    };
    ahead.take_while(char::is_whitespace);
    let quoted = ahead.eat("\"").then(|| ahead.until("\"")).flatten();
    let mut text = quoted.unwrap_or_default().to_string();
    let start = ahead.clone();
    while !ahead.is_done() && !ahead.rest().starts_with('\n') {
        if ahead.rest().starts_with(closing) {
            let mut end = ahead.clone();
            let read = body(&mut end).filter(|arrow| arrow.length > 0);
            if let Some(arrow) = read.filter(|arrow| arrow.line == line) {
                let length = start.rest().len() - ahead.rest().len();
                let read = &start.rest()[..length];
                // a longer dotted link's other dots
                let words = if line == Line::Dotted {
                    read.trim_end_matches('.')
                } else {
                    read
                };
                text.push_str(words.trim());
                *ahead = end;
                return Ok(Arrow {
                    text,
                    length: arrow.length + read.len() - words.len(),
                    ..arrow
                });
            }
        }
        ahead.take_while(one());
    }
    Err(here.error("a link is not finished"))
}

/// Takes one char.
fn one() -> impl FnMut(char) -> bool {
    let mut is_first = true;
    move |_| std::mem::replace(&mut is_first, false)
}

/// A link's line and the head at its end. Its length is 0 when it only opens one with text.
fn body(cursor: &mut Cursor) -> Option<Arrow> {
    let count = |cursor: &mut Cursor, wanted: char| cursor.take_while(|c| c == wanted).len();
    let tildes = count(cursor, '~');
    if tildes >= 3 {
        return Some(Arrow {
            line: Line::Hidden,
            length: tildes - 2,
            ..Arrow::default()
        });
    }
    let (line, strokes) = if cursor.rest().starts_with("==") {
        (Line::Thick, count(cursor, '='))
    } else if cursor.rest().starts_with("--") {
        (Line::Solid, count(cursor, '-'))
    } else if cursor.rest().starts_with("-.") || cursor.rest().starts_with('.') {
        cursor.eat("-");
        let dots = count(cursor, '.');
        // one more than the dots, as the others have one more stroke than their length
        (Line::Dotted, if cursor.eat("-") { dots + 2 } else { 0 })
    } else {
        return None;
    };
    let end = match cursor.peek() {
        _ if strokes == 0 => Head::None,
        Some('>') => Head::Arrow,
        Some('x') => Head::Cross,
        Some('o') => Head::Circle,
        _ => Head::None,
    };
    let length = match (line, end) {
        (Line::Dotted, _) => strokes.saturating_sub(2),
        (_, Head::None) => strokes - 2,
        _ => strokes - 1,
    };
    if end != Head::None {
        cursor.take_while(one());
    }
    Some(Arrow {
        line,
        end,
        length,
        ..Arrow::default()
    })
}
