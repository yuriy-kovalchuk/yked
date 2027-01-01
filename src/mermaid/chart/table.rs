//! A box with a title and rows under it: a class with its members, an entity with its attributes.

use super::Figure;
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::{LINE_HEIGHT, Label};
use crate::mermaid::svg::{Align, Colors, Style, Svg};

/// Beside the texts, and above and under the title and each section.
const SIDE: f32 = 12.0;
const ABOVE: f32 = 7.0;

/// Cells in rows, every column as wide as its widest cell.
#[derive(Debug)]
pub struct Section {
    rows: Vec<Vec<Label>>,
    widths: Vec<f32>,
}

impl Section {
    pub fn new(rows: Vec<Vec<Label>>) -> Self {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let width_of = |column: usize| {
            let cells = rows.iter().filter_map(|row| row.get(column));
            cells.map(|cell| cell.size.width).fold(0.0, f32::max) + 2.0 * SIDE
        };
        Self {
            widths: (0..columns).map(width_of).collect(),
            rows,
        }
    }

    fn size(&self) -> Size {
        let height: f32 = self.rows.iter().map(|row| height_of(row)).sum();
        Size::new(self.widths.iter().sum(), height + 2.0 * ABOVE)
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, line: &Style, color: &str) {
        let mut x = rect.x;
        for width in &self.widths {
            if x > rect.x {
                svg.line(Point::new(x, rect.y), Point::new(x, rect.bottom()), line);
            }
            x += width;
        }
        let mut y = rect.y + ABOVE;
        for row in &self.rows {
            let mut x = rect.x + SIDE;
            for (cell, width) in row.iter().zip(&self.widths) {
                svg.text(cell, Point::new(x, y), Align::Start, color);
                x += width;
            }
            y += height_of(row);
        }
    }
}

fn height_of(row: &[Label]) -> f32 {
    row.iter()
        .map(|cell| cell.size.height)
        .fold(LINE_HEIGHT, f32::max)
}

#[derive(Debug)]
pub struct Table {
    title: Label,
    sections: Vec<Section>,
    style: Style,
    group: Option<usize>,
    size: Size,
}

impl Table {
    pub fn new(title: Label, sections: Vec<Section>, style: Style, group: Option<usize>) -> Self {
        let title = style.dress(title);
        let sizes: Vec<Size> = sections.iter().map(Section::size).collect();
        let size = Size::new(
            sizes
                .iter()
                .map(|size| size.width)
                .fold((title.size.width + 2.0 * SIDE).max(70.0), f32::max),
            title_height(&title) + sizes.iter().map(|size| size.height).sum::<f32>(),
        );
        Self {
            title,
            sections,
            style,
            group,
            size,
        }
    }
}

fn title_height(title: &Label) -> f32 {
    title.size.height.max(LINE_HEIGHT) + 2.0 * ABOVE
}

impl Figure for Table {
    fn size(&self) -> Size {
        self.size
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        let style = Style::filled(colors.node, colors.node_line).with(&self.style);
        let color = self.style.text_color(colors);
        let line = Style {
            fill: None,
            dash: None,
            width: None,
            ..style.clone()
        };
        svg.rect(rect, 3.0, &style);
        let mut y = rect.y + title_height(&self.title);
        let middle = Point::new(rect.center().x, (rect.y + y) / 2.0);
        svg.label(&self.title, middle, &color);
        for section in &self.sections {
            svg.line(Point::new(rect.x, y), Point::new(rect.right(), y), &line);
            let height = section.size().height;
            section.draw(svg, Rect::new(rect.x, y, rect.width, height), &line, &color);
            y += height;
        }
    }

    fn group(&self) -> Option<usize> {
        self.group
    }
}
