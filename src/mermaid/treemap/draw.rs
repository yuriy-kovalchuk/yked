//! Drawing a treemap: each rectangle under its name, with what is in it inside.

use super::squares::squares;
use super::{Node, Treemap};
use crate::mermaid::geometry::{Point, Rect};
use crate::mermaid::label::{LINE_HEIGHT, Label};
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

const ROOM: Rect = Rect::new(0.0, 0.0, 900.0, 500.0);
const GAP: f32 = 4.0;
/// The room of a section's name.
const HEAD: f32 = LINE_HEIGHT + 6.0;

impl Diagram for Treemap {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let roots: Vec<usize> = (0..self.nodes.len())
            .filter(|&index| self.nodes[index].parent.is_none())
            .collect();
        // what is told apart by colour: the roots, or what is in the only one
        let parts = match roots[..] {
            [root] => &self.nodes[root].children,
            _ => &roots,
        };
        let mut place: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for (index, &part) in parts.iter().enumerate() {
            place[part] = Some(index);
        }
        let mut left = self.placed(&roots, ROOM);
        while let Some((index, rect)) = left.pop() {
            if rect.width < 1.0 || rect.height < 1.0 {
                continue;
            }
            let node = &self.nodes[index];
            // what is in a part has its colour
            let around = node.parent.and_then(|parent| place[parent]);
            place[index] = place[index].or(around);
            let fill = self.palette.color(place[index].unwrap_or(0), colors);
            if node.is_leaf {
                self.draw_leaf(&mut svg, node, rect, &fill, colors);
                continue;
            }
            self.draw_section(&mut svg, node, rect, &fill, colors);
            let inside = Rect::new(
                rect.x + GAP,
                rect.y + HEAD,
                (rect.width - 2.0 * GAP).max(0.0),
                (rect.height - HEAD - GAP).max(0.0),
            );
            left.extend(self.placed(&node.children, inside));
        }
        Ok(svg.finish(ROOM, colors))
    }
}

impl Treemap {
    /// The rectangles of `nodes` in `room`, a little apart.
    fn placed(&self, nodes: &[usize], room: Rect) -> Vec<(usize, Rect)> {
        let values: Vec<f64> = nodes.iter().map(|&node| self.nodes[node].value).collect();
        let apart = |rect: Rect| {
            let gap = (GAP / 2.0).min(rect.width / 4.0).min(rect.height / 4.0);
            Rect::new(
                rect.x + gap,
                rect.y + gap,
                rect.width - 2.0 * gap,
                rect.height - 2.0 * gap,
            )
        };
        let parts = squares(&values, room).into_iter().map(apart);
        nodes.iter().copied().zip(parts).collect()
    }

    fn value_of(&self, node: &Node) -> Label {
        let text = self
            .format
            .as_ref()
            .map(|format| format.written(node.value));
        Label::plain(&text.unwrap_or_default())
    }

    /// A rectangle with its name at the top, and what is in it altogether.
    fn draw_section(&self, svg: &mut Svg, node: &Node, rect: Rect, fill: &str, colors: &Colors) {
        let back = Style {
            fill: Some(fill.to_string()),
            opacity: Some("0.2".to_string()),
            ..Style::default()
        };
        let edge = Style::line(colors.group_line, 1.0);
        svg.rect(rect, 3.0, &back);
        svg.rect(rect, 3.0, &edge.with(&node.style));
        if rect.height < HEAD {
            return;
        }
        let color = node.style.text_color(colors);
        let value = self.value_of(node);
        let y = rect.y + (HEAD - LINE_HEIGHT) / 2.0;
        let room = rect.width - 2.0 * GAP;
        let has_value = value.size.width + 60.0 < room;
        let taken = if has_value {
            value.size.width + 10.0
        } else {
            0.0
        };
        let name = Label::plain(&node.name).bold().shortened(room - taken);
        svg.text(
            &name,
            Point::new(rect.x + GAP + 2.0, y),
            Align::Start,
            &color,
        );
        if has_value {
            let x = rect.right() - GAP - 2.0 - value.size.width;
            svg.text(&value, Point::new(x, y), Align::Start, &color);
        }
    }

    /// A rectangle with its name and its value, as far as it has room for them.
    fn draw_leaf(&self, svg: &mut Svg, node: &Node, rect: Rect, fill: &str, colors: &Colors) {
        let style = Style::in_color(fill, colors).with(&node.style);
        svg.rect(rect, 3.0, &style);
        let room = rect.width - 2.0 * GAP;
        if rect.height < LINE_HEIGHT {
            return;
        }
        let name = Label::new(&node.name, room.max(1.0));
        let fits = name.size.width <= room && name.size.height <= rect.height;
        let name = match fits {
            true => name,
            false => Label::plain(&node.name).shortened(room),
        };
        let value = self.value_of(node);
        let has_value = value.size.width <= room
            && name.size.height + value.size.height + GAP <= rect.height
            && !name.is_empty();
        let label = if has_value { name.over(value) } else { name };
        svg.label(&label, rect.center(), &style.text_color(colors));
    }
}
