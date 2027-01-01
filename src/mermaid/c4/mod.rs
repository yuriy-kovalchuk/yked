//! C4 diagrams: people, systems, and what those are made of, one level at a time.

mod parse;

pub use parse::read;

use super::chart::shape::Shape;
use super::chart::{Draft, Ground, Shaped};
use super::label::Label;
use super::svg::Style;

/// Wider texts are broken.
const WIDTH: f32 = 220.0;

/// What is known of a box while the text is read.
#[derive(Debug, Default)]
struct Element {
    /// What it is, as the drawing says it: `person`, `external system`.
    kind: String,
    name: String,
    technology: String,
    description: String,
    form: Form,
    is_outside: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Form {
    #[default]
    Box,
    Person,
    Database,
    Queue,
}

impl Draft for Element {
    type Node = Shaped;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Shaped {
        let name = if self.name.is_empty() { id } else { &self.name };
        let mut label = Label::new(name, WIDTH).bold();
        if !self.kind.is_empty() {
            label = Label::plain(&format!("«{}»", self.kind)).over(label);
        }
        if !self.technology.is_empty() {
            label = label.over(Label::new(&format!("[{}]", self.technology), WIDTH));
        }
        if !self.description.is_empty() {
            label = label.over(Label::new(&self.description, WIDTH));
        }
        let shape = match self.form {
            Form::Box => "rect",
            Form::Person => "person",
            Form::Database => "cyl",
            Form::Queue => "das",
        };
        let ground = if self.is_outside {
            Ground::Outside
        } else {
            Ground::Node
        };
        let shape = Shape::named(shape).expect("a shape there is");
        Shaped::new(label, shape, ground, style, group)
    }
}
