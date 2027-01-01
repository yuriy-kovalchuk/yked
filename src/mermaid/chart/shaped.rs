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
    pub ground: Ground,
    pub style: Style,
    pub group: Option<usize>,
}

/// Which of the theme's colours something is painted in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ground {
    #[default]
    Node,
    Note,
    /// What is not part of what is shown, only joined to it.
    Outside,
}

impl Ground {
    fn style(self, colors: &Colors) -> Style {
        match self {
            Self::Node => Style::filled(colors.node, colors.node_line),
            Self::Note => Style::filled(colors.note, colors.note_line),
            Self::Outside => Style::filled(colors.group, colors.group_line),
        }
    }
}

impl Shaped {
    pub fn new(
        label: Label,
        shape: &'static Shape,
        ground: Ground,
        style: Style,
        group: Option<usize>,
    ) -> Self {
        Self {
            label: style.dress(label),
            shape,
            ground,
            style,
            group,
        }
    }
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
        let style = self.ground.style(colors).with(&self.style);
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
