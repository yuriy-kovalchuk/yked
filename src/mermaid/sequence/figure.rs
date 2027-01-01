//! What stands at the head of a lifeline: a box, or a figure over its name.

use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Colors, Style, Svg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    Box,
    /// A stick figure.
    Person,
    Boundary,
    Control,
    Entity,
    Database,
    Collections,
    Queue,
}

/// The height of a figure that stands over its name.
const HEIGHT: f32 = 40.0;

impl Figure {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "participant" => Self::Box,
            "actor" => Self::Person,
            "boundary" => Self::Boundary,
            "control" => Self::Control,
            "entity" => Self::Entity,
            "database" => Self::Database,
            "collections" => Self::Collections,
            "queue" => Self::Queue,
            _ => return None,
        })
    }

    /// Whether its name stands inside it.
    fn holds_name(self) -> bool {
        matches!(self, Self::Box | Self::Collections | Self::Queue)
    }

    pub fn size_around(self, label: Size) -> Size {
        if self.holds_name() {
            Size::new(
                (label.width + 32.0).max(80.0),
                label.height.max(21.0) + 20.0,
            )
        } else {
            Size::new(label.width.max(50.0), label.height + HEIGHT + 6.0)
        }
    }

    pub fn draw(self, svg: &mut Svg, rect: Rect, label: &Label, colors: &Colors) {
        let style = Style::filled(colors.node, colors.node_line);
        let text = colors.text.to_string();
        if self.holds_name() {
            self.draw_around(svg, rect, &style);
            svg.label(label, rect.center(), &text);
            return;
        }
        let outline = match self {
            Self::Person => {
                "M-8 9a8 8 0 1 1 16 0a8 8 0 1 1 -16 0zM0 17v13M-15 22h30M0 30l-12 10M0 30l12 10"
            }
            Self::Boundary => "M-7 20a13 13 0 1 1 26 0a13 13 0 1 1 -26 0zM-20 7v26M-20 20h13",
            Self::Control => "M-14 22a14 14 0 1 1 28 0a14 14 0 1 1 -28 0zM-1 8l6 -5M-1 8l6 5",
            Self::Entity => "M-14 18a14 14 0 1 1 28 0a14 14 0 1 1 -28 0zM-14 37h28",
            _ => "M-16 8a16 5 0 0 1 32 0v24a16 5 0 0 1 -32 0zM-16 8a16 5 0 0 0 32 0",
        };
        svg.path(outline, Point::new(rect.center().x, rect.y), &style);
        let below = Point::new(rect.center().x, rect.bottom() - label.size.height / 2.0);
        svg.label(label, below, &text);
    }

    fn draw_around(self, svg: &mut Svg, rect: Rect, style: &Style) {
        match self {
            Self::Collections => {
                svg.rect(rect.moved(5.0, -5.0), 2.0, style);
                svg.rect(rect, 2.0, style);
            }
            Self::Queue => {
                let (width, height) = (rect.width - 12.0, rect.height);
                let half = height / 2.0;
                let outline = format!(
                    "M6 0h{width:.1}a6 {half:.1} 0 0 1 0 {height:.1}h-{width:.1}\
                     a6 {half:.1} 0 0 1 0 -{height:.1}zM{:.1} 0a6 {half:.1} 0 0 0 0 {height:.1}",
                    width + 6.0,
                );
                svg.path(&outline, Point::new(rect.x, rect.y), style);
            }
            _ => svg.rect(rect, 4.0, style),
        }
    }
}
