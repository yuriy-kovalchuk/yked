//! Class diagrams: classes with their members, how they relate, and the namespaces around them.

mod member;
mod parse;

pub use parse::read;

use super::chart::shape::Shape;
use super::chart::table::{Section, Table};
use super::chart::{Draft, Figure, Ground, Shaped};
use super::label::Label;
use super::svg::Style;
use member::Member;

/// What is known of a class, or a note, while the text is read.
#[derive(Debug, Default)]
struct Class {
    /// What it is called, when that is not the name it is written with.
    label: Option<Label>,
    /// `<Shape>` of `Square~Shape~`.
    generic: String,
    annotations: Vec<String>,
    members: Vec<Member>,
    is_note: bool,
    /// Whether a line with a ring leads to it, and whether anything says it is a class: what has
    /// only the first is the name of an interface.
    has_ring: bool,
    is_class: bool,
    /// Whether a compartment without members is left out.
    hides_empty: bool,
}

impl Class {
    fn table(self, id: &str, style: Style, group: Option<usize>) -> Table {
        let name = self
            .label
            .unwrap_or_else(|| Label::plain(&format!("{id}{}", self.generic)));
        let annotations = self.annotations.iter().map(|name| format!("«{name}»"));
        let title = annotations
            .map(|text| Label::plain(&text))
            .chain([name.bold()])
            .reduce(Label::over)
            .unwrap_or_default();
        let has_members = !self.members.is_empty();
        let (methods, fields): (Vec<_>, Vec<_>) =
            self.members.into_iter().partition(|m| m.is_method);
        let section = |members: Vec<Member>| {
            Section::new(members.into_iter().map(|m| vec![m.label]).collect())
        };
        let sections = if has_members || !self.hides_empty {
            vec![section(fields), section(methods)]
        } else {
            Vec::new()
        };
        Table::new(title, sections, style, group)
    }
}

impl Draft for Class {
    type Node = Box<dyn Figure>;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Self::Node {
        let shaped = |label: Label, shape: &str, ground: Ground| {
            let shape = Shape::named(shape).expect("a shape there is");
            Box::new(Shaped::new(label, shape, ground, style.clone(), group))
        };
        if self.is_note {
            return shaped(self.label.unwrap_or_default(), "rect", Ground::Note);
        }
        if self.has_ring && !self.is_class && self.members.is_empty() {
            let name = self.label.unwrap_or_else(|| Label::plain(id));
            return shaped(name, "text", Ground::Node);
        }
        Box::new(self.table(id, style.clone(), group))
    }
}
