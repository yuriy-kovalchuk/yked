//! Wardley maps: what something is made of, from what its users see down to what nobody does, and
//! from new on the left to common on the right.

mod draw;
mod parse;

pub use parse::read;

use super::geometry::{Point, Size};
use super::label::Label;

#[derive(Debug)]
pub struct Wardley {
    title: Option<String>,
    size: Size,
    stages: Vec<Stage>,
    components: Vec<Component>,
    links: Vec<Link>,
    pipelines: Vec<Pipeline>,
    /// Texts at a place.
    notes: Vec<(Label, Point)>,
    forces: Vec<Force>,
    annotations: Vec<Annotation>,
    /// The corner of the list of annotations.
    list: Option<Point>,
}

/// A part of the way from new to common, up to `end`.
#[derive(Debug)]
struct Stage {
    name: Label,
    end: f32,
}

/// Places are from 0 to 1, from the left and from the top.
#[derive(Debug)]
struct Component {
    label: Label,
    at: Point,
    kind: Kind,
    /// Where its name is, when that is said.
    offset: Option<Point>,
    has_inertia: bool,
    source: Option<Sourcing>,
    /// Where it will be.
    later: Option<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A user, or what one needs.
    Anchor,
    Component,
    /// In a pipeline.
    Choice,
}

/// How it is come by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sourcing {
    Build,
    Buy,
    Outsource,
    Market,
}

#[derive(Debug)]
struct Link {
    from: usize,
    to: usize,
    label: Label,
    /// Whether something flows to its start, and to its end.
    flows: (bool, bool),
    is_flow: bool,
}

/// A component and the ones to choose from for it.
#[derive(Debug)]
struct Pipeline {
    component: usize,
    choices: Vec<usize>,
}

/// What makes things common sooner, or later.
#[derive(Debug)]
struct Force {
    label: Label,
    at: Point,
    is_forward: bool,
}

#[derive(Debug)]
struct Annotation {
    number: String,
    places: Vec<Point>,
    text: Label,
}
