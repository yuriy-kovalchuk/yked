//! The list of what each colour of a chart stands for.

use super::geometry::{Point, Rect, Size};
use super::label::{LINE_HEIGHT, Label};
use super::svg::{Align, Colors, Style, Svg};

/// The side of a colour's square, and the room between it and its name.
const SQUARE: f32 = 16.0;
const BESIDE: f32 = 8.0;

pub struct Legend {
    /// Each name with its colour.
    rows: Vec<(Label, String)>,
}

impl Legend {
    pub fn new(rows: Vec<(Label, String)>) -> Self {
        Self { rows }
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn size(&self) -> Size {
        let widths = self.rows.iter().map(|(name, _)| name.size.width);
        Size::new(
            widths.fold(0.0, f32::max) + SQUARE + BESIDE,
            self.rows.iter().map(|(name, _)| height_of(name)).sum(),
        )
    }

    /// Draws it with its corner at `at`, and gives the room it takes.
    pub fn draw(&self, svg: &mut Svg, at: Point, colors: &Colors) -> Rect {
        let mut y = at.y;
        for (name, color) in &self.rows {
            let square = Rect::new(at.x, y + (LINE_HEIGHT - SQUARE) / 2.0, SQUARE, SQUARE);
            svg.rect(square, 2.0, &Style::in_color(color, colors));
            let text = Point::new(square.right() + BESIDE, y);
            svg.text(name, text, Align::Start, &colors.text.to_string());
            y += height_of(name);
        }
        let size = self.size();
        Rect::new(at.x, at.y, size.width, size.height)
    }
}

fn height_of(name: &Label) -> f32 {
    name.size.height.max(LINE_HEIGHT) + 4.0
}
