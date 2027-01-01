//! Drawing a Sankey diagram: bands first, then the nodes and their names over them.

use super::layout::{layout, values};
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
        let layout = layout(self, tallest, step);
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
            // names stand towards the middle, where there is room
            let is_left = rect.center().x < layout.size.width / 2.0;
            let x = match is_left {
                true => rect.right() + BESIDE,
                false => rect.x - BESIDE - name.size.width,
            };
            let at = Point::new(x, rect.center().y - name.size.height / 2.0);
            svg.text(name, at, Align::Start, &colors.text.to_string());
            let size = name.size;
            bounds = bounds
                .with(*rect)
                .with(Rect::new(at.x, at.y, size.width, size.height));
        }
        Ok(svg.finish(bounds, colors))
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
