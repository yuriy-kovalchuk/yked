//! Drawing a Sankey diagram: bands first, then the nodes and their names over them.

use super::layout::{Layout, layout, values};
use super::{Paint, Sankey};
use crate::mermaid::geometry::{Point, Rect};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

/// The least room between two columns, and between a node and its name.
const COLUMN: f32 = 140.0;
const BESIDE: f32 = 6.0;

impl Diagram for Sankey {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let names = self.names();
        let tallest = names
            .iter()
            .map(|name| name.size.height)
            .fold(0.0, f32::max);
        let widest = names.iter().map(|name| name.size.width).fold(0.0, f32::max);
        let step = self.node_width + (widest + 50.0).max(COLUMN);
        let mut layout = layout(self, tallest, step);
        if layout.has_names_that_meet(&names) {
            let step = self.node_width + 2.0 * widest + 4.0 * BESIDE;
            layout = super::layout::layout(self, tallest, step);
        }
        let color = |node: usize| {
            let named = self.nodes[node].color.clone();
            named.unwrap_or_else(|| self.palette.color(node, colors))
        };
        let mut svg = Svg::default();
        for (index, (flow, &(out, into, width))) in self.flows.iter().zip(&layout.bands).enumerate()
        {
            let from = Point::new(layout.nodes[flow.from].right(), out);
            let to = Point::new(layout.nodes[flow.to].x, into);
            let paint = match &self.paint {
                Paint::Color(color) => color.clone(),
                Paint::Source => color(flow.from),
                Paint::Target => color(flow.to),
                Paint::Gradient => {
                    let (start, end) = (color(flow.from), color(flow.to));
                    svg.gradient(index, [(from, &start), (to, &end)])
                }
            };
            let style = Style {
                stroke: Some(paint),
                opacity: Some("0.45".to_string()),
                ..Style::line(colors.line, width.max(1.0))
            };
            let middle = (from.x + to.x) / 2.0;
            let way = format!(
                "M{:.1} {:.1}C{middle:.1} {:.1} {middle:.1} {:.1} {:.1} {:.1}",
                from.x, from.y, from.y, to.y, to.x, to.y
            );
            svg.path(&way, Point::default(), &style);
        }
        let mut bounds = Rect::new(0.0, 0.0, layout.size.width, 1.0);
        for (index, (rect, name)) in layout.nodes.iter().zip(&names).enumerate() {
            svg.rect(*rect, 0.0, &Style::in_color(&color(index), colors));
            let room = layout.room_of(index, name);
            let at = Point::new(room.x, room.y);
            svg.text(name, at, Align::Start, &colors.text.to_string());
            bounds = bounds.with(*rect).with(room);
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Layout {
    /// Whether the name of `node` is on its right: names stand towards the middle, where there
    /// is room.
    fn is_left(&self, node: usize) -> bool {
        self.nodes[node].center().x < self.size.width / 2.0
    }

    /// Where the name of `node` stands.
    fn room_of(&self, node: usize, name: &Label) -> Rect {
        let rect = self.nodes[node];
        let x = match self.is_left(node) {
            true => rect.right() + BESIDE,
            false => rect.x - BESIDE - name.size.width,
        };
        let y = rect.center().y - name.size.height / 2.0;
        Rect::new(x, y, name.size.width, name.size.height)
    }

    /// Whether a name from the left and one from the right are on each other.
    fn has_names_that_meet(&self, names: &[Label]) -> bool {
        let rooms = || {
            let rooms = names.iter().enumerate();
            rooms.map(|(node, name)| (self.is_left(node), self.room_of(node, name)))
        };
        let right: Vec<Rect> = rooms()
            .filter(|(is_left, _)| !is_left)
            .map(|it| it.1)
            .collect();
        let mut left = rooms().filter(|(is_left, _)| *is_left).map(|it| it.1);
        left.any(|a| {
            right
                .iter()
                .any(|b| a.right() > b.x && b.right() > a.x && a.bottom() > b.y && b.bottom() > a.y)
        })
    }
}

impl Sankey {
    /// The name of each node, over what goes through it.
    fn names(&self) -> Vec<Label> {
        let named = self.nodes.iter().zip(values(self));
        named
            .map(|(node, value)| {
                let lines = node.name.lines().map(Label::plain);
                let name = lines.reduce(Label::over).unwrap_or_default();
                let Some((before, after)) = &self.value else {
                    return name;
                };
                // as many digits as the sums of Mermaid have
                let value = (value * 100.0).round() / 100.0;
                name.over(Label::plain(&format!("{before}{value}{after}")))
            })
            .collect()
    }
}
