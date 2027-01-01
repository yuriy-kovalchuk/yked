//! Where services go. What is directly in a group stands in the cells of a grid: an edge that
//! leaves one on its right and enters the other on its left puts them side by side. A group is
//! arranged by itself first, and then takes one cell of the grid around it.

use std::collections::{HashMap, VecDeque};

use super::{Architecture, Kind};
use crate::mermaid::geometry::{Point, Rect};

/// The side of a service's tile.
pub const TILE: f32 = 64.0;
/// Between a group's edge and what is in it, and between two cells.
const PADDING: f32 = 24.0;
const GAP: f32 = 56.0;
/// How many parts that nothing joins stand in a row.
const IN_ROW: usize = 4;

/// The room of something around the point its lines lead to.
#[derive(Debug, Clone, Copy, Default)]
struct Room {
    /// To its left and to its right.
    beside: f32,
    above: f32,
    below: f32,
}

type Cell = (i32, i32);

/// The rectangle of every item, and the point in it that its lines lead to.
#[derive(Debug)]
pub struct Places {
    pub rects: Vec<Rect>,
    pub centers: Vec<Point>,
}

impl Architecture {
    /// The groups around an item, the innermost first.
    pub fn around(&self, item: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.items[item].parent, |&group| self.items[group].parent)
    }

    pub fn places(&self) -> Places {
        let count = self.items.len();
        let mut placer = Placer {
            steps: self.steps(),
            members: vec![Vec::new(); count + 1],
            rooms: vec![Room::default(); count],
            offsets: vec![Point::default(); count],
            widest: self
                .edges
                .iter()
                .map(|edge| edge.label.size.width)
                .fold(0.0, f32::max),
            chart: self,
        };
        for (index, item) in self.items.iter().enumerate() {
            // those on the whole drawing come last
            placer.members[item.parent.unwrap_or(count)].push(index);
        }
        placer.arrange(count);
        let mut places = Places {
            rects: vec![Rect::default(); count],
            centers: vec![Point::default(); count],
        };
        // from the outside in
        let mut left = placer.members[count].clone();
        while let Some(item) = left.pop() {
            let parent = self.items[item].parent;
            let corner = parent.map_or(Point::default(), |group| {
                let rect = places.rects[group];
                Point::new(rect.x, rect.y)
            });
            let center = placer.offsets[item].moved(corner.x, corner.y);
            let Room {
                beside,
                above,
                below,
            } = placer.rooms[item];
            places.centers[item] = center;
            let (x, y) = (center.x - beside, center.y - above);
            places.rects[item] = Rect::new(x, y, 2.0 * beside, above + below);
            left.extend(&placer.members[item]);
        }
        places
    }

    /// For each item the steps to those it has to stand beside, the ones that are asked for by
    /// `align` first. An edge between two groups is between what stands in the same one.
    fn steps(&self) -> Vec<Vec<(usize, Cell)>> {
        let mut steps = vec![Vec::new(); self.items.len()];
        let mut keep = |a: usize, b: usize, (dx, dy): Cell| {
            if let Some((a, b)) = self.siblings(a, b) {
                steps[a].push((b, (dx, dy)));
                steps[b].push((a, (-dx, -dy)));
            }
        };
        for aligned in &self.aligned {
            for pair in aligned.items.windows(2) {
                keep(
                    pair[0],
                    pair[1],
                    if aligned.is_row { (1, 0) } else { (0, 1) },
                );
            }
        }
        for edge in &self.edges {
            let [a, b] = edge.ends;
            let (out, back) = (a.side.out(), b.side.out());
            let step = match ((out.0 - back.0).signum(), (out.1 - back.1).signum()) {
                // from one side to the same one
                (0, 0) => (out.1.abs(), out.0.abs()),
                step => step,
            };
            keep(a.item, b.item, step);
        }
        steps
    }

    /// The two of the same group that `a` and `b` are or are in; `None` when that is one.
    fn siblings(&self, a: usize, b: usize) -> Option<(usize, usize)> {
        let path = |item: usize| {
            let mut path: Vec<usize> = std::iter::once(item).chain(self.around(item)).collect();
            path.reverse();
            path
        };
        let (a, b) = (path(a), path(b));
        a.into_iter().zip(b).find(|(a, b)| a != b)
    }
}

struct Placer<'a> {
    chart: &'a Architecture,
    steps: Vec<Vec<(usize, Cell)>>,
    /// What is directly in each group, and last what is in none.
    members: Vec<Vec<usize>>,
    rooms: Vec<Room>,
    /// Each item's point from the corner of its group.
    offsets: Vec<Point>,
    /// The width of the widest text on an edge.
    widest: f32,
}

impl Placer<'_> {
    /// Arranges what is in `group`, and gives the room that takes.
    fn arrange(&mut self, group: usize) -> (f32, f32) {
        for member in self.members[group].clone() {
            self.rooms[member] = match &self.chart.items[member].kind {
                Kind::Junction => Room {
                    beside: 6.0,
                    above: 6.0,
                    below: 6.0,
                },
                Kind::Service { label, .. } => {
                    let text = if label.is_empty() {
                        0.0
                    } else {
                        label.size.height + 4.0
                    };
                    Room {
                        beside: label.size.width.max(TILE) / 2.0,
                        above: TILE / 2.0,
                        below: TILE / 2.0 + text,
                    }
                }
                Kind::Group { label, .. } => {
                    let (width, height) = self.arrange(member);
                    // the title is behind a small icon
                    let width = width.max(label.size.width + 64.0);
                    let half = height / 2.0;
                    Room {
                        beside: width / 2.0,
                        above: half,
                        below: half,
                    }
                }
            };
        }
        let cells = self.cells(&self.members[group]);
        let title = match self.chart.items.get(group).map(|item| &item.kind) {
            Some(Kind::Group { label, .. }) => label.size.height.max(21.0),
            _ => 0.0,
        };
        self.measure(&cells, PADDING + title)
    }

    /// The cell of each of `members`: each part whose members are joined is laid out from its
    /// first one on, and the parts stand beside each other.
    fn cells(&self, members: &[usize]) -> Vec<(usize, Cell)> {
        let mut cells = Vec::new();
        let mut is_placed = vec![false; self.chart.items.len()];
        let (mut column, mut row, mut next_row, mut in_row) = (0, 0, 0, 0);
        for &first in members {
            if is_placed[first] {
                continue;
            }
            let part = self.part(first, &mut is_placed);
            let low = |of: fn(Cell) -> i32| part.iter().map(|&(_, cell)| of(cell)).min();
            let high = |of: fn(Cell) -> i32| part.iter().map(|&(_, cell)| of(cell)).max();
            let (left, top) = (low(|c| c.0).unwrap_or(0), low(|c| c.1).unwrap_or(0));
            let (right, bottom) = (high(|c| c.0).unwrap_or(0), high(|c| c.1).unwrap_or(0));
            if in_row == IN_ROW {
                (column, row, in_row) = (0, next_row, 0);
            }
            let moved = |(x, y): Cell| (x - left + column, y - top + row);
            cells.extend(part.iter().map(|&(item, cell)| (item, moved(cell))));
            column += right - left + 1;
            next_row = next_row.max(row + bottom - top + 1);
            in_row += 1;
        }
        cells
    }

    fn part(&self, first: usize, is_placed: &mut [bool]) -> Vec<(usize, Cell)> {
        let mut cells = vec![(first, (0, 0))];
        let mut taken: HashMap<Cell, usize> = HashMap::from([((0, 0), first)]);
        is_placed[first] = true;
        let mut left = VecDeque::from([(first, (0, 0))]);
        while let Some((item, (x, y))) = left.pop_front() {
            for &(other, (dx, dy)) in &self.steps[item] {
                if std::mem::replace(&mut is_placed[other], true) {
                    continue;
                }
                let wanted = (x + dx, y + dy);
                // where another stands already, the nearest free cell across the edge
                let across = if dy == 0 { (0, 1) } else { (1, 0) };
                let tries = (0..).flat_map(|far: i32| [far, -far]);
                let mut tries =
                    tries.map(|far| (wanted.0 + far * across.0, wanted.1 + far * across.1));
                let cell = tries
                    .find(|cell| !taken.contains_key(cell))
                    .unwrap_or(wanted);
                taken.insert(cell, other);
                cells.push((other, cell));
                left.push_back((other, cell));
            }
        }
        cells
    }

    /// Makes columns and rows as large as what is in them, and puts that there.
    fn measure(&mut self, cells: &[(usize, Cell)], top: f32) -> (f32, f32) {
        let count = |of: fn(Cell) -> i32| {
            let last = cells.iter().map(|&(_, cell)| of(cell)).max();
            last.map_or(0, |last| last as usize + 1)
        };
        let mut widths = vec![0.0f32; count(|cell| cell.0)];
        let mut heights = vec![(0.0f32, 0.0f32); count(|cell| cell.1)];
        for &(item, (x, y)) in cells {
            let room = self.rooms[item];
            let (width, height) = (&mut widths[x as usize], &mut heights[y as usize]);
            *width = width.max(2.0 * room.beside);
            *height = (height.0.max(room.above), height.1.max(room.below));
        }
        // texts stand on the edges between columns
        let gap = GAP.max(self.widest + 30.0);
        let mut x = PADDING;
        let columns = widths.iter().map(|width| {
            let middle = x + width / 2.0;
            x += width + gap;
            middle
        });
        let columns: Vec<f32> = columns.collect();
        let mut y = top;
        let rows = heights.iter().map(|(above, below)| {
            let middle = y + above;
            y += above + below + GAP;
            middle
        });
        let rows: Vec<f32> = rows.collect();
        for &(item, (x, y)) in cells {
            self.offsets[item] = Point::new(columns[x as usize], rows[y as usize]);
        }
        let without = |end: f32, gap: f32, start: f32| (end - gap).max(start) + PADDING;
        (without(x, gap, PADDING), without(y, GAP, top))
    }
}

#[cfg(test)]
mod tests {
    use crate::mermaid::architecture::read;
    use crate::mermaid::source::Source;

    fn centers(text: &str) -> Vec<(f32, f32)> {
        let services: String = ["a", "b", "c", "d"]
            .map(|id| format!("service {id}\n"))
            .concat();
        let chart = read(&Source::read(&format!("architecture\n{services}{text}"))).unwrap();
        chart
            .places()
            .centers
            .iter()
            .map(|center| (center.x, center.y))
            .collect()
    }

    #[test]
    fn edges_put_services_at_the_sides_they_name() {
        let [a, b, c, d] = centers("a:L -- R:b\nc:T --> B:b\na:B -- L:d")[..] else {
            panic!()
        };
        assert!(b.0 < a.0 && b.1 == a.1, "b is left of a");
        assert!(c.0 == b.0 && c.1 > b.1, "c is under b");
        assert!(d.0 > a.0 && d.1 > a.1, "d is down and to the right of a");
    }

    #[test]
    fn no_two_stand_on_one_place() {
        let all = centers("a:R --> L:d\nb:R --> L:d\nc:R --> L:d\nalign column a b c");
        assert!(all[0].0 == all[1].0 && all[1].0 == all[2].0);
        assert!(all[0].1 < all[1].1 && all[1].1 < all[2].1);
        let all = centers("a:R --> L:d\nb:R --> L:d\nc:R --> L:d");
        for (index, one) in all.iter().enumerate() {
            assert!(!all[index + 1..].contains(one), "{all:?}");
        }
    }
}
