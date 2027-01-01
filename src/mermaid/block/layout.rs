//! Where the blocks go: in columns of one width, each row as high as its highest block.

use super::{Block, Body, Group};
use crate::mermaid::geometry::{Point, Rect, Size};

/// Between two blocks, and between the edge of one and those in it.
const GAP: f32 = 16.0;
const PADDING: f32 = 14.0;
/// The least height of a row: that of a box with one line of text.
const ROW: f32 = 43.0;

/// The place of each block.
pub fn layout(blocks: &[Block]) -> Vec<Rect> {
    let mut sizes = vec![Size::default(); blocks.len()];
    // those in a block come after it
    for index in (0..blocks.len()).rev() {
        sizes[index] = match &blocks[index].body {
            Body::Group(group) => Grid::of(group, blocks, &sizes).size(group),
            body => body.size(),
        };
    }
    let mut places = vec![Rect::default(); blocks.len()];
    places[0] = Rect::new(0.0, 0.0, sizes[0].width, sizes[0].height);
    for (index, block) in blocks.iter().enumerate() {
        if let Body::Group(group) = &block.body {
            let grid = Grid::of(group, blocks, &sizes);
            grid.place(group, places[index], &mut places);
        }
    }
    places
}

/// The columns and rows in a block.
struct Grid {
    columns: usize,
    width: f32,
    rows: Vec<f32>,
    /// The first column, the row and the columns of each child.
    cells: Vec<(usize, usize, usize)>,
}

impl Grid {
    fn of(group: &Group, blocks: &[Block], sizes: &[Size]) -> Self {
        let span = |child: usize| blocks[child].span;
        let all = group.children.iter().map(|&child| span(child)).sum();
        let columns = group.columns.unwrap_or(all).max(1);
        let mut grid = Self {
            columns,
            width: 0.0,
            rows: Vec::new(),
            cells: Vec::new(),
        };
        let mut column = 0;
        for &child in &group.children {
            let span = span(child).min(columns);
            if column + span > columns {
                column = 0;
            }
            if column == 0 {
                grid.rows.push(ROW);
            }
            let row = grid.rows.len() - 1;
            grid.cells.push((column, row, span));
            let size = sizes[child];
            let width = (size.width - (span as f32 - 1.0) * GAP) / span as f32;
            grid.width = grid.width.max(width);
            grid.rows[row] = grid.rows[row].max(size.height);
            column = (column + span) % columns;
        }
        grid
    }

    /// The room above the rows.
    fn top(group: &Group) -> f32 {
        PADDING + group.title.size.height
    }

    fn size(&self, group: &Group) -> Size {
        let gaps = |count: usize| count.saturating_sub(1) as f32 * GAP;
        Size::new(
            (self.columns as f32 * self.width + gaps(self.columns)).max(group.title.size.width)
                + 2.0 * PADDING,
            self.rows.iter().sum::<f32>() + gaps(self.rows.len()) + Self::top(group) + PADDING,
        )
    }

    /// Puts the children in `room`, which can be larger than what they need.
    fn place(&self, group: &Group, room: Rect, places: &mut [Rect]) {
        let needed = self.size(group);
        let wider = (room.width - needed.width).max(0.0) / self.columns as f32;
        let least = (needed.width - 2.0 * PADDING + GAP) / self.columns as f32;
        let step = least + wider;
        let higher = (room.height - needed.height).max(0.0) / self.rows.len().max(1) as f32;
        let mut tops = Vec::new();
        let mut y = room.y + Self::top(group);
        for height in &self.rows {
            tops.push(y);
            y += height + higher + GAP;
        }
        for (&child, &(column, row, span)) in group.children.iter().zip(&self.cells) {
            let corner = Point::new(room.x + PADDING + column as f32 * step, tops[row]);
            let width = span as f32 * step - GAP;
            places[child] = Rect::new(corner.x, corner.y, width, self.rows[row] + higher);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::block::read;
    use crate::mermaid::source::Source;

    #[test]
    fn blocks_fill_their_columns_and_go_on_in_the_next_row() {
        let text = "block\ncolumns 3\na b:2\nspace:2 c\nblock:g:3\nd e\nend";
        let blocks = read(&Source::read(text)).unwrap().blocks;
        let places = layout(&blocks);
        let [root, a, b, space, c, g, d, e] = places[..] else {
            panic!("{places:?}")
        };
        let is_near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(a.y == b.y && is_near(a.right() + GAP, b.x));
        assert!(is_near(b.width, 2.0 * a.width + GAP) && is_near(space.width, b.width));
        assert!(c.y > a.y && is_near(c.x, a.x + 2.0 * (a.width + GAP)));
        assert!(is_near(g.width, root.width - 2.0 * PADDING) && g.y > c.y);
        assert!(
            d.y == e.y && is_near(d.x, g.x + PADDING) && is_near(e.right(), g.right() - PADDING)
        );
    }
}
