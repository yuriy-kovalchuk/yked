//! A block that is an arrow, which can point to several sides.

use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Colors, Style, Svg};

/// How long its head is, and how far that goes out beside its body.
const HEAD: f32 = 20.0;
const WING: f32 = 9.0;

#[derive(Debug, Default)]
pub struct Arrow {
    pub label: Label,
    pub ways: Ways,
    pub style: Style,
}

/// The sides it points to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ways {
    pub up: bool,
    pub right: bool,
    pub down: bool,
    pub left: bool,
}

impl Ways {
    /// Reads `right, down`, `x` or `y`.
    pub fn read(text: &str) -> Self {
        let mut ways = Self::default();
        for word in text.split(',').map(str::trim) {
            ways.up |= matches!(word, "up" | "y");
            ways.down |= matches!(word, "down" | "y");
            ways.left |= matches!(word, "left" | "x");
            ways.right |= matches!(word, "right" | "x");
        }
        ways
    }
}

/// How far its body is from each edge of its room.
struct Insets {
    top: f32,
    right: f32,
    bottom: f32,
    left: f32,
    wing: f32,
}

impl Arrow {
    fn insets(&self) -> Insets {
        let Ways {
            up,
            right,
            down,
            left,
        } = self.ways;
        let (is_upright, is_sideways) = (up || down, left || right);
        // heads on two sides of a corner would meet
        let wing = if is_upright && is_sideways { 0.0 } else { WING };
        let side = |is_head: bool, is_along: bool| match (is_head, is_along) {
            (true, _) => HEAD,
            (_, true) => 0.0,
            _ => wing,
        };
        Insets {
            top: side(up, is_upright || !is_sideways),
            bottom: side(down, is_upright || !is_sideways),
            left: side(left, is_sideways || !is_upright),
            right: side(right, is_sideways || !is_upright),
            wing,
        }
    }

    pub fn size(&self) -> Size {
        let insets = self.insets();
        Size::new(
            self.label.size.width.max(20.0) + 16.0 + insets.left + insets.right,
            self.label.size.height.max(20.0) + 10.0 + insets.top + insets.bottom,
        )
    }

    /// Its body in `rect`.
    fn body(&self, rect: Rect) -> Rect {
        let insets = self.insets();
        let (left, top) = (rect.x + insets.left, rect.y + insets.top);
        let corner = Point::new(rect.right() - insets.right, rect.bottom() - insets.bottom);
        Rect::between(Point::new(left, top), corner)
    }

    pub fn corners(&self, rect: Rect) -> Vec<Point> {
        let (body, wing) = (self.body(rect), self.insets().wing);
        let (left, top, right, bottom) = (body.x, body.y, body.right(), body.bottom());
        let center = body.center();
        let mut corners = vec![(left, top)];
        if self.ways.up {
            corners.extend([(left - wing, top), (center.x, rect.y), (right + wing, top)]);
        }
        corners.push((right, top));
        if self.ways.right {
            corners.extend([
                (right, top - wing),
                (rect.right(), center.y),
                (right, bottom + wing),
            ]);
        }
        corners.push((right, bottom));
        if self.ways.down {
            let tip = (center.x, rect.bottom());
            corners.extend([(right + wing, bottom), tip, (left - wing, bottom)]);
        }
        corners.push((left, bottom));
        if self.ways.left {
            corners.extend([
                (left, bottom + wing),
                (rect.x, center.y),
                (left, top - wing),
            ]);
        }
        corners.into_iter().map(|(x, y)| Point::new(x, y)).collect()
    }

    pub fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        let mut corners = self.corners(rect);
        corners.push(corners[0]);
        let style = Style::filled(colors.node, colors.node_line).with(&self.style);
        svg.polyline(&corners, &style);
        let color = self.style.text_color(colors);
        svg.label(&self.label, self.body(rect).center(), &color);
    }
}
