//! XY charts: lines and bars over categories or numbers.

mod draw;
mod parse;
mod scale;

pub use parse::read;

use super::palette::Palette;

#[derive(Debug)]
pub struct XyChart {
    title: Option<String>,
    /// Whether bars grow to the right, with the categories under each other.
    is_sideways: bool,
    width: f32,
    height: f32,
    shows_legend: bool,
    values_on_bars: Option<ValuesAt>,
    categories: Axis,
    values: Axis,
    plots: Vec<Plot>,
    palette: Palette,
}

/// Where a bar's value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValuesAt {
    Inside,
    Outside,
}

#[derive(Debug, Default, PartialEq)]
struct Axis {
    title: String,
    names: Vec<String>,
    range: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Bar,
}

/// One line, or one bar in every category.
#[derive(Debug, PartialEq)]
struct Plot {
    kind: Kind,
    name: String,
    /// Each with the text beside its point.
    values: Vec<(f64, String)>,
}
