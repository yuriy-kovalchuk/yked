//! Drawing a sequence diagram: [`Painter`] goes through the events from top to bottom.

use super::columns::{BOX, LOOP, NOTE_GAP, NOTE_PADDING, columns};
use super::{Block, Event, Message, Place, Sequence, Tip};
use crate::mermaid::Drawing;
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Head, Style, Svg};

/// Half the width of the bar on an active lifeline.
const BAR: f32 = 5.0;
/// From a block's frame to what is in it.
const FRAME: f32 = 14.0;

pub fn paint(diagram: &Sequence, colors: &Colors) -> Drawing {
    let heads: Vec<Size> = diagram
        .participants
        .iter()
        .map(|p| p.figure.size_around(p.label.size))
        .collect();
    let xs = columns(diagram, &heads);
    let highest = heads.iter().map(|head| head.height).fold(0.0, f32::max);
    let lives = diagram
        .participants
        .iter()
        .map(|p| (!p.is_created).then_some(highest))
        .collect();
    let mut painter = Painter {
        diagram,
        colors,
        heads,
        y: highest,
        reach: Reach::default(),
        bars: vec![Vec::new(); xs.len()],
        xs,
        lives,
        is_awaited: diagram.participants.iter().map(|p| p.is_created).collect(),
        is_going: vec![false; diagram.participants.len()],
        number: None,
        back: Svg::default(),
        lines: Svg::default(),
        front: Svg::default(),
    };
    for (who, participant) in diagram.participants.iter().enumerate() {
        if !participant.is_created {
            painter.head(who, highest - painter.heads[who].height / 2.0);
        }
    }
    painter.events(&diagram.events);
    painter.finish(highest)
}

/// From how far left to how far right something goes.
#[derive(Debug, Clone, Copy)]
struct Reach {
    left: f32,
    right: f32,
}

impl Default for Reach {
    fn default() -> Self {
        Self {
            left: f32::MAX,
            right: f32::MIN,
        }
    }
}

impl Reach {
    fn cover(&mut self, left: f32, right: f32) {
        self.left = self.left.min(left);
        self.right = self.right.max(right);
    }
}

struct Painter<'a> {
    diagram: &'a Sequence,
    colors: &'a Colors,
    heads: Vec<Size>,
    xs: Vec<f32>,
    /// How far down the events so far have come.
    y: f32,
    /// What the block being drawn covers.
    reach: Reach,
    /// Where the bars that are open on each lifeline start.
    bars: Vec<Vec<f32>>,
    /// Where each lifeline starts; `None` before its participant comes in or after it is gone.
    lives: Vec<Option<f32>>,
    /// Who is still to be brought in by a message.
    is_awaited: Vec<bool>,
    /// Whose next message is the last.
    is_going: Vec<bool>,
    /// The next message's number, and the step to the one after.
    number: Option<(i64, i64)>,
    /// Coloured backgrounds, then lifelines and their bars, then all the rest.
    back: Svg,
    lines: Svg,
    front: Svg,
}

impl Painter<'_> {
    fn events(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Message(message) => self.message(message),
                Event::Note { place, text } => self.note(*place, text),
                Event::Activate(who) => self.bars[*who].push(self.y),
                Event::Deactivate(who) => self.end_bar(*who),
                Event::Destroy(who) => self.is_going[*who] = true,
                Event::Number(number) => self.number = *number,
                Event::Block(block) => self.block(block),
                Event::Tinted { color, events } => self.tinted(color, events),
            }
        }
    }

    fn head(&mut self, who: usize, middle: f32) {
        let rect = Rect::around(Point::new(self.xs[who], middle), self.heads[who]);
        let participant = &self.diagram.participants[who];
        participant
            .figure
            .draw(&mut self.front, rect, &participant.label, self.colors);
        self.reach.cover(rect.x, rect.right());
    }

    fn end_bar(&mut self, who: usize) {
        let Some(start) = self.bars[who].pop() else {
            return;
        };
        let x = self.xs[who] - BAR + self.bars[who].len() as f32 * BAR;
        let rect = Rect::new(x, start, 2.0 * BAR, (self.y - start).max(8.0));
        let style = Style::filled(self.colors.group, self.colors.node_line);
        self.lines.rect(rect, 1.0, &style);
    }

    /// The lifeline of `who`, from where it starts to here.
    fn end_life(&mut self, who: usize) {
        while !self.bars[who].is_empty() {
            self.end_bar(who);
        }
        if let Some(start) = self.lives[who].take() {
            let (x, y) = (self.xs[who], self.y);
            let style = Style::line(self.colors.group_line, 1.0);
            let mut line = Svg::default();
            line.line(Point::new(x, start), Point::new(x, y), &style);
            line.add(std::mem::take(&mut self.lines));
            self.lines = line;
        }
    }

    /// The edge of a lifeline, or of the bar on it, on the side `towards` is.
    fn edge(&self, who: usize, towards: f32) -> f32 {
        let x = self.xs[who];
        match self.bars[who].len() {
            0 => x,
            _ if towards < x => x - BAR,
            open => x + open as f32 * BAR,
        }
    }

    fn message(&mut self, message: &Message) {
        let (from, to) = (message.from, message.to);
        let text = message.text.size;
        self.y += text.height + 20.0;
        if from == to {
            self.message_to_self(message);
            return;
        }
        let comes_in = std::mem::take(&mut self.is_awaited[to]);
        let (mut start, mut end) = (self.edge(from, self.xs[to]), self.edge(to, self.xs[from]));
        let way = (end - start).signum();
        if comes_in {
            let head = self.heads[to];
            self.y += (head.height / 2.0 - text.height).max(0.0);
            self.head(to, self.y);
            end -= way * head.width / 2.0;
        }
        let middle = (start + end) / 2.0;
        let above = self.y - text.height - 4.0;
        let color = self.colors.text.to_string();
        self.front.text(
            &message.text,
            Point::new(middle, above),
            Align::Middle,
            &color,
        );
        for (has_dot, x) in [(message.dots.0, &mut start), (message.dots.1, &mut end)] {
            if has_dot {
                let style = Style::filled(self.colors.node, self.colors.line);
                let dot = "M-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z";
                self.front.path(dot, Point::new(*x, self.y), &style);
                *x += if *x < middle { 4.0 } else { -4.0 };
            }
        }
        let points = [Point::new(start, self.y), Point::new(end, self.y)];
        self.arrow(message, &points);
        self.numbered(points[0]);
        self.reach
            .cover(middle - text.width / 2.0, middle + text.width / 2.0);
        self.reach.cover(start.min(end), start.max(end));
        if comes_in {
            self.y += self.heads[to].height / 2.0;
            self.lives[to] = Some(self.y);
        }
        self.say_goodbye(message);
    }

    fn message_to_self(&mut self, message: &Message) {
        let x = self.edge(message.from, f32::MAX);
        let text = message.text.size;
        let color = self.colors.text.to_string();
        // past the number that stands on the line's start
        let indent = if self.number.is_some() { 16.0 } else { 6.0 };
        let above = Point::new(x + indent, self.y - text.height - 4.0);
        self.front.text(&message.text, above, Align::Start, &color);
        let down = self.y + 24.0;
        let points = [
            Point::new(x, self.y),
            Point::new(x + LOOP, self.y),
            Point::new(x + LOOP, down),
            Point::new(x, down),
        ];
        self.arrow(message, &points);
        self.numbered(points[0]);
        self.reach
            .cover(x, x + (text.width + indent + 2.0).max(LOOP));
        self.y = down;
        self.say_goodbye(message);
    }

    /// The line of a message through `points`, with a head at each end.
    fn arrow(&mut self, message: &Message, points: &[Point]) {
        let mut style = Style::line(self.colors.line, 1.5);
        if message.arrow.is_dotted {
            style = style.dashed("4 4");
        }
        let color = self.colors.line.to_string();
        let last = points.len() - 1;
        let ends = [
            (message.arrow.start, points[1], points[0]),
            (message.arrow.end, points[last - 1], points[last]),
        ];
        self.front.polyline(points, &style);
        for (tip, from, at) in ends {
            self.front.head(head_of(tip, from, at), from, at, &color);
        }
    }

    fn numbered(&mut self, at: Point) {
        let Some((number, step)) = self.number else {
            return;
        };
        self.number = Some((number.saturating_add(step), step));
        let label = Label::new(&(number as f64 / 100.0).to_string(), f32::MAX);
        let width = (label.size.width + 8.0).max(20.0);
        let rect = Rect::around(at, Size::new(width, 20.0));
        let style = Style::filled(self.colors.node_line, self.colors.node_line);
        self.front.rect(rect, 10.0, &style);
        self.front
            .label(&label, at, &self.colors.background.to_string());
        self.reach.cover(rect.x, rect.right());
    }

    /// Ends the lifeline of those whose last message this was.
    fn say_goodbye(&mut self, message: &Message) {
        for who in [message.from, message.to] {
            if std::mem::take(&mut self.is_going[who]) {
                self.end_life(who);
                let style = Style::line(self.colors.line, 2.0);
                let at = Point::new(self.xs[who], self.y);
                self.front.path("M-8 -8l16 16M8 -8l-16 16", at, &style);
            }
        }
    }

    fn note(&mut self, place: Place, text: &Label) {
        let width = text.size.width + 2.0 * NOTE_PADDING;
        let (left, width) = match place {
            Place::RightOf(who) => (self.edge(who, f32::MAX) + NOTE_GAP, width),
            Place::LeftOf(who) => (self.edge(who, f32::MIN) - NOTE_GAP - width, width),
            Place::Over(a, b) => {
                let (a, b) = (self.xs[a], self.xs[b]);
                let width = width.max(b - a + 40.0);
                ((a + b - width) / 2.0, width)
            }
        };
        let rect = Rect::new(left, self.y + 12.0, width, text.size.height + 14.0);
        let style = Style::filled(self.colors.note, self.colors.note_line);
        self.front.rect(rect, 2.0, &style);
        self.front
            .label(text, rect.center(), &self.colors.text.to_string());
        self.reach.cover(rect.x, rect.right());
        self.y = rect.bottom();
    }

    /// Draws `events` and gives how far they reach, before all of it counts for what is around.
    fn inside(&mut self, events: &[Event]) -> Reach {
        let outer = std::mem::take(&mut self.reach);
        self.events(events);
        let inner = std::mem::replace(&mut self.reach, outer);
        if inner.left > inner.right {
            // nothing is said in it
            let (first, last) = (self.xs.first(), self.xs.last());
            return Reach {
                left: first.copied().unwrap_or(0.0),
                right: last.copied().unwrap_or(0.0),
            };
        }
        inner
    }

    fn block(&mut self, block: &Block) {
        let top = self.y + 12.0;
        let kind = Label::new(block.kind, f32::MAX);
        let tab = Size::new(kind.size.width + 18.0, 24.0);
        let mut reach = Reach::default();
        // each section's top, and its text
        let mut starts = Vec::new();
        self.y = top;
        for (index, (label, events)) in block.sections.iter().enumerate() {
            starts.push((self.y, label));
            self.y += label
                .size
                .height
                .max(if index == 0 { tab.height } else { 0.0 })
                + 6.0;
            let inner = self.inside(events);
            reach.cover(inner.left, inner.right);
            self.y += FRAME;
        }
        let left = reach.left - FRAME;
        // the first section's text is between two tabs' widths, as it is in the middle
        let texts = starts.iter().enumerate().map(|(index, (_, label))| {
            let beside = if index == 0 { 2.0 * tab.width } else { 0.0 };
            label.size.width + beside + 24.0
        });
        let right = texts.fold(reach.right + FRAME, |right, width| right.max(left + width));
        let style = Style::line(self.colors.line, 1.0);
        let frame = Rect::new(left, top, right - left, self.y - top);
        self.front.rect(frame, 3.0, &style);
        let text = self.colors.text.to_string();
        let corner = Point::new(left, top);
        let outline = format!("M0 0h{0:.1}v16l-8 8h-{1:.1}z", tab.width, tab.width - 8.0);
        let filled = Style::filled(self.colors.node, self.colors.line);
        self.front.path(&outline, corner, &filled);
        let middle = corner.moved(tab.width / 2.0 - 2.0, tab.height / 2.0);
        self.front.label(&kind, middle, &text);
        for (index, (y, label)) in starts.into_iter().enumerate() {
            if index > 0 {
                let (from, to) = (Point::new(left, y), Point::new(right, y));
                self.front.line(from, to, &style.clone().dashed("4 4"));
            }
            let at = Point::new((left + right) / 2.0, y + 3.0);
            self.front.text(&bracketed(label), at, Align::Middle, &text);
        }
        self.reach.cover(left, right);
    }

    fn tinted(&mut self, color: &str, events: &[Event]) {
        let top = self.y + 10.0;
        self.y = top;
        let behind = std::mem::take(&mut self.back);
        let inner = self.inside(events);
        self.y += FRAME;
        let (left, right) = (inner.left - FRAME, inner.right + FRAME);
        let style = Style::tinted(color);
        // behind the backgrounds of what it holds
        let inner = std::mem::replace(&mut self.back, behind);
        self.back.rect(
            Rect::new(left, top, right - left, self.y - top),
            3.0,
            &style,
        );
        self.back.add(inner);
        self.reach.cover(left, right);
    }

    /// Ends all lifelines, with the heads once more under them, and the boxes around them.
    fn finish(mut self, highest: f32) -> Drawing {
        let has_feet = !self.diagram.has_no_feet;
        let highest = if has_feet { highest } else { 0.0 };
        self.y += 24.0;
        let bottom = self.y;
        for who in 0..self.xs.len() {
            if self.lives[who].is_some() {
                self.end_life(who);
                if has_feet {
                    self.head(who, bottom + self.heads[who].height / 2.0);
                }
            }
        }
        let mut bounds = Rect::new(0.0, 0.0, 0.0, bottom + highest);
        let mut boxes = Svg::default();
        for group in &self.diagram.boxes {
            let (Some(&first), Some(&last)) = (group.members.first(), group.members.last()) else {
                continue;
            };
            let left = self.xs[first] - self.heads[first].width / 2.0 - BOX;
            let right = self.xs[last] + self.heads[last].width / 2.0 + BOX;
            let right = right.max(left + group.title.size.width + 2.0 * BOX);
            let top = -BOX - group.title.size.height;
            let rect = Rect::new(left, top, right - left, bottom + highest + BOX - top);
            let style = match &group.color {
                Some(color) => Style::tinted(color),
                None => Style::filled(self.colors.group, self.colors.group_line),
            };
            boxes.rect(rect, 3.0, &style);
            let at = Point::new(rect.center().x, top + 4.0);
            boxes.text(
                &group.title,
                at,
                Align::Middle,
                &self.colors.text.to_string(),
            );
            self.reach.cover(left, right);
            bounds.y = bounds.y.min(top);
            bounds.height = bounds.height.max(rect.height);
        }
        if self.reach.left < self.reach.right {
            bounds.x = self.reach.left;
            bounds.width = self.reach.right - self.reach.left;
        }
        for layer in [self.back, self.lines, self.front] {
            boxes.add(layer);
        }
        boxes.finish(bounds, self.colors)
    }
}

/// A condition as it is shown: `[is sick]`.
fn bracketed(label: &Label) -> Label {
    let mut label = label.clone();
    if let Some(first) = label.lines.first_mut().and_then(|line| line.first_mut()) {
        first.text.insert(0, '[');
    }
    if let Some(last) = label.lines.last_mut().and_then(|line| line.last_mut()) {
        last.text.push(']');
    }
    label
}

fn head_of(tip: Tip, from: Point, at: Point) -> Head {
    // the top is on the left of a line that goes right
    let goes_right = at.x > from.x;
    match tip {
        Tip::None => Head::None,
        Tip::Arrow => Head::Arrow,
        Tip::Open => Head::Open,
        Tip::Cross => Head::Cross,
        Tip::TopHalf => Head::Half(goes_right),
        Tip::BottomHalf => Head::Half(!goes_right),
        Tip::TopStick => Head::Stick(goes_right),
        Tip::BottomStick => Head::Stick(!goes_right),
    }
}
