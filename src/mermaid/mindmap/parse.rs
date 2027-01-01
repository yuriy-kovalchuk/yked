//! Reading a mindmap's text: what a node is in, its indentation tells.

use super::{Mindmap, Node};
use crate::mermaid::Error;
use crate::mermaid::chart::grid::{Grid, Place};
use crate::mermaid::chart::shape::Shape;
use crate::mermaid::chart::{MAX_NODES, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::nesting::Nesting;
use crate::mermaid::source::{Cursor, Source, unquoted};

pub fn read(source: &Source) -> Result<Mindmap, Error> {
    let mut cursor = source.cursor();
    let mut map = Mindmap {
        nodes: Vec::new(),
        colors_by_depth: source.config.get("mindmap.colorBy") == Some("depth"),
        grid: Grid::read(&source.config)?,
    };
    let mut nesting = Nesting::default();
    let mut branches = 0;
    while !cursor.is_done() {
        let indent = cursor.take_while(|c| matches!(c, ' ' | '\t' | '\r')).len();
        // icons are in fonts, and classes in style sheets, that a picture does not have
        if matches!(cursor.peek(), None | Some('\n')) || cursor.rest().starts_with("::") {
            cursor.line();
            cursor.eat("\n");
            continue;
        }
        let parent = nesting.place(indent, map.nodes.len());
        if parent.is_none() && !map.nodes.is_empty() {
            return Err(cursor.error("there can be only one root"));
        }
        let depth = nesting.depth();
        if depth == 1 {
            branches += 1;
        }
        let (id, text, shape) = node(&mut cursor)?;
        if let Some(grid) = &mut map.grid {
            grid.place(Target::Node(map.nodes.len()), id, Place::default());
        }
        map.nodes.push(Node {
            label: Label::new(text, WRAP_WIDTH),
            shape: Shape::named(shape).expect("a shape there is"),
            parent,
            depth,
            branch: if depth == 0 { 0 } else { branches - 1 },
        });
    }
    if map.grid.is_some() && map.nodes.len() > MAX_NODES {
        return Err(Error::TooLarge);
    }
    if map.nodes.is_empty() {
        return Err(cursor.error("a mindmap needs a root"));
    }
    Ok(map)
}

/// A node's name, its text and its shape's name: `id[text]`, or a text alone, which is also its
/// name.
fn node<'a>(cursor: &mut Cursor<'a>) -> Result<(&'a str, &'a str, &'static str), Error> {
    const BRACKETS: [(&str, &str, &str); 6] = [
        ("((", "))", "circle"),
        ("))", "((", "bang"),
        ("{{", "}}", "hex"),
        ("(", ")", "rounded"),
        (")", "(", "cloud"),
        ("[", "]", "rect"),
    ];
    let line = cursor.rest().lines().next().unwrap_or_default();
    let start = line.char_indices().find_map(|(at, _)| {
        let mut brackets = BRACKETS.iter();
        let found = brackets.find(|(open, ..)| line[at..].starts_with(open))?;
        Some((at, found))
    });
    let Some((at, &(open, close, shape))) = start else {
        let text = cursor.line();
        return Ok((text, text, "rounded"));
    };
    let id = cursor.take(at).trim();
    cursor.take(open.len());
    let here = cursor.clone();
    let text = if cursor.peek() == Some('"') {
        // it can go on over more lines
        let text = cursor.quoted();
        cursor.skip_spaces();
        text.filter(|_| cursor.eat(close))
    } else {
        let end = line[at + open.len()..].find(close);
        end.map(|end| {
            cursor
                .take(end + close.len())
                .strip_suffix(close)
                .unwrap_or_default()
        })
    };
    let text = text.ok_or_else(|| here.error(format!("'{open}' is not closed")))?;
    cursor.skip_spaces();
    if !matches!(cursor.peek(), None | Some('\n')) {
        return Err(cursor.unexpected());
    }
    Ok((id, unquoted(text.trim()), shape))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(text: &str) -> Vec<(String, String, Option<usize>)> {
        let map = read(&Source::read(text)).unwrap();
        map.nodes
            .iter()
            .map(|node| {
                let words = node.label.lines.iter().flatten().map(|run| &*run.text);
                let words = words.collect::<Vec<_>>().join("|");
                (words, format!("{:?}", node.shape), node.parent)
            })
            .collect()
    }

    #[test]
    fn indentation_makes_the_tree() {
        // C is deeper than A and not as deep as B: it is beside B
        let read = tree("mindmap\nRoot\n    A\n        B\n      C\n    D");
        let parents: Vec<_> = read
            .iter()
            .map(|(name, _, parent)| (&**name, *parent))
            .collect();
        assert_eq!(
            parents,
            [
                ("Root", None),
                ("A", Some(0)),
                ("B", Some(1)),
                ("C", Some(1)),
                ("D", Some(0))
            ]
        );
    }

    #[test]
    fn brackets_give_a_node_its_shape() {
        let cases = [
            ("id[x y]", "rect"),
            ("id(x y)", "rounded"),
            ("id((x y))", "circle"),
            ("id))x y((", "bang"),
            ("id)x y(", "cloud"),
            ("id{{x y}}", "hex"),
            ("id[\"x y\"]", "rect"),
            ("x y", "rounded"),
            ("((x y))", "circle"),
        ];
        for (text, shape) in cases {
            let read = tree(&format!("mindmap\n  {text}\n  ::icon(fa fa-book)"));
            assert_eq!(
                read,
                [("x y".to_string(), shape.to_string(), None)],
                "{text}"
            );
        }
        let read = tree("mindmap\n a[\"`one\ntwo`\"]\n  b");
        assert_eq!((&*read[0].0, &*read[1].0), ("one|two", "b"));
    }

    #[test]
    fn what_is_wrong_is_said_on_its_line() {
        for (text, wrong) in [("mindmap\na\nb", 3), ("mindmap\n a\n  b[x", 3)] {
            let error = read(&Source::read(text)).unwrap_err();
            assert!(
                matches!(error, Error::Invalid { line, .. } if line == wrong),
                "{error:?}"
            );
        }
    }
}
