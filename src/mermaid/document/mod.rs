//! JSON and YAML documents: every object and every list is a card, and what is in it is joined
//! to it.

mod parse;
mod path;
mod yaml;

pub use parse::{read_json, read_yaml};

use std::collections::HashMap;

use super::Error;
use super::chart::styles::Styles;
use super::chart::table::{Section, Table};
use super::chart::{Chart, Direction, Link, MAX_NODES, Target};
use super::json::Value;
use super::label::Label;
use super::svg::{Head, Style};
use path::{in_list, in_object};

/// Longer texts are cut.
const WIDTH: f32 = 320.0;
const MAX_ROWS: usize = 3000;

/// What is said about a document before it: how it looks, and which parts are folded.
#[derive(Default)]
struct View {
    direction: Direction,
    styles: Styles,
    /// By path, whether it is folded.
    folds: HashMap<String, bool>,
    /// How deep a part can be before it is folded.
    depth: Option<usize>,
}

impl View {
    fn is_folded(&self, path: &str, depth: usize) -> bool {
        let is_deep = self.depth.is_some_and(|most| depth > most);
        self.folds.get(path).copied().unwrap_or(is_deep)
    }

    /// The cards of `value`.
    fn chart(&self, value: &Value) -> Result<Chart<Table>, Error> {
        let mut cards = Cards {
            view: self,
            count: 0,
            chart: Chart {
                direction: self.direction,
                ..Chart::default()
            },
        };
        cards.add(value, "", "$", 0)?;
        Ok(cards.chart)
    }
}

struct Cards<'a> {
    view: &'a View,
    /// The rows of all cards.
    count: usize,
    chart: Chart<Table>,
}

impl Cards<'_> {
    /// Adds the card of `value` and those of all in it. Gives its index.
    fn add(&mut self, value: &Value, path: &str, name: &str, depth: usize) -> Result<usize, Error> {
        // it has its place before what is in it does
        let index = self.chart.nodes.len();
        let title = Label::plain(name).shortened(WIDTH).bold();
        let empty = Table::new(Label::default(), Vec::new(), Style::default(), None);
        self.chart.nodes.push(empty);
        if self.chart.nodes.len() > MAX_NODES {
            return Err(Error::TooLarge);
        }
        let count = match value {
            Value::Scalar(_) => 1,
            _ if self.view.is_folded(path, depth) => 0,
            Value::Object(members) => members.len(),
            Value::Array(values) => values.len(),
        };
        self.count += count;
        if self.count > MAX_ROWS {
            return Err(Error::TooLarge);
        }
        let mut rows = Vec::new();
        for at in 0..count {
            // its name, the name of its own card, and its path
            let (key, own, path, value) = match value {
                Value::Scalar(_) => (String::new(), String::new(), String::new(), value),
                Value::Object(members) => {
                    let (key, value) = &members[at];
                    (key.clone(), key.clone(), in_object(path, key), value)
                }
                Value::Array(values) => {
                    let own = format!("{name}[{at}]");
                    (format!("[{at}]"), own, in_list(path, at), &values[at])
                }
            };
            let text = match value {
                Value::Scalar(text) => text.replace('\n', " "),
                _ => summary(value),
            };
            let key = Label::plain(&key).shortened(WIDTH);
            let text = Label::plain(&text).shortened(WIDTH);
            rows.push(if key.is_empty() {
                vec![text]
            } else {
                vec![key, text]
            });
            let has_card = !is_empty(value) && !self.view.is_folded(&path, depth + 1);
            if has_card {
                let card = self.add(value, &path, &own, depth + 1)?;
                self.chart.links.push(Link {
                    end: Head::Arrow,
                    ..Link::new(Target::Node(index), Target::Node(card))
                });
            }
        }
        if rows.is_empty() {
            rows.push(vec![Label::plain(&summary(value))]);
        }
        let style = self.view.styles.of(path);
        self.chart.nodes[index] = Table::new(title, vec![Section::new(rows)], style, None);
        Ok(index)
    }
}

/// Whether nothing is in it, or it is no more than a text.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Scalar(_) => true,
        Value::Object(members) => members.is_empty(),
        Value::Array(values) => values.is_empty(),
    }
}

/// How much is in an object or a list.
fn summary(value: &Value) -> String {
    match value {
        Value::Scalar(text) => text.clone(),
        Value::Object(members) if members.is_empty() => "{}".to_string(),
        Value::Array(values) if values.is_empty() => "[]".to_string(),
        Value::Object(members) => format!("{{{}}}", members.len()),
        Value::Array(values) => format!("[{}]", values.len()),
    }
}
