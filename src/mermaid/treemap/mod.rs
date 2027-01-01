//! Treemaps: rectangles as large as their values, in those of what they are part of.

mod draw;
mod number;
mod parse;
mod squares;

pub use parse::read;

use super::palette::Palette;
use super::svg::Style;
use number::Format;

#[derive(Debug)]
pub struct Treemap {
    title: Option<String>,
    /// Every one after what it is in.
    nodes: Vec<Node>,
    /// `None` when values are not shown.
    format: Option<Format>,
    palette: Palette,
}

#[derive(Debug)]
struct Node {
    name: String,
    /// Its own, or what all that is in it has together.
    value: f64,
    is_leaf: bool,
    parent: Option<usize>,
    children: Vec<usize>,
    style: Style,
}
