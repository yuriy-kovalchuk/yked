//! Use case diagrams: who does what with a system.

mod actor;
mod json;
mod parse;

pub use parse::read;

use super::chart::shape::Shape;
use super::chart::table::{Section, Table};
use super::chart::{Draft, Figure, Ground, Shaped};
use super::label::{Label, WRAP_WIDTH};
use super::svg::Style;
use actor::{Actor, Look};

/// What is known of a thing while the text is read.
#[derive(Debug, Default)]
struct Thing {
    kind: Kind,
    /// What it says, when that is not its name.
    label: Option<Label>,
    /// `<<Employee>>`
    stereotype: String,
    is_business: bool,
}

#[derive(Debug, Default)]
enum Kind {
    /// What somebody does.
    #[default]
    Case,
    BoxedCase,
    Actor(Look),
    Note,
    /// Data: each value with the way to it.
    Json(Vec<(String, String)>),
}

impl Draft for Thing {
    type Node = Box<dyn Figure>;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Self::Node {
        let mut label = self.label.unwrap_or_else(|| Label::plain(id));
        if !self.stereotype.is_empty() {
            label = Label::plain(&format!("«{}»", self.stereotype)).over(label);
        }
        let (shape, ground) = match self.kind {
            Kind::Actor(look) => {
                let is_business = self.is_business;
                let label = style.dress(label);
                return Box::new(Actor {
                    label,
                    look,
                    is_business,
                    style,
                    group,
                });
            }
            Kind::Json(rows) => {
                let rows = rows.iter();
                let cells = |(path, value): &(String, String)| {
                    vec![Label::new(path, WRAP_WIDTH), Label::new(value, WRAP_WIDTH)]
                };
                let section = Section::new(rows.map(cells).collect());
                return Box::new(Table::new(label.bold(), vec![section], style, group));
            }
            Kind::Case if self.is_business => ("business-ellipse", Ground::Node),
            Kind::Case => ("ellipse", Ground::Node),
            Kind::BoxedCase => ("rect", Ground::Node),
            Kind::Note => ("rect", Ground::Note),
        };
        let shape = Shape::named(shape).expect("a shape there is");
        Box::new(Shaped::new(label, shape, ground, style, group))
    }

    fn title(&self) -> Option<Label> {
        self.label.clone()
    }
}
