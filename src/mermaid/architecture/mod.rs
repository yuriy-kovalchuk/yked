//! Architecture diagrams: services and the groups they are in, joined at the sides the text names.

mod draw;
mod icon;
mod parse;
mod place;

pub use parse::read;

use super::label::Label;
use super::svg::Head;

#[derive(Debug)]
pub struct Architecture {
    title: Option<String>,
    items: Vec<Item>,
    edges: Vec<Edge>,
    aligned: Vec<Aligned>,
}

#[derive(Debug)]
struct Item {
    kind: Kind,
    /// The group it is in.
    parent: Option<usize>,
}

#[derive(Debug)]
enum Kind {
    Service {
        icon: String,
        label: Label,
    },
    /// Where lines part.
    Junction,
    Group {
        icon: String,
        label: Label,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// One step out of it.
    fn out(self) -> (i32, i32) {
        match self {
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
            Self::Top => (0, -1),
            Self::Bottom => (0, 1),
        }
    }
}

#[derive(Debug)]
struct Edge {
    ends: [End; 2],
    label: Label,
}

#[derive(Debug, Clone, Copy)]
struct End {
    item: usize,
    side: Side,
    /// Whether it is at the edge of the group around its item.
    is_group: bool,
    head: Head,
}

/// Items beside each other in a row, or under each other in a column.
#[derive(Debug)]
struct Aligned {
    is_row: bool,
    items: Vec<usize>,
}
