//! Drawing an event model: a column for each frame, and a lane for each row of them.

use super::{EventModel, Frame, Kind};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Head, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

const GAP: f32 = 36.0;
const PADDING: f32 = 22.0;

impl Frame {
    fn size(&self) -> Size {
        let (name, data) = (self.name.size, self.data.size);
        let between = if self.data.is_empty() { 0.0 } else { 8.0 };
        let width = (name.width.max(data.width) + 24.0).max(90.0);
        Size::new(width, name.height + between + data.height + 20.0)
    }

    fn style(&self, colors: &Colors) -> Style {
        let color = match self.kind {
            Kind::Screen | Kind::Processor => {
                return Style::filled(colors.node, colors.node_line);
            }
            Kind::Command => colors.series[0],
            Kind::ReadModel => colors.series[1],
            Kind::Event => colors.series[4],
        };
        Style::in_color(&color.to_string(), colors)
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        let style = self.style(colors);
        svg.rect(rect, 4.0, &style);
        let text = style.text_color(colors);
        let top = Point::new(rect.center().x, rect.y + 10.0);
        svg.text(&self.name, top, Align::Middle, &text);
        let data = Point::new(rect.x + 12.0, top.y + self.name.size.height + 8.0);
        svg.text(&self.data, data, Align::Start, &text);
    }
}

impl Diagram for EventModel {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let names: Vec<Label> = self
            .lanes
            .iter()
            .map(|lane| {
                let title = Label::new(lane.row.title(), 130.0);
                let namespace = Label::new(&lane.namespace, 130.0);
                if namespace.is_empty() {
                    title.bold()
                } else {
                    namespace.bold().over(title)
                }
            })
            .collect();
        let left = names.iter().map(|name| name.size.width).fold(0.0, f32::max) + 32.0;
        let mut heights: Vec<f32> = names.iter().map(|name| name.size.height).collect();
        let sizes: Vec<Size> = self.frames.iter().map(Frame::size).collect();
        for (frame, size) in self.frames.iter().zip(&sizes) {
            heights[frame.lane] = heights[frame.lane].max(size.height);
        }
        let mut y = 0.0;
        let mut middles = Vec::new();
        for height in &heights {
            let whole = height + 2.0 * PADDING;
            middles.push((y, y + whole / 2.0, whole));
            y += whole;
        }
        let mut x = left + GAP / 2.0;
        let mut places = Vec::new();
        for (frame, size) in self.frames.iter().zip(&sizes) {
            let center = Point::new(x + size.width / 2.0, middles[frame.lane].1);
            places.push(Rect::around(center, *size));
            x += size.width + GAP;
        }
        let width = x - GAP / 2.0;
        let mut svg = Svg::default();
        for (name, &(top, middle, height)) in names.iter().zip(&middles) {
            let style = Style::filled(colors.group, colors.group_line);
            svg.rect(Rect::new(0.0, top, width, height), 0.0, &style);
            let at = Point::new(left / 2.0, middle);
            svg.label(name, at, &colors.text.to_string());
        }
        for &(from, to) in &self.links {
            draw_link(&mut svg, places[from], places[to], colors);
        }
        for (frame, &rect) in self.frames.iter().zip(&places) {
            frame.draw(&mut svg, rect, colors);
        }
        let bounds = Rect::new(0.0, 0.0, width.max(1.0), y.max(1.0));
        Ok(svg.finish(bounds, colors))
    }
}

/// A curve between the sides that face each other.
fn draw_link(svg: &mut Svg, from: Rect, to: Rect, colors: &Colors) {
    let (start, end, bend) = if from.bottom() <= to.y {
        let (start, end) = (
            Point::new(from.center().x, from.bottom()),
            Point::new(to.center().x, to.y),
        );
        (start, end, Point::new(0.0, (end.y - start.y) / 2.0))
    } else if to.bottom() <= from.y {
        let (start, end) = (
            Point::new(from.center().x, from.y),
            Point::new(to.center().x, to.bottom()),
        );
        (start, end, Point::new(0.0, (end.y - start.y) / 2.0))
    } else if from.x <= to.x {
        let (start, end) = (
            Point::new(from.right(), from.center().y),
            Point::new(to.x, to.center().y),
        );
        (start, end, Point::new((end.x - start.x) / 2.0, 0.0))
    } else {
        let (start, end) = (
            Point::new(from.x, from.center().y),
            Point::new(to.right(), to.center().y),
        );
        (start, end, Point::new((end.x - start.x) / 2.0, 0.0))
    };
    let (a, b) = (start.moved(bend.x, bend.y), end.moved(-bend.x, -bend.y));
    let curve = format!(
        "M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
        start.x, start.y, a.x, a.y, b.x, b.y, end.x, end.y
    );
    svg.path(&curve, Point::default(), &Style::line(colors.line, 1.8));
    svg.head(Head::Arrow, b, end, &colors.line.to_string());
}
