//! Flowcharts: nodes of many shapes, the links between them, and subgraphs around them.

mod arrange;
mod draw;
mod parse;
mod shape;

pub use parse::read;

use super::label::Label;
use super::svg::{Head, Style};
use shape::Shape;

#[derive(Debug, Default)]
pub struct Flowchart {
    direction: Direction,
    nodes: Vec<Node>,
    links: Vec<Link>,
    /// A subgraph's parent comes before it.
    groups: Vec<Subgraph>,
}

/// Which way the links go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Direction {
    #[default]
    Down,
    Up,
    Right,
    Left,
}

impl Direction {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "TB" | "TD" | "v" => Self::Down,
            "BT" | "^" => Self::Up,
            "LR" | ">" => Self::Right,
            "RL" | "<" => Self::Left,
            _ => return None,
        })
    }

    fn is_sideways(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }
}

#[derive(Debug)]
struct Node {
    label: Label,
    shape: &'static Shape,
    style: Style,
    group: Option<usize>,
}

#[derive(Debug, Default)]
struct Subgraph {
    title: Label,
    style: Style,
    parent: Option<usize>,
    /// Its own direction, when it names one.
    direction: Option<Direction>,
}

/// What a link joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Node(usize),
    Group(usize),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Line {
    #[default]
    Solid,
    Thick,
    Dotted,
    /// Only keeps its ends apart.
    Hidden,
}

#[derive(Debug)]
struct Link {
    from: Target,
    to: Target,
    line: Line,
    start: Head,
    end: Head,
    length: usize,
    label: Label,
    style: Style,
}

impl Flowchart {
    /// The subgraph something is directly in.
    fn group_of(&self, target: Target) -> Option<usize> {
        match target {
            Target::Node(node) => self.nodes[node].group,
            Target::Group(group) => self.groups[group].parent,
        }
    }

    /// The subgraphs around something, the innermost first.
    fn around(&self, target: Target) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.group_of(target), |&group| self.groups[group].parent)
    }
}
