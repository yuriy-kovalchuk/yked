//! Drawing a Wardley map.

use super::{Component, Kind, Link, Sourcing, Wardley};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Head, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

const DOT: f32 = 6.0;
/// The height of the box around what a pipeline is of.
const PIPE: f32 = 26.0;

struct Painter<'a> {
    svg: Svg,
    /// Texts and signs, which are over all lines.
    front: Svg,
    map: &'a Wardley,
    colors: &'a Colors,
    text: String,
    bounds: Rect,
}

impl Diagram for Wardley {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut painter = Painter {
            svg: Svg::default(),
            front: Svg::default(),
            map: self,
            colors,
            text: colors.text.to_string(),
            bounds: Rect::new(0.0, 0.0, self.size.width, self.size.height),
        };
        painter.axes();
        painter.pipelines();
        for link in &self.links {
            painter.link(link);
        }
        for component in &self.components {
            painter.component(component);
        }
        painter.texts();
        painter.svg.add(painter.front);
        Ok(painter.svg.finish(painter.bounds, colors))
    }
}

impl Painter<'_> {
    fn at(&self, place: Point) -> Point {
        Point::new(
            place.x * self.map.size.width,
            place.y * self.map.size.height,
        )
    }

    /// Where a component stands; what a pipeline chooses from is in the box under it.
    fn of(&self, component: &Component) -> Point {
        let down = if component.kind == Kind::Choice {
            PIPE / 2.0 + DOT
        } else {
            0.0
        };
        self.at(component.at).moved(0.0, down)
    }

    fn write(&mut self, label: &Label, at: Point, align: Align) {
        self.front.text(label, at, align, &self.text);
        let size = label.size;
        let x = at.x
            - if align == Align::Middle {
                size.width / 2.0
            } else {
                0.0
            };
        self.bounds = self
            .bounds
            .with(Rect::new(x, at.y, size.width, size.height));
    }

    fn axes(&mut self) {
        let Size { width, height } = self.map.size;
        let axis = Style::line(self.colors.line, 1.6);
        let corner = Point::new(0.0, height);
        self.svg.line(Point::default(), corner, &axis);
        self.svg.line(corner, Point::new(width, height), &axis);
        let color = self.colors.line.to_string();
        self.svg
            .head(Head::Arrow, corner, Point::new(width, height), &color);
        let divides = Style::line(self.colors.group_line, 1.0).dashed("4 5");
        let mut start = 0.0;
        for stage in &self.map.stages {
            let x = start * width;
            if start > 0.0 {
                self.svg
                    .line(Point::new(x, 0.0), Point::new(x, height), &divides);
            }
            self.write(&stage.name, Point::new(x + 4.0, height + 6.0), Align::Start);
            start = stage.end;
        }
        for (text, y) in [
            ("Visible", 50.0),
            ("Value chain", height / 2.0),
            ("Invisible", height - 50.0),
        ] {
            let (label, at) = (Label::plain(text), Point::new(-16.0, y));
            let mut upright = Svg::default();
            upright.label(&label, at, &self.text);
            self.front.turned(upright, at, -90.0);
        }
        self.bounds = self.bounds.with(Rect::new(-28.0, 0.0, 28.0, height));
    }

    fn pipelines(&mut self) {
        for pipeline in &self.map.pipelines {
            let parent = self.at(self.map.components[pipeline.component].at);
            let choices = pipeline
                .choices
                .iter()
                .map(|&choice| self.of(&self.map.components[choice]).x);
            let (left, right) = choices.fold((parent.x, parent.x), |(left, right), x| {
                (left.min(x), right.max(x))
            });
            let rect = Rect::new(left - 16.0, parent.y + DOT, right - left + 32.0, PIPE);
            self.svg.rect(
                rect,
                3.0,
                &Style::filled(self.colors.group, self.colors.line),
            );
        }
    }

    fn link(&mut self, link: &Link) {
        let [from, to] = [link.from, link.to].map(|end| self.of(&self.map.components[end]));
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let length = dx.hypot(dy);
        // on one place there is nothing to draw a line between
        if length < 1.0 {
            return;
        }
        // a user is a word, and lines end beside it
        let [before, after] = [link.from, link.to].map(|end| {
            let is_word = self.map.components[end].kind == Kind::Anchor;
            let room: f32 = if is_word { 14.0 } else { DOT };
            // between two that are close, some of the line has to be left
            let room = room.min(length / 4.0);
            (dx / length * room, dy / length * room)
        });
        let (from, to) = (from.moved(before.0, before.1), to.moved(-after.0, -after.1));
        let color = if link.is_flow {
            self.colors.series[0]
        } else {
            self.colors.line
        };
        let width = if link.is_flow { 3.0 } else { 1.4 };
        self.svg.line(from, to, &Style::line(color, width));
        for (is_there, tip, other) in [(link.flows.0, from, to), (link.flows.1, to, from)] {
            if is_there {
                self.svg.head(Head::Arrow, other, tip, &color.to_string());
            }
        }
        if !link.label.is_empty() {
            let middle = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
            // a short line would be covered
            let is_short = length < 30.0;
            let above = if is_short {
                link.label.size.height / 2.0 + 2.0 * DOT
            } else {
                0.0
            };
            let middle = middle.moved(0.0, -above);
            let ground = Style {
                fill: Some(self.colors.background.to_string()),
                ..Style::default()
            };
            let room = Rect::around(middle, link.label.size);
            self.bounds = self.bounds.with(room);
            self.front.rect(room, 0.0, &ground);
            self.front.label(&link.label, middle, &self.text);
        }
    }

    fn component(&mut self, component: &Component) {
        let at = self.of(component);
        let colors = self.colors;
        if let Some(later) = component.later {
            let later = self.at(later);
            let red = colors.series[6];
            let back = if later.x < at.x { -DOT } else { DOT };
            let style = Style::line(red, 1.6).dashed("5 4");
            self.svg
                .line(at.moved(back, 0.0), later.moved(-back, 0.0), &style);
            self.svg
                .head(Head::Arrow, at, later.moved(-back, 0.0), &red.to_string());
            self.svg
                .circle(later, DOT, &Style::filled(colors.background, red));
        }
        if component.kind == Kind::Anchor {
            self.write(
                &component.label,
                at.moved(0.0, -component.label.size.height / 2.0),
                Align::Middle,
            );
            return;
        }
        if let Some(source) = component.source {
            let outline = match source {
                Sourcing::Build => "M0 -17L16 11H-16Z",
                Sourcing::Buy => "M0 -17L17 0L0 17L-17 0Z",
                Sourcing::Outsource => "M-13 -13H13V13H-13Z",
                Sourcing::Market => "M-15 0A15 15 0 1 0 15 0A15 15 0 1 0 -15 0Z",
            };
            let style = Style::filled(colors.group, colors.node_line);
            self.front.path(outline, at, &style);
        }
        let dot = Style::filled(colors.background, colors.text);
        self.front.circle(at, DOT, &dot);
        if component.has_inertia {
            let bar = Rect::around(at.moved(DOT + 16.0, 0.0), Size::new(6.0, 26.0));
            self.front
                .rect(bar, 0.0, &Style::filled(colors.text, colors.text));
        }
        let (at, align) = match (component.offset, component.kind) {
            (Some(offset), _) => (at.moved(offset.x, offset.y), Align::Start),
            (None, Kind::Choice) => (at.moved(0.0, PIPE / 2.0 + 2.0), Align::Middle),
            _ => {
                // beside what is drawn around it
                let right = match (component.has_inertia, component.source) {
                    (true, _) => 28.0,
                    (_, Some(_)) => 18.0,
                    _ => 10.0,
                };
                let up = component.label.size.height + 6.0;
                (at.moved(right, -up), Align::Start)
            }
        };
        self.write(&component.label, at, align);
    }

    /// Notes, forces and annotations.
    fn texts(&mut self) {
        for (label, at) in &self.map.notes {
            self.write(
                &label.clone().in_look(|run| run.italic = true),
                self.at(*at),
                Align::Start,
            );
        }
        let node = Style::filled(self.colors.node, self.colors.node_line);
        for force in &self.map.forces {
            let at = self.at(force.at);
            let outline = if force.is_forward {
                "M0 -10H44V-18L66 0L44 18V10H0Z"
            } else {
                "M66 -10H22V-18L0 0L22 18V10H66Z"
            };
            self.front.path(outline, at, &node);
            self.bounds = self.bounds.with(Rect::new(at.x, at.y - 18.0, 66.0, 36.0));
            self.write(&force.label, at.moved(33.0, 20.0), Align::Middle);
        }
        let note = Style::filled(self.colors.note, self.colors.note_line);
        let annotations = &self.map.annotations;
        for annotation in annotations {
            for &place in &annotation.places {
                let at = self.at(place);
                let number = Label::plain(&annotation.number).bold();
                let radius = (number.size.width / 2.0 + 4.0).max(12.0);
                self.front.circle(at, radius, &note);
                self.front.label(&number, at, &self.text);
            }
        }
        let lines = annotations
            .iter()
            .filter(|annotation| !annotation.text.is_empty());
        let lines = lines.map(|annotation| {
            Label::plain(&format!("{}.", annotation.number)).beside(annotation.text.clone())
        });
        if let (Some(list), Some(label)) = (self.map.list, lines.reduce(Label::over)) {
            let at = self.at(list);
            let size = Size::new(label.size.width + 20.0, label.size.height + 14.0);
            // it stays on the map
            let within = |at: f32, size: f32, room: f32| at.min(room - size).max(0.0);
            let corner = Point::new(
                within(at.x, size.width, self.map.size.width),
                within(at.y, size.height, self.map.size.height),
            );
            self.front.rect(
                Rect::new(corner.x, corner.y, size.width, size.height),
                3.0,
                &note,
            );
            self.write(&label, corner.moved(10.0, 7.0), Align::Start);
        }
    }
}
