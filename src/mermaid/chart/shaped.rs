//! A box that is one of Mermaid's shapes with a text in it.

use super::Figure;
use super::shape::{Paint, Shape};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Colors, Style, Svg};

#[derive(Debug)]
pub struct Shaped {
    pub label: Label,
    pub shape: &'static Shape,
    pub style: Style,
    pub group: Option<usize>,
}

impl Figure for Shaped {
    fn size(&self) -> Size {
        self.shape.size_around(self.label.size)
    }

    fn border(&self, size: Size) -> Vec<Point> {
        self.shape.outline(size).border
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        let outline = self.shape.outline(Size::new(rect.width, rect.height));
        let style = Style::filled(colors.node, colors.node_line).with(&self.style);
        let line = Style {
            fill: Some("none".to_string()),
            ..style.clone()
        };
        let solid = Style {
            fill: style.stroke.clone(),
            ..style.clone()
        };
        for (paint, path) in &outline.parts {
            let style = match paint {
                Paint::Filled => &style,
                Paint::Line => &line,
                Paint::Solid => &solid,
            };
            svg.path(path, rect.center(), style);
        }
        if !self.shape.is_wordless() {
            let at = rect.center().moved(0.0, outline.label_shift);
            svg.label(&self.label, at, &self.style.text_color(colors));
        }
    }

    fn group(&self) -> Option<usize> {
        self.group
    }
}
