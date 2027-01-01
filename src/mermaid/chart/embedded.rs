//! A diagram in a box of another one: `mermaid id["Title"] { ... }`.

use crate::mermaid::geometry::Size;
use crate::mermaid::source::{Cursor, Source};
use crate::mermaid::svg::{Colors, Rgb};
use crate::mermaid::{self, Diagram, Error};

use super::written::bracketed;

/// How many diagrams can be in each other.
const MAX_DEPTH: usize = 4;

pub struct Embedded {
    pub diagram: Box<dyn Diagram>,
    pub size: Size,
}

impl std::fmt::Debug for Embedded {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Embedded({:?})", self.size)
    }
}

/// What is written of a box with a diagram in it.
pub struct Written<'a> {
    pub id: &'a str,
    pub title: String,
    pub embedded: Embedded,
}

/// Reads such a box, if one comes next in `source`.
pub fn read<'a>(cursor: &mut Cursor<'a>, source: &Source) -> Result<Option<Written<'a>>, Error> {
    let mut ahead = cursor.clone();
    if ahead.keyword(&["mermaid"]).is_none() {
        return Ok(None);
    }
    let id = ahead.name();
    ahead.skip_spaces();
    let title = bracketed(&mut ahead).map(|(title, _)| title);
    ahead.skip_spaces();
    if id.is_empty() || !ahead.eat("{") {
        return Ok(None);
    }
    *cursor = ahead;
    let line = cursor.line_number();
    let text = body(cursor).ok_or_else(|| cursor.error(format!("'{id}' has no '}}'")))?;
    if source.depth == MAX_DEPTH {
        return Err(Error::TooLarge);
    }
    let mut inner = Source::read(text);
    inner.line += line - 1;
    inner.config.lines_before = line - 1;
    inner.now = source.now;
    inner.depth = source.depth + 1;
    let diagram = match mermaid::read(&inner) {
        Err(Error::Unsupported) => {
            let message = format!("there is no diagram called '{}'", inner.kind);
            return Err(inner.cursor().error(message));
        }
        diagram => diagram?,
    };
    // the colours make no difference to its size
    let plain = Rgb(0, 0, 0);
    let drawing = mermaid::drawn(
        &*diagram,
        &Colors {
            background: plain,
            text: plain,
            line: plain,
            node: plain,
            node_line: plain,
            group: plain,
            group_line: plain,
            note: plain,
            note_line: plain,
            series: [plain; 8],
        },
    )?;
    Ok(Some(Written {
        id,
        title: title.unwrap_or_default(),
        embedded: Embedded {
            size: Size::new(drawing.width, drawing.height),
            diagram,
        },
    }))
}

/// The lines up to the one that closes the box, moving past its `}`: the first that starts with
/// one, unless a line before it ended with a `{` of its own.
fn body<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    let mut depth = 0;
    let mut length = 0;
    for line in cursor.rest().split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('}') {
            if depth == 0 {
                let text = cursor.take(length);
                cursor.until("}");
                return Some(text);
            }
            depth -= 1;
        }
        if trimmed.ends_with('{') {
            depth += 1;
        }
        length += line.len();
    }
    None
}
