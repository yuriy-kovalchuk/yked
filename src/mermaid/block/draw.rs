//! Drawing a block diagram.

use super::layout::layout;
use super::{Blocks, Body};
use crate::mermaid::chart::{Figure, Target, line};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

impl Diagram for Blocks {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let places = layout(&self.blocks);
        let mut svg = Svg::default();
        for (block, &rect) in self.blocks.iter().zip(&places).skip(1) {
            match &block.body {
                Body::Space => {}
                Body::Shape(shape) => shape.draw(&mut svg, filled(shape, rect), colors),
                Body::Arrow(arrow) => arrow.draw(&mut svg, rect, colors),
                Body::Group(group) => {
                    let style = Style::filled(colors.group, colors.group_line).with(&group.style);
                    svg.rect(rect, 4.0, &style);
                    let at = Point::new(rect.center().x, rect.y + 8.0);
                    let color = group.style.text_color(colors);
                    svg.text(&group.title, at, Align::Middle, &color);
                }
            }
        }
        let mut bounds = places[0];
        for link in &self.links {
            let (Target::Node(from), Target::Node(to)) = (link.from, link.to) else {
                continue;
            };
            let (start, end) = (places[from].center(), places[to].center());
            if from == to {
                continue;
            }
            let corners = [from, to].map(|block| self.corners(block, places[block]));
            let ends = (&corners[0][..], &corners[1][..]);
            let texts = line::draw(&mut svg, link, vec![start, end], ends, colors);
            bounds = texts.into_iter().flatten().fold(bounds, Rect::with);
            let middle = between(places[from], places[to]);
            line::draw_text(&mut svg, link, middle, colors);
            bounds = bounds.with(Rect::around(middle, link.label.size));
        }
        Ok(svg.finish(bounds, colors))
    }
}

/// The room a shape takes of its block's: all, unless it is as high as it is wide.
fn filled(shape: &dyn Figure, rect: Rect) -> Rect {
    let size = shape.size();
    let is_round = (size.width - size.height).abs() < 0.01;
    if is_round {
        Rect::around(rect.center(), size)
    } else {
        rect
    }
}

/// The middle of the free part of the line between two blocks.
fn between(a: Rect, b: Rect) -> Point {
    let middle = |low: (f32, f32), high: (f32, f32)| {
        // where the blocks stand over each other, the middle of both
        if low.1 < high.0 {
            (low.1 + high.0) / 2.0
        } else {
            (low.0 + low.1 + high.0 + high.1) / 4.0
        }
    };
    let sorted = |a: (f32, f32), b: (f32, f32)| {
        if a.0 <= b.0 {
            middle(a, b)
        } else {
            middle(b, a)
        }
    };
    Point::new(
        sorted((a.x, a.right()), (b.x, b.right())),
        sorted((a.y, a.bottom()), (b.y, b.bottom())),
    )
}

impl Blocks {
    /// The corners lines to a block stop at.
    fn corners(&self, index: usize, rect: Rect) -> Vec<Point> {
        let (rect, corners) = match &self.blocks[index].body {
            Body::Arrow(arrow) => return arrow.corners(rect),
            Body::Shape(shape) => {
                let rect = filled(shape, rect);
                (rect, shape.border(Size::new(rect.width, rect.height)))
            }
            Body::Space | Body::Group(_) => {
                let (w, h) = (rect.width / 2.0, rect.height / 2.0);
                let corners = [(-w, -h), (w, -h), (w, h), (-w, h)];
                (rect, corners.map(|(x, y)| Point::new(x, y)).to_vec())
            }
        };
        let center = rect.center();
        corners
            .iter()
            .map(|corner| corner.moved(center.x, center.y))
            .collect()
    }
}
