//! Event models: what somebody does with a system, step by step, and what that leaves behind.

mod draw;
mod parse;

pub use parse::read;

use std::rc::Rc;

use super::label::Label;

#[derive(Debug)]
pub struct EventModel {
    title: Option<String>,
    /// In their order from left to right.
    frames: Vec<Frame>,
    /// From top to bottom.
    lanes: Vec<Lane>,
    /// From one frame to another.
    links: Vec<(usize, usize)>,
}

#[derive(Debug)]
struct Frame {
    kind: Kind,
    name: Label,
    /// An example of what is in it.
    data: Rc<Label>,
    lane: usize,
}

#[derive(Debug, PartialEq)]
struct Lane {
    row: Row,
    namespace: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Screen,
    Processor,
    Command,
    ReadModel,
    Event,
}

/// Which lanes are over which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Row {
    Triggers,
    Commands,
    Events,
}

impl Kind {
    fn row(self) -> Row {
        match self {
            Self::Screen | Self::Processor => Row::Triggers,
            Self::Command | Self::ReadModel => Row::Commands,
            Self::Event => Row::Events,
        }
    }
}

impl Row {
    fn title(self) -> &'static str {
        match self {
            Self::Triggers => "UI/Automation",
            Self::Commands => "Command/Read Model",
            Self::Events => "Events",
        }
    }
}
