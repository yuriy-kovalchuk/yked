//! Block diagrams: boxes in the columns the text puts them in, some of them around others.

mod arrow;
mod draw;
mod layout;
mod parse;

pub use parse::read;

use super::chart::{Link, Shaped};
use super::geometry::Size;
use super::label::Label;
use super::svg::Style;
use arrow::Arrow;

#[derive(Debug)]
pub struct Blocks {
    /// The first is around all others; every one comes after the one it is in.
    blocks: Vec<Block>,
    links: Vec<Link>,
}

#[derive(Debug)]
struct Block {
    /// How many columns it takes.
    span: usize,
    body: Body,
}

#[derive(Debug)]
enum Body {
    /// Room that is left free.
    Space,
    Shape(Shaped),
    Arrow(Arrow),
    Group(Group),
}

/// Blocks in columns.
#[derive(Debug, Default)]
struct Group {
    /// `None` puts all in one row.
    columns: Option<usize>,
    children: Vec<usize>,
    title: Label,
    style: Style,
}

impl Body {
    /// The size one that is around no others needs.
    fn size(&self) -> Size {
        use super::chart::Figure;
        match self {
            Self::Shape(shape) => shape.size(),
            Self::Arrow(arrow) => arrow.size(),
            Self::Space | Self::Group(_) => Size::default(),
        }
    }
}
