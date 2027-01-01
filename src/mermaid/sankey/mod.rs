//! Sankey diagrams: how much goes from one thing to the next, as bands as wide as that.

mod draw;
mod layout;
mod parse;

pub use parse::read;

use super::palette::Palette;

#[derive(Debug)]
pub struct Sankey {
    nodes: Vec<Node>,
    flows: Vec<Flow>,
    alignment: Alignment,
    /// The width of a node, and the least room between two.
    node_width: f32,
    node_gap: f32,
    /// What stands around a value, when values are shown.
    value: Option<(String, String)>,
    paint: Paint,
    palette: Palette,
}

#[derive(Debug)]
struct Node {
    name: String,
    /// The colour the text names for it.
    color: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Flow {
    from: usize,
    to: usize,
    value: f64,
}

/// Which column a node is in, where it could be in several.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alignment {
    /// As far left as can be, but what nothing leaves is at the right edge.
    Justify,
    Left,
    Right,
    /// As far left as can be, but what nothing enters is beside what it goes to.
    Center,
}

/// What a band is painted in.
#[derive(Debug, Clone, PartialEq)]
enum Paint {
    Gradient,
    Source,
    Target,
    Color(String),
}
