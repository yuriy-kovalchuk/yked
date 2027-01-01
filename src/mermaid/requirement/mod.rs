//! Requirement diagrams: what something has to do, what does it, and how they belong together.

mod parse;

pub use parse::read;

use super::chart::Draft;
use super::chart::table::{Section, Table};
use super::label::{Label, WRAP_WIDTH};
use super::svg::Style;

/// What is known of a requirement or an element while the text is read.
#[derive(Debug, Default)]
struct Entry {
    /// What it is: a requirement of some kind, or an element.
    kind: &'static str,
    /// What is said of it, each with the word it is shown after.
    facts: Vec<(&'static str, String)>,
}

impl Draft for Entry {
    type Node = Table;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Table {
        let name = Label::new(id, WRAP_WIDTH).bold();
        let title = match self.kind {
            "" => name,
            kind => Label::plain(&format!("«{kind}»")).over(name),
        };
        let facts = self.facts.into_iter();
        let rows: Vec<Vec<Label>> = facts
            .map(|(word, text)| vec![Label::plain(word), Label::new(&text, WRAP_WIDTH)])
            .collect();
        let sections = if rows.is_empty() {
            Vec::new()
        } else {
            vec![Section::new(rows)]
        };
        Table::new(title, sections, style, group)
    }
}
