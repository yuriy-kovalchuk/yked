//! ER diagrams: entities with their attributes, and how many of one belong to another.

mod parse;

pub use parse::read;

use super::chart::Draft;
use super::chart::table::{Section, Table};
use super::label::{Label, WRAP_WIDTH};
use super::svg::Style;

/// What is known of an entity while the text is read.
#[derive(Debug, Default)]
struct Entity {
    /// What it is called, when that is not the name it is written with.
    alias: Option<Label>,
    /// Whether its name is in quotes, where it can be Markdown.
    is_quoted: bool,
    attributes: Vec<Attribute>,
}

#[derive(Debug)]
struct Attribute {
    kind: String,
    name: String,
    /// `PK, FK`
    keys: String,
    comment: String,
}

impl Draft for Entity {
    type Node = Table;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Table {
        let name = || match self.is_quoted {
            true => Label::new(&format!("`{id}`"), WRAP_WIDTH),
            false => Label::plain(id),
        };
        let title = self.alias.unwrap_or_else(name);
        let has_keys = self.attributes.iter().any(|a| !a.keys.is_empty());
        let has_comments = self.attributes.iter().any(|a| !a.comment.is_empty());
        let row = |attribute: Attribute| {
            let mut cells = vec![Label::plain(&attribute.kind), Label::plain(&attribute.name)];
            if has_keys {
                cells.push(Label::plain(&attribute.keys));
            }
            if has_comments {
                cells.push(Label::new(&attribute.comment, WRAP_WIDTH));
            }
            cells
        };
        let rows: Vec<_> = self.attributes.into_iter().map(row).collect();
        let sections = if rows.is_empty() {
            Vec::new()
        } else {
            vec![Section::new(rows)]
        };
        Table::new(title.bold(), sections, style, group)
    }

    fn title(&self) -> Option<Label> {
        self.alias.clone()
    }
}
