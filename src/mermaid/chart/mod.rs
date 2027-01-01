//! Boxes joined by lines, some of them in groups: what flowcharts and class, state and ER
//! diagrams all are. Each type reads its text into a [`Chart`] of boxes of its own; how they are
//! arranged and joined is the same for all.

mod arrange;
mod build;
mod draw;
pub mod embedded;
pub mod grid;
pub mod line;
pub mod shape;
mod shaped;
pub mod styles;
pub mod table;
pub mod written;

pub use build::{Builder, Draft};
pub use grid::Grid;
pub use shaped::{Ground, Shaped};

use super::geometry::{Point, Rect, Size};
use super::label::Label;
use super::svg::{Colors, Head, Style, Svg};
use super::{Diagram, Drawing, Error};

/// More than this takes too long to lay out.
pub const MAX_NODES: usize = 600;
pub const MAX_LINKS: usize = 1200;
pub const MAX_DEPTH: usize = 40;

/// What a box is: how large, where lines stop at it, and how it looks.
pub trait Figure {
    fn size(&self) -> Size;

    /// Its corners around its middle, when it is drawn at `size`.
    fn border(&self, size: Size) -> Vec<Point> {
        let (w, h) = (size.width / 2.0, size.height / 2.0);
        [(-w, -h), (w, -h), (w, h), (-w, h)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec()
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors);

    /// The group it is directly in.
    fn group(&self) -> Option<usize>;
}

impl Figure for Box<dyn Figure> {
    fn size(&self) -> Size {
        (**self).size()
    }

    fn border(&self, size: Size) -> Vec<Point> {
        (**self).border(size)
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        (**self).draw(svg, rect, colors);
    }

    fn group(&self) -> Option<usize> {
        (**self).group()
    }
}

#[derive(Debug)]
pub struct Chart<N> {
    /// The one its own text gives it.
    pub title: Option<String>,
    pub direction: Direction,
    pub nodes: Vec<N>,
    pub links: Vec<Link>,
    /// A group's parent comes before it.
    pub groups: Vec<Group>,
    /// Where its parts are, when it asks for that layout.
    pub grid: Option<Grid>,
}

impl<N> Default for Chart<N> {
    fn default() -> Self {
        Self {
            title: None,
            direction: Direction::default(),
            nodes: Vec::new(),
            links: Vec::new(),
            groups: Vec::new(),
            grid: None,
        }
    }
}

impl<N: Figure> Diagram for Chart<N> {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let plan = Plan {
            direction: self.direction,
            nodes: self.nodes.iter().map(|node| node as &dyn Figure).collect(),
            links: &self.links,
            groups: &self.groups,
            grid: self.grid.as_ref(),
        };
        draw::draw(&plan, colors)
    }
}

/// A chart of any type's boxes.
struct Plan<'a> {
    direction: Direction,
    nodes: Vec<&'a dyn Figure>,
    links: &'a [Link],
    groups: &'a [Group],
    grid: Option<&'a Grid>,
}

impl Plan<'_> {
    /// The group something is directly in.
    fn group_of(&self, target: Target) -> Option<usize> {
        match target {
            Target::Node(node) => self.nodes[node].group(),
            Target::Group(group) => self.groups[group].parent,
        }
    }

    /// The groups around something, the innermost first.
    fn around(&self, target: Target) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.group_of(target), |&group| self.groups[group].parent)
    }
}

/// Which way the links go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Down,
    Up,
    Right,
    Left,
}

impl Direction {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "TB" | "TD" | "v" => Self::Down,
            "BT" | "^" => Self::Up,
            "LR" | ">" => Self::Right,
            "RL" | "<" => Self::Left,
            _ => return None,
        })
    }

    pub fn is_sideways(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }
}

/// Boxes with a box around them.
#[derive(Debug, Default)]
pub struct Group {
    pub title: Label,
    pub style: Style,
    pub parent: Option<usize>,
    /// Its own direction, when it names one.
    pub direction: Option<Direction>,
    pub frame: Frame,
}

/// How the box around a group looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Frame {
    #[default]
    Box,
    /// Only a part of the group around it.
    Part,
    /// A folder: its title is on a tab.
    Package,
    /// A band across the whole chart, beside the other lanes.
    Lane,
}

/// What a link joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Node(usize),
    Group(usize),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Line {
    #[default]
    Solid,
    Thick,
    Dotted,
    /// Only keeps its ends apart.
    Hidden,
}

#[derive(Debug)]
pub struct Link {
    pub from: Target,
    pub to: Target,
    pub line: Line,
    pub start: Head,
    pub end: Head,
    pub length: usize,
    pub label: Label,
    /// Texts beside its ends.
    pub start_label: Label,
    pub end_label: Label,
    pub style: Style,
}

impl Link {
    /// A plain line.
    pub fn new(from: Target, to: Target) -> Self {
        Self {
            from,
            to,
            line: Line::default(),
            start: Head::None,
            end: Head::None,
            length: 1,
            label: Label::default(),
            start_label: Label::default(),
            end_label: Label::default(),
            style: Style::default(),
        }
    }
}
