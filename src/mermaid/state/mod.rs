//! State diagrams: states, the ways between them, and states that hold others.

mod parse;

pub use parse::read;

use super::chart::embedded::Embedded;
use super::chart::shape::Shape;
use super::chart::{Draft, Ground, Shaped};
use super::label::Label;
use super::svg::Style;

/// What is known of a state, or a note, while the text is read.
#[derive(Debug, Default)]
struct State {
    /// What it says, when that is not its name.
    label: Option<Label>,
    kind: Kind,
    embedded: Option<Embedded>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    State,
    Start,
    End,
    Choice,
    /// Where ways part or come together: a bar across them.
    Bar {
        is_upright: bool,
    },
    Note,
}

impl Draft for State {
    type Node = Shaped;

    fn node(self, id: &str, style: Style, group: Option<usize>) -> Shaped {
        let (shape, ground) = match self.kind {
            Kind::State => ("rounded", Ground::Node),
            Kind::Start => ("start", Ground::Node),
            Kind::End => ("stop", Ground::Node),
            Kind::Choice => ("choice", Ground::Node),
            Kind::Bar { is_upright: false } => ("fork", Ground::Node),
            Kind::Bar { is_upright: true } => ("upright-bar", Ground::Node),
            Kind::Note => ("rect", Ground::Note),
        };
        let label = self.label.unwrap_or_else(|| Label::plain(id));
        let shape = Shape::named(shape).expect("a shape there is");
        Shaped {
            embedded: self.embedded,
            ..Shaped::new(label, shape, ground, style, group)
        }
    }

    fn title(&self) -> Option<Label> {
        self.label.clone()
    }
}
