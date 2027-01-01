//! How far apart the lifelines stand: as near as their heads, messages and notes let them.

use super::{Event, Place, Sequence};
use crate::mermaid::geometry::Size;

/// Between two heads.
const GAP: f32 = 28.0;
/// How far a message to oneself goes out.
pub const LOOP: f32 = 36.0;
/// Between a box around participants and their heads.
pub const BOX: f32 = 10.0;
/// Between a lifeline and a note beside it, and from a note's edge to its text.
pub const NOTE_GAP: f32 = 12.0;
pub const NOTE_PADDING: f32 = 10.0;

/// Each participant's `x`.
pub fn columns(diagram: &Sequence, heads: &[Size]) -> Vec<f32> {
    let mut spaces = Spaces {
        needs: Vec::new(),
        count: heads.len(),
        // whoever a message brings in has their head at its end, not their lifeline
        half_heads: std::iter::zip(&diagram.participants, heads)
            .map(|(p, head)| if p.is_created { head.width / 2.0 } else { 0.0 })
            .collect(),
    };
    for (index, pair) in heads.windows(2).enumerate() {
        spaces.need(
            index,
            index + 1,
            (pair[0].width + pair[1].width) / 2.0 + GAP,
        );
    }
    for group in &diagram.boxes {
        // a box is as wide as its title, and the next participant is outside it
        if let (Some(&first), Some(&last)) = (group.members.first(), group.members.last())
            && let Some(next) = heads.get(last + 1)
        {
            let left = heads[first].width / 2.0 + BOX;
            let room = group.title.size.width + 2.0 * BOX - left;
            spaces.need(first, last + 1, room + next.width / 2.0 + BOX + 8.0);
        }
    }
    spaces.visit(&diagram.events);
    let mut xs: Vec<f32> = Vec::with_capacity(heads.len());
    for column in 0..heads.len() {
        let needs = spaces.needs.iter().filter(|need| need.1 == column);
        let x = needs
            .map(|&(from, _, room)| xs[from] + room)
            .fold(0.0, f32::max);
        xs.push(x);
    }
    xs
}

struct Spaces {
    /// The columns something lies between, and the room it takes.
    needs: Vec<(usize, usize, f32)>,
    count: usize,
    /// What the next message to each participant needs for their head.
    half_heads: Vec<f32>,
}

impl Spaces {
    fn need(&mut self, a: usize, b: usize, room: f32) {
        if a != b && a.max(b) < self.count {
            self.needs.push((a.min(b), a.max(b), room));
        }
    }

    fn visit(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Message(message) if message.from == message.to => {
                    let room = message.text.size.width.max(LOOP) + 24.0;
                    self.need(message.from, message.from + 1, room);
                }
                Event::Message(message) => {
                    let head = std::mem::take(&mut self.half_heads[message.to]);
                    let room = message.text.size.width + head + 36.0;
                    self.need(message.from, message.to, room);
                }
                Event::Note { place, text } => self.note(*place, text.size.width),
                Event::Block(block) => {
                    block
                        .sections
                        .iter()
                        .for_each(|(_, events)| self.visit(events));
                }
                Event::Tinted { events, .. } => self.visit(events),
                _ => {}
            }
        }
    }

    fn note(&mut self, place: Place, text: f32) {
        let width = text + 2.0 * NOTE_PADDING;
        match place {
            Place::RightOf(who) => self.need(who, who + 1, width + 2.0 * NOTE_GAP),
            Place::LeftOf(who) if who > 0 => self.need(who - 1, who, width + 2.0 * NOTE_GAP),
            Place::Over(a, b) if a != b => self.need(a, b, width - 40.0),
            Place::Over(who, _) => {
                let half = width / 2.0 + NOTE_GAP;
                self.need(who, who + 1, half);
                if who > 0 {
                    self.need(who - 1, who, half);
                }
            }
            Place::LeftOf(_) => {}
        }
    }
}
