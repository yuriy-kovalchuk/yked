//! Reading a treemap's text: what a rectangle is in, its indentation tells.

use super::number::Format;
use super::{Node, Treemap};
use crate::mermaid::Error;
use crate::mermaid::chart::styles::Styles;
use crate::mermaid::nesting::Nesting;
use crate::mermaid::palette::Palette;
use crate::mermaid::source::{Cursor, Source, first_word, unquoted};
use crate::mermaid::svg::Style;

pub fn read(source: &Source) -> Result<Treemap, Error> {
    let config = &source.config;
    let format = Format::read(config.get("treemap.valueFormat").unwrap_or(","));
    let mut map = Treemap {
        title: None,
        nodes: Vec::new(),
        format: config.is("treemap.showValues", true).then_some(format),
        palette: Palette::read(config),
    };
    let mut styles = Styles::default();
    let mut nesting = Nesting::default();
    let mut cursor = source.cursor();
    while !cursor.is_done() {
        let indent = cursor.take_while(|c| matches!(c, ' ' | '\t' | '\r')).len();
        if cursor.eat("\n") {
            continue;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let line = cursor.line();
        match first_word(line) {
            ("title", title) => map.title = Some(title.to_string()),
            ("classDef", rest) => styles.define(rest.trim_end_matches(';')),
            _ => {
                let index = map.nodes.len();
                let (mut node, class) = node(line, &here)?;
                node.parent = nesting.place(indent, index);
                if let Some(parent) = node.parent {
                    map.nodes[parent].children.push(index);
                }
                styles.give(&index.to_string(), class);
                map.nodes.push(node);
            }
        }
    }
    for index in (0..map.nodes.len()).rev() {
        let children = map.nodes[index].children.iter();
        let sum: f64 = children.map(|&child| map.nodes[child].value).sum();
        let node = &mut map.nodes[index];
        if !node.children.is_empty() {
            (node.is_leaf, node.value) = (false, sum);
        }
        node.style = styles.of(&index.to_string());
    }
    Ok(map)
}

/// `"Name": 12:::class`, and the name of its class.
fn node<'a>(line: &'a str, here: &Cursor) -> Result<(Node, &'a str), Error> {
    let quote = line.chars().next().filter(|c| matches!(c, '"' | '\''));
    let end = quote
        .and_then(|quote| line[1..].find(quote))
        .map(|end| end + 2);
    // a name without quotes ends at its colon
    let end = end.or_else(|| line.find(':')).unwrap_or(line.len());
    let (name, rest) = line.split_at(end);
    let (value, class) = rest.split_once(":::").unwrap_or((rest, ""));
    let value = value.trim();
    let is_leaf = !value.is_empty();
    let value = match value.strip_prefix([':', ',']) {
        Some(value) => value.trim().replace(',', "").parse().ok(),
        None if is_leaf => None,
        None => Some(0.0),
    };
    let value = value.filter(|value: &f64| (0.0..=1e100).contains(value));
    let value = value.ok_or_else(|| here.error("a value is a number from 0 up"))?;
    let node = Node {
        name: unquoted(name.trim()).to_string(),
        value,
        is_leaf,
        parent: None,
        children: Vec::new(),
        style: Style::default(),
    };
    Ok((node, class.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_holds_others_has_their_values_together() {
        let text = "treemap\n\"All: of it\"\n  \"A\": 20:::hot\n  \"B\":::hot\n    \"C\": 1.5\n    \
                    \"D\": 2\nclassDef hot fill:#f96,stroke:#333;";
        let map = read(&Source::read(text)).unwrap();
        let nodes: Vec<_> = map
            .nodes
            .iter()
            .map(|n| (&*n.name, n.value, n.parent))
            .collect();
        let expected = [
            ("All: of it", 23.5, None),
            ("A", 20.0, Some(0)),
            ("B", 3.5, Some(0)),
            ("C", 1.5, Some(2)),
            ("D", 2.0, Some(2)),
        ];
        assert_eq!(nodes, expected);
        let fills: Vec<_> = map.nodes.iter().map(|n| n.style.fill.as_deref()).collect();
        assert_eq!(fills, [None, Some("#f96"), Some("#f96"), None, None]);
        let error = read(&Source::read("treemap\n\"A\": -1")).unwrap_err();
        assert!(matches!(error, Error::Invalid { line: 2, .. }), "{error:?}");
    }
}
