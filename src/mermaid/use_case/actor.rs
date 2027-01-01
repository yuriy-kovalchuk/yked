//! An actor: a little figure over its name.

use crate::mermaid::chart::Figure;
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Colors, Style, Svg};

const FIGURE: Size = Size::new(44.0, 62.0);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Look {
    /// Drawn in strokes.
    #[default]
    Stick,
    /// The outline of a body.
    Hollow,
    /// A filled one.
    Solid,
}

#[derive(Debug)]
pub struct Actor {
    pub label: Label,
    pub look: Look,
    pub is_business: bool,
    pub style: Style,
    pub group: Option<usize>,
}

impl Figure for Actor {
    fn size(&self) -> Size {
        let label = self.label.size;
        Size::new(
            label.width.max(FIGURE.width) + 8.0,
            FIGURE.height + 4.0 + label.height,
        )
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        let base = match self.look {
            Look::Solid => Style::filled(colors.line, colors.line),
            _ => Style::line(colors.text, 1.6),
        };
        let style = base.with(&self.style);
        let feet = Point::new(rect.center().x, rect.y + FIGURE.height);
        let body = match self.look {
            Look::Stick => "M0 -40V-20M-16 -32H16M0 -20L-14 -2M0 -20L14 -2",
            _ => "M-16 -2V-24A14 14 0 0 1 -2 -38H2A14 14 0 0 1 16 -24V-2Z",
        };
        svg.path(body, feet, &style);
        svg.circle(feet.moved(0.0, -50.0), 9.0, &style);
        if self.is_business {
            let slash = Style {
                fill: Some("none".to_string()),
                ..style.clone()
            };
            svg.path("M-3 -41.5L8.5 -53", feet, &slash);
        }
        let at = Point::new(feet.x, rect.bottom() - self.label.size.height / 2.0);
        // what a figure is filled with is not under its name
        let color = self.style.color.clone();
        svg.label(&self.label, at, &color.unwrap_or(colors.text.to_string()));
    }

    fn group(&self) -> Option<usize> {
        self.group
    }
}
