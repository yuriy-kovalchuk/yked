//! Reading a Sankey diagram's text, which is a table: from, to, how much.

use std::collections::HashMap;

use super::{Alignment, Flow, Node, Paint, Sankey};
use crate::mermaid::Error;
use crate::mermaid::chart::{MAX_LINKS, MAX_NODES};
use crate::mermaid::palette::Palette;
use crate::mermaid::source::Source;
use crate::mermaid::svg::plain_color;

pub fn read(source: &Source) -> Result<Sankey, Error> {
    let option = |name: &str| source.config.get(&format!("sankey.{name}"));
    let number = |name: &str, default: f32| {
        let number = source.config.number(&format!("sankey.{name}"));
        number.unwrap_or(default).clamp(1.0, 200.0)
    };
    let around = |name| option(name).unwrap_or_default().to_string();
    let shows_values = source.config.is("sankey.showValues", true);
    let mut sankey = Sankey {
        nodes: Vec::new(),
        flows: Vec::new(),
        alignment: match option("nodeAlignment") {
            Some("left") => Alignment::Left,
            Some("right") => Alignment::Right,
            Some("center") => Alignment::Center,
            _ => Alignment::Justify,
        },
        node_width: number("nodeWidth", 10.0),
        node_gap: number("nodePadding", 12.0),
        value: shows_values.then(|| (around("prefix"), around("suffix"))),
        paint: match option("linkColor") {
            Some("source") => Paint::Source,
            Some("target") => Paint::Target,
            Some(color) => plain_color(color)
                .filter(|_| color != "gradient")
                .map_or(Paint::Gradient, Paint::Color),
            None => Paint::Gradient,
        },
        palette: Palette::read(&source.config),
    };
    let mut node_named: HashMap<String, usize> = HashMap::new();
    // what each node flows to
    let mut next: Vec<Vec<usize>> = Vec::new();
    let mut cursor = source.cursor();
    loop {
        cursor.take_while(char::is_whitespace);
        if cursor.is_done() {
            break;
        }
        let here = cursor.clone();
        // in quotes, a line can end
        let mut is_quoted = false;
        let cells = cells(cursor.take_while(|c| {
            is_quoted ^= c == '"';
            is_quoted || c != '\n'
        }));
        let [from, to, value] = &cells[..] else {
            return Err(here.error("a line has a source, a target and a value"));
        };
        let value: Option<f64> = value.parse().ok();
        let value = value.filter(|value| (0.0..=1e100).contains(value));
        let value = value.ok_or_else(|| here.error("a value is a number from 0 up"))?;
        let mut node = |name: &String| {
            *node_named.entry(name.clone()).or_insert_with(|| {
                let color = option(&format!("nodeColors.{name}")).and_then(plain_color);
                sankey.nodes.push(Node {
                    name: name.clone(),
                    color,
                });
                sankey.nodes.len() - 1
            })
        };
        let (from, to) = (node(from), node(to));
        sankey.flows.push(Flow { from, to, value });
        next.resize(sankey.nodes.len(), Vec::new());
        next[from].push(to);
        if leads(&next, to, from) {
            return Err(here.error("this goes back to where it came from"));
        }
        if sankey.nodes.len() > MAX_NODES || sankey.flows.len() > MAX_LINKS {
            return Err(Error::TooLarge);
        }
    }
    Ok(sankey)
}

/// Whether the flows lead from one node to the other, given what each flows to.
fn leads(next: &[Vec<usize>], from: usize, to: usize) -> bool {
    let mut is_seen = vec![false; next.len()];
    let mut left = vec![from];
    while let Some(node) = left.pop() {
        if node == to {
            return true;
        }
        if !std::mem::replace(&mut is_seen[node], true) {
            left.extend(&next[node]);
        }
    }
    false
}

/// The cells of a row of a table. In quotes, a comma is text and `""` a quote.
fn cells(line: &str) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut is_quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let cell = cells.last_mut().expect("there is always one");
        match c {
            '"' if is_quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' => is_quoted = !is_quoted,
            ',' if !is_quoted => cells.push(String::new()),
            c => cell.push(c),
        }
    }
    cells.iter().map(|cell| cell.trim().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flows_are_read_from_a_table() {
        let text = "---\nconfig:\n  sankey:\n    linkColor: '#aaa'\n    nodeColors:\n      \
                    A b: red\n---\nsankey\n\nA b,\"B, \"\"x\"\"\",1.5\n\nA b,C,2";
        let sankey = read(&Source::read(text)).unwrap();
        let names: Vec<_> = sankey.nodes.iter().map(|node| &*node.name).collect();
        assert_eq!(names, ["A b", "B, \"x\"", "C"]);
        assert_eq!(sankey.nodes[0].color.as_deref(), Some("red"));
        assert_eq!(sankey.paint, Paint::Color("#aaa".to_string()));
        let flow = Flow {
            from: 0,
            to: 2,
            value: 2.0,
        };
        assert_eq!(sankey.flows[1], flow);
    }

    #[test]
    fn what_is_wrong_is_said_on_its_line() {
        for wrong in ["a,b", "a,b,c", "a,b,-1", "b,a,1", "a,a,1"] {
            let text = format!("sankey\na,b,1\n{wrong}");
            let error = read(&Source::read(&text)).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 3, .. }), "{wrong}");
        }
    }

    #[test]
    fn a_name_can_go_over_lines() {
        let sankey = read(&Source::read("sankey\n\"North\nAmerica\",Europe,10\na,b,1")).unwrap();
        assert_eq!(sankey.nodes[0].name, "North\nAmerica");
        let error = read(&Source::read("sankey\n\"a\nb\",c,1\na,b")).unwrap_err();
        assert!(matches!(error, Error::Invalid { line: 4, .. }));
    }
}
