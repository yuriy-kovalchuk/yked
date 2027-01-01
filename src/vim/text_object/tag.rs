//! `it at`: an XML/HTML element, from its opening tag to its matching closing tag.

use crate::text::{Buffer, Position};
use crate::vim::Range;

/// One element, as char indices into the buffer text.
#[derive(Debug, Clone, Copy)]
struct Element {
    open_start: usize,
    open_end: usize,
    close_start: usize,
    close_end: usize,
}

/// The `count`th element around the cursor (counting outward), or else the next one.
pub fn range(buffer: &Buffer, cursor: Position, around: bool, count: usize) -> Option<Range> {
    let at = buffer.char_index(cursor);
    let mut elements = elements(&buffer.text());
    elements.sort_by_key(|element| element.close_end - element.open_start);
    let element = elements
        .iter()
        .filter(|element| element.open_start <= at && at < element.close_end)
        .nth(count - 1)
        .or_else(|| {
            elements
                .iter()
                .filter(|element| element.open_start > at)
                .min_by_key(|element| element.open_start)
        })?;
    let (start, end) = if around {
        (element.open_start, element.close_end)
    } else {
        (element.open_end, element.close_start)
    };
    Some(Range::Chars {
        start: buffer.position_of(start),
        end: buffer.position_of(end),
    })
}

/// Every element whose opening and closing tags pair up by name.
fn elements(text: &str) -> Vec<Element> {
    let chars: Vec<char> = text.chars().collect();
    let mut open_tags: Vec<(String, usize, usize)> = Vec::new();
    let mut elements = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let Some(tag) = tag_at(&chars, i) else {
            i += 1;
            continue;
        };
        if tag.is_closing {
            if let Some(index) = open_tags.iter().rposition(|(name, _, _)| *name == tag.name) {
                let (_, open_start, open_end) = open_tags[index];
                open_tags.truncate(index);
                elements.push(Element {
                    open_start,
                    open_end,
                    close_start: i,
                    close_end: tag.end,
                });
            }
        } else if !tag.is_self_closing {
            open_tags.push((tag.name, i, tag.end));
        }
        i = tag.end;
    }
    elements
}

struct Tag {
    name: String,
    is_closing: bool,
    is_self_closing: bool,
    /// Index just past the `>`.
    end: usize,
}

fn tag_at(chars: &[char], start: usize) -> Option<Tag> {
    if chars.get(start) != Some(&'<') {
        return None;
    }
    let is_closing = chars.get(start + 1) == Some(&'/');
    let name_start = start + 1 + usize::from(is_closing);
    let name: String = chars[name_start..]
        .iter()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        .collect();
    if name.is_empty() {
        return None;
    }
    let close = name_start + tag_length(&chars[name_start..])?;
    Some(Tag {
        name,
        is_closing,
        is_self_closing: chars[close - 1] == '/',
        end: close + 1,
    })
}

/// Where the `>` ending a tag is in the `chars` after its `<`: not one in a quoted attribute.
/// None when another tag begins first.
fn tag_length(chars: &[char]) -> Option<usize> {
    let mut quote = None;
    let mut before = ' ';
    for (index, &c) in chars.iter().enumerate() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') if before == '=' => quote = Some(c),
            (None, '>') => return Some(index),
            (None, '<') => return None,
            _ => {}
        }
        if !c.is_whitespace() {
            before = c;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;

    #[test]
    fn a_bracket_in_a_quoted_attribute_does_not_end_the_tag() {
        assert_normal(&[("<a t=\"x > y\">o|ne</a>", "dit", "<a t=\"x > y\">|</a>")]);
    }
}
