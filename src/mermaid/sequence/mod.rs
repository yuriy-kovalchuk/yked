//! Sequence diagrams: participants side by side, and what they say to each other from top to
//! bottom.

mod columns;
mod figure;
mod paint;
mod parse;
pub mod zenuml;

pub use parse::read;

use super::label::Label;
use super::{Colors, Diagram, Drawing, Error};
use figure::Figure;

#[derive(Debug, Default)]
pub struct Sequence {
    title: Option<String>,
    participants: Vec<Participant>,
    boxes: Vec<Group>,
    events: Vec<Event>,
    /// Whether the names are left out under the lifelines.
    has_no_feet: bool,
}

impl Diagram for Sequence {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        Ok(paint::paint(self, colors))
    }
}

#[derive(Debug)]
struct Participant {
    id: String,
    label: Label,
    figure: Figure,
    /// Whether it comes in with a message instead of being there from the start.
    is_created: bool,
}

/// Participants with a box around them.
#[derive(Debug, Default)]
struct Group {
    title: Label,
    color: Option<String>,
    members: Vec<usize>,
}

/// What happens, in order. Blocks hold more of the same.
#[derive(Debug)]
enum Event {
    Message(Message),
    Note {
        place: Place,
        text: Label,
    },
    Activate(usize),
    Deactivate(usize),
    /// The participant is gone after its next message.
    Destroy(usize),
    /// Messages are numbered from `first` on, in steps, both in hundredths; `None` stops it.
    Number(Option<(i64, i64)>),
    Block(Block),
    /// A coloured background behind what it holds.
    Tinted {
        color: String,
        events: Vec<Event>,
    },
}

#[derive(Debug)]
struct Message {
    from: usize,
    to: usize,
    text: Label,
    arrow: Arrow,
    /// Whether a small circle stands on each end's lifeline.
    dots: (bool, bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Arrow {
    is_dotted: bool,
    start: Tip,
    end: Tip,
}

/// The end of a message's line. Top and bottom are the picture's, whichever way it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tip {
    None,
    Arrow,
    Open,
    Cross,
    TopHalf,
    BottomHalf,
    TopStick,
    BottomStick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    LeftOf(usize),
    RightOf(usize),
    Over(usize, usize),
}

/// `loop`, `alt` and the like: a frame around one or more sections.
#[derive(Debug)]
struct Block {
    kind: &'static str,
    sections: Vec<(Label, Vec<Event>)>,
}
