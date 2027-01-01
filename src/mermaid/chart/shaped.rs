//! A box that is one of Mermaid's shapes with a text in it.

use super::Figure;
use super::embedded::Embedded;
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
    /// What is under its text.
    pub embedded: Option<Embedded>,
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
            embedded: None,
            group,
        }
    }

    /// The room its text and what is under that take.
    fn contents(&self) -> Size {
        let text = self.label.size;
        match &self.embedded {
            None => text,
            Some(Embedded { size, .. }) => {
                Size::new(text.width.max(size.width), text.height + size.height)
            }
        }
    }
}

impl Figure for Shaped {
    fn size(&self) -> Size {
        self.shape.size_around(self.contents())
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
            let mut at = rect.center().moved(0.0, outline.label_shift);
            if let Some(Embedded { diagram, size }) = &self.embedded {
                // one that could be measured can be drawn
                if let Ok(drawing) = diagram.draw(colors) {
                    let top = at.y + (self.label.size.height - size.height) / 2.0;
                    svg.embed(&drawing, Point::new(at.x - size.width / 2.0, top));
                }
                at.y -= size.height / 2.0;
            }
            svg.label(&self.label, at, &self.style.text_color(colors));
        }
    }

    fn group(&self) -> Option<usize> {
        self.group
    }
}
