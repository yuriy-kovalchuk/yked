//! Reading the statements before a document, and then the document.

use super::{View, path, yaml};
use crate::mermaid::Error;
use crate::mermaid::chart::table::Table;
use crate::mermaid::chart::{Chart, Direction};
use crate::mermaid::json;
use crate::mermaid::source::{Cursor, Source, settings};
use crate::mermaid::svg::Style;

pub fn read_json(source: &Source) -> Result<Chart<Table>, Error> {
    let mut cursor = source.cursor();
    let mut view = View::new(source);
    while view.reads_statement(&mut cursor)? {}
    cursor.take_while(char::is_whitespace);
    let value = json::read(&mut cursor)?;
    // what it says of looks can also follow it
    while view.reads_statement(&mut cursor)? {}
    cursor.skip_to_statement();
    if !cursor.is_done() {
        return Err(cursor.unexpected());
    }
    view.chart(&value)
}

pub fn read_yaml(source: &Source) -> Result<Chart<Table>, Error> {
    let mut cursor = source.cursor();
    let mut view = View::new(source);
    while view.reads_statement(&mut cursor)? {}
    let value = yaml::read(cursor.rest(), cursor.line_number())?;
    view.chart(&value)
}

impl View {
    fn new(source: &Source) -> Self {
        let kind = source.kind.trim_end_matches("-beta");
        let depth = source.config.number(&format!("{kind}.collapseDepth"));
        Self {
            depth: depth
                .filter(|&depth| depth >= 0.0)
                .map(|depth| depth as usize),
            ..Self::default()
        }
    }

    /// Reads a statement, if one comes next; otherwise `cursor` stays, with the spaces before the
    /// document, which count in YAML.
    fn reads_statement(&mut self, cursor: &mut Cursor) -> Result<bool, Error> {
        let mut ahead = cursor.clone();
        ahead.skip_to_statement();
        if ahead.skips_description() {
            *cursor = ahead;
            return Ok(true);
        }
        let start = ahead.clone();
        let word = ahead.take_while(|c| !c.is_whitespace());
        ahead.skip_spaces();
        match word {
            "direction" => {
                let Some(direction) = Direction::named(ahead.directive()) else {
                    return Ok(false);
                };
                self.direction = direction;
            }
            "classDef" => self.styles.define(ahead.directive()),
            "class" | "style" => {
                let paths = paths(&mut ahead).ok_or_else(|| ahead.unexpected())?;
                let rest = ahead.directive();
                if rest.starts_with(':') {
                    // a key of the document, as in `style guide: draft`
                    return Ok(false);
                }
                for path in paths {
                    if word == "class" {
                        self.styles.give(&path, rest);
                    } else {
                        self.styles.dress(&path, Style::read(rest));
                    }
                }
            }
            _ => {
                ahead = start;
                let Some(path) = path::read(&mut ahead) else {
                    return Ok(false);
                };
                if !ahead.eat("@{") {
                    return Ok(false);
                }
                let text = ahead.until_outside_quotes('}');
                let text = text.ok_or_else(|| ahead.error("'@{' has no '}'"))?;
                for (name, value) in settings(text) {
                    match (&*name, &*value) {
                        ("view", "collapsed") => drop(self.folds.insert(path.clone(), true)),
                        ("view", "expanded") => drop(self.folds.insert(path.clone(), false)),
                        _ => {}
                    }
                }
            }
        }
        *cursor = ahead;
        Ok(true)
    }
}

/// `retry,regions[0]`
fn paths(cursor: &mut Cursor) -> Option<Vec<String>> {
    let mut paths = vec![path::read(cursor)?];
    while cursor.eat(",") {
        cursor.skip_spaces();
        paths.push(path::read(cursor)?);
    }
    Some(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statements_stand_before_and_after_a_document() {
        let text = "json\ndirection LR\nclassDef hot fill:red\n[\"a b\"]@{ view: collapsed }\n\
                    {\"a b\": {\"x\": 1}, \"c\": [1, {\"d\": 2}], \"e\": {}}\nclass c[1],$ hot\n\
                    style c fill:blue";
        let chart = read_json(&Source::read(text)).unwrap();
        assert_eq!(chart.direction, Direction::Right);
        // the whole, `c`, and the object in it
        assert_eq!((chart.nodes.len(), chart.links.len()), (3, 2));
        let fills: Vec<String> = chart.nodes.iter().map(|card| format!("{card:?}")).collect();
        for (card, color) in fills.iter().zip(["red", "blue", "red"]) {
            assert!(card.contains(&format!("fill: Some(\"{color}\")")), "{card}");
        }
        for wrong in ["{", "{} x", "style 1", "a@{"] {
            assert!(
                read_json(&Source::read(&format!("json\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_name_that_is_a_statements_is_read_in_yaml() {
        let chart = read_yaml(&Source::read(
            "yaml\nstyle a fill:red\n\n  class: x\n  a:\n    b: 1",
        ))
        .unwrap();
        assert_eq!(chart.nodes.len(), 2);
    }

    #[test]
    fn deep_parts_are_folded_when_asked() {
        let text = "---\nconfig:\n  json:\n    collapseDepth: 1\n---\njson\n\
                    b@{ view: expanded }\n{\"a\": {\"b\": {\"c\": 1}}}";
        assert_eq!(read_json(&Source::read(text)).unwrap().nodes.len(), 2);
        let text = text.replace("\nb@", "\na.b@");
        assert_eq!(read_json(&Source::read(&text)).unwrap().nodes.len(), 3);
    }
}
