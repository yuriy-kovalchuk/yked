//! Drawing tracks: each knows the room it needs, and is drawn from its left end to its right one.

use super::{Railroad, Track};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

const ARC: f32 = 10.0;
const GAP: f32 = 14.0;
/// Between two things on a track.
const STEP: f32 = 16.0;
/// Wider sequences go on in the next line.
const MAX_WIDTH: f32 = 1100.0;

/// The room a track takes: its width, and how far it goes above and below its line.
#[derive(Debug, Clone, Copy, Default)]
struct Room {
    width: f32,
    above: f32,
    below: f32,
}

/// A track with its room, and that of all in it.
struct Laid<'a> {
    room: Room,
    part: Part<'a>,
}

enum Part<'a> {
    Box(&'a Track, Label),
    Sequence(Vec<Laid<'a>>),
    /// The ways under each other; the line goes on along the first one.
    Choice(Vec<Laid<'a>>),
    Repeat(Box<Laid<'a>>, Label),
    Noted(Label, Box<Laid<'a>>),
}

fn lay(track: &Track) -> Laid<'_> {
    let boxed = |label: Label| {
        let room = Room {
            width: label.size.width + 24.0,
            above: label.size.height / 2.0 + 6.0,
            below: label.size.height / 2.0 + 6.0,
        };
        Laid {
            room,
            part: Part::Box(track, label),
        }
    };
    match track {
        Track::Terminal(text) => boxed(Label::plain(if text.trim().is_empty() {
            "␣"
        } else {
            text
        })),
        Track::Rule(text) | Track::Special(text) => boxed(Label::plain(text)),
        Track::Sequence(parts) => in_line(parts.iter().map(lay).collect()),
        Track::Choice(ways) => choice(ways.iter().map(lay).collect()),
        Track::Optional(track) => choice(vec![in_line(Vec::new()), lay(track)]),
        Track::Repeat {
            track,
            is_optional,
            times,
        } => {
            let inner = lay(track);
            let times = Label::plain(times);
            let room = Room {
                width: inner.room.width.max(times.size.width) + 2.0 * (ARC + STEP),
                above: inner.room.above,
                below: inner.room.below + GAP + times.size.height,
            };
            let part = Part::Repeat(Box::new(inner), times);
            let repeat = Laid { room, part };
            if *is_optional {
                choice(vec![in_line(Vec::new()), repeat])
            } else {
                repeat
            }
        }
        Track::Noted(word, track) => {
            let word = Label::plain(word).in_look(|run| run.italic = true);
            let inner = lay(track);
            let room = Room {
                width: inner.room.width.max(word.size.width) + 2.0 * STEP,
                above: inner.room.above + word.size.height + 8.0,
                below: inner.room.below + 8.0,
            };
            Laid {
                room,
                part: Part::Noted(word, Box::new(inner)),
            }
        }
    }
}

fn in_line(parts: Vec<Laid>) -> Laid {
    let gaps = parts.len().saturating_sub(1) as f32 * STEP;
    let room = parts.iter().fold(Room::default(), |room, part| Room {
        width: room.width + part.room.width,
        above: room.above.max(part.room.above),
        below: room.below.max(part.room.below),
    });
    let room = Room {
        width: room.width + gaps,
        ..room
    };
    Laid {
        room,
        part: Part::Sequence(parts),
    }
}

fn choice(ways: Vec<Laid>) -> Laid {
    let width = ways.iter().map(|way| way.room.width).fold(0.0, f32::max);
    let below = tops(&ways)
        .last()
        .zip(ways.last())
        .map(|(y, way)| y + way.room.below);
    let room = Room {
        width: width + 4.0 * ARC,
        above: ways.first().map_or(0.0, |way| way.room.above),
        below: below.unwrap_or(0.0),
    };
    Laid {
        room,
        part: Part::Choice(ways),
    }
}

/// How far under the first way each one's line is.
fn tops(ways: &[Laid]) -> Vec<f32> {
    let mut y = 0.0;
    let mut below: Option<f32> = None;
    let each = ways.iter().map(|way| {
        if let Some(below) = below {
            y += (below + way.room.above + GAP).max(2.0 * ARC);
        }
        below = Some(way.room.below);
        y
    });
    each.collect()
}

struct Painter<'a> {
    svg: Svg,
    line: Style,
    colors: &'a Colors,
}

impl Painter<'_> {
    fn level(&mut self, from: f32, to: f32, y: f32) {
        if to > from + 0.05 {
            self.svg
                .line(Point::new(from, y), Point::new(to, y), &self.line);
        }
    }

    /// Draws `laid` with its line at `y`, from `x` on, in `width`.
    fn draw(&mut self, laid: &Laid, x: f32, y: f32, width: f32) {
        // what is narrower than its place stands in the middle of it
        let own = laid.room.width.min(width);
        let left = x + (width - own) / 2.0;
        self.level(x, left, y);
        self.level(left + own, x + width, y);
        match &laid.part {
            Part::Box(track, label) => self.draw_box(track, label, laid.room, left, y),
            Part::Sequence(parts) => {
                let mut at = left;
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        self.level(at, at + STEP, y);
                        at += STEP;
                    }
                    self.draw(part, at, y, part.room.width);
                    at += part.room.width;
                }
            }
            Part::Choice(ways) => self.draw_choice(ways, left, y, own),
            Part::Repeat(inner, times) => {
                let (from, to) = (left + ARC + STEP / 2.0, left + own - ARC - STEP / 2.0);
                self.level(left, from, y);
                self.level(to, left + own, y);
                self.draw(inner, from, y, to - from);
                // back to its start, under it
                let down = inner.room.below + GAP - 2.0 * ARC;
                let (across, d) = (to - from, down.max(0.0));
                let back = format!(
                    "M0 0a{ARC} {ARC} 0 0 1 {ARC} {ARC}v{d:.1}a{ARC} {ARC} 0 0 1 -{ARC} {ARC}\
                     h-{across:.1}a{ARC} {ARC} 0 0 1 -{ARC} -{ARC}v-{d:.1}a{ARC} {ARC} 0 0 1 {ARC} -{ARC}"
                );
                self.svg.path(&back, Point::new(to, y), &self.line);
                let bottom = y + d + 2.0 * ARC;
                let middle = (from + to) / 2.0;
                let tip = "M4 -4L-4 0L4 4";
                self.svg.path(tip, Point::new(middle, bottom), &self.line);
                let text = self.colors.text.to_string();
                let under = Point::new(middle, bottom + 2.0);
                self.svg.text(times, under, Align::Middle, &text);
            }
            Part::Noted(word, inner) => {
                let Room { above, below, .. } = laid.room;
                let frame = Rect::new(left, y - above, own, above + below);
                let style = Style::line(self.colors.line, 1.0).dashed("4 4");
                self.svg.rect(frame, 4.0, &style);
                let text = self.colors.text.to_string();
                let at = Point::new(left + own / 2.0, frame.y + 3.0);
                self.svg.text(word, at, Align::Middle, &text);
                self.draw(inner, left, y, own);
            }
        }
    }

    fn draw_box(&mut self, track: &Track, label: &Label, room: Room, x: f32, y: f32) {
        let colors = self.colors;
        let rect = Rect::new(x, y - room.above, room.width, room.above + room.below);
        let (radius, style) = match track {
            Track::Terminal(_) => {
                let style = Style::in_color(&colors.series[1].to_string(), colors);
                (rect.height / 2.0, style)
            }
            Track::Special(_) => (
                0.0,
                Style::filled(colors.note, colors.note_line).dashed("4 3"),
            ),
            _ => (0.0, Style::filled(colors.node, colors.node_line)),
        };
        self.svg.rect(rect, radius, &style);
        self.svg
            .label(label, rect.center(), &style.text_color(colors));
    }

    fn draw_choice(&mut self, ways: &[Laid], x: f32, y: f32, width: f32) {
        let (from, to) = (x + 2.0 * ARC, x + width - 2.0 * ARC);
        self.level(x, from, y);
        self.level(to, x + width, y);
        for (way, down) in ways.iter().zip(tops(ways)) {
            self.draw(way, from, y + down, to - from);
            if down > 0.0 {
                let d = down - 2.0 * ARC;
                let split = format!(
                    "M0 0a{ARC} {ARC} 0 0 1 {ARC} {ARC}v{d:.1}a{ARC} {ARC} 0 0 0 {ARC} {ARC}"
                );
                self.svg.path(&split, Point::new(x, y), &self.line);
                let join = format!(
                    "M0 0a{ARC} {ARC} 0 0 0 {ARC} -{ARC}v-{d:.1}a{ARC} {ARC} 0 0 1 {ARC} -{ARC}"
                );
                self.svg.path(&join, Point::new(to, y + down), &self.line);
            }
        }
    }
}

/// The lines of a rule: a sequence that is too long goes on under its start.
fn lines(track: &Track) -> Vec<Laid<'_>> {
    let Track::Sequence(parts) = track else {
        return vec![lay(track)];
    };
    let mut lines: Vec<Vec<Laid>> = vec![Vec::new()];
    let mut width = 0.0;
    for part in parts.iter().map(lay) {
        let last = lines.len() - 1;
        if width + part.room.width > MAX_WIDTH && !lines[last].is_empty() {
            lines.push(Vec::new());
            width = 0.0;
        }
        width += part.room.width + STEP;
        let last = lines.len() - 1;
        lines[last].push(part);
    }
    lines.into_iter().map(in_line).collect()
}

impl Diagram for Railroad {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut painter = Painter {
            svg: Svg::default(),
            line: Style::line(colors.line, 1.8),
            colors,
        };
        let mut bounds = Rect::new(0.0, 0.0, 1.0, 1.0);
        let mut y = 0.0;
        for (name, track) in &self.rules {
            let name = Label::plain(name).bold();
            let text = colors.text.to_string();
            painter
                .svg
                .text(&name, Point::new(0.0, y), Align::Start, &text);
            bounds = bounds.with(Rect::new(0.0, y, name.size.width, name.size.height));
            y += name.size.height + 8.0;
            let lines = lines(track);
            let count = lines.len();
            for (index, line) in lines.iter().enumerate() {
                let middle = y + line.room.above.max(12.0);
                let (start, end) = (STEP + 6.0, STEP + 6.0 + line.room.width);
                painter.level(0.0, start, middle);
                painter.draw(line, start, middle, line.room.width);
                painter.level(end, end + STEP + 6.0, middle);
                painter.end(0.0, middle, index == 0);
                painter.end(end + STEP + 6.0, middle, index + 1 == count);
                let bottom = middle + line.room.below.max(12.0);
                let size = Size::new(end + STEP + 10.0, bottom - y);
                bounds = bounds.with(Rect::new(0.0, y, size.width, size.height));
                y = bottom + GAP;
            }
            y += GAP;
        }
        Ok(painter.svg.finish(bounds, colors))
    }
}

impl Painter<'_> {
    /// The end of a rule is a bar; where it goes on in another line there is an arrow.
    fn end(&mut self, x: f32, y: f32, is_end: bool) {
        let sign = if is_end {
            "M0 -8V8M4 -8V8"
        } else {
            "M-3 -5L4 0L-3 5"
        };
        self.svg.path(sign, Point::new(x, y), &self.line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_a_choice_has_its_own_room() {
        let word = |text: &str| Track::Terminal(text.to_string());
        let track = Track::Choice(vec![
            word("a"),
            Track::Optional(Box::new(word("b"))),
            word("c"),
        ]);
        let laid = lay(&track);
        let Part::Choice(ways) = &laid.part else {
            panic!()
        };
        let tops = tops(ways);
        for (index, pair) in ways.windows(2).enumerate() {
            let free = tops[index + 1] - pair[1].room.above - tops[index] - pair[0].room.below;
            assert!(free >= GAP - 0.01);
        }
        assert!(laid.room.width > ways.iter().map(|way| way.room.width).fold(0.0, f32::max));
    }

    #[test]
    fn a_long_sequence_goes_on_in_the_next_line() {
        let word = Track::Terminal("a long word in here".to_string());
        let track = Track::Sequence(vec![word; 20]);
        let lines = lines(&track);
        assert!(lines.len() > 1 && lines.iter().all(|line| line.room.width < MAX_WIDTH + 200.0));
    }
}
