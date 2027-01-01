//! Gantt charts: tasks as bars over time, in sections.

mod calendar;
mod date;
mod draw;
mod parse;
mod ticks;

pub use parse::read;

use super::svg::Style;
use date::Moment;
use ticks::Step;

#[derive(Debug)]
pub struct Gantt {
    title: Option<String>,
    sections: Vec<Section>,
    /// How dates are written on the axis, and how far apart when the text says so.
    axis_format: String,
    step: Option<Step>,
    /// The weekday that weeks on the axis start on.
    week_start: usize,
    /// Whether the dates are above the chart too.
    has_top_axis: bool,
    /// Whether tasks share rows.
    is_compact: bool,
    /// The days without work, each its start.
    free_days: Vec<Moment>,
    /// The line at the time of the drawing, unless it is off.
    today: Option<(Moment, Style)>,
}

#[derive(Debug)]
struct Section {
    /// Empty for the tasks before the first one.
    name: String,
    tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq)]
struct Task {
    name: String,
    look: Look,
    start: Moment,
    end: Moment,
}

/// The words before a task's dates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Look {
    is_done: bool,
    is_active: bool,
    is_critical: bool,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Bar,
    Milestone,
    /// A line down the whole chart.
    Line,
}
