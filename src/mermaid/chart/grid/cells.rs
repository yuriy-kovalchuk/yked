//! Which cell each box is in, and where that puts it: the inner groups first, each a grid of its
//! own.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Grid, Place, Side};
use crate::mermaid::chart::arrange::Scene;
use crate::mermaid::chart::{Plan, Target};
use crate::mermaid::geometry::{Point, Rect, Size};

/// Boxes at their places, without lines.
#[derive(Default)]
pub struct Placed {
    pub scene: Scene,
    /// Where there is room for lines: how far across those are that go down, and how far down
    /// those that go across.
    pub lanes: [Vec<f32>; 2],
}

impl Placed {
    fn take_in(&mut self, inner: Self, at: Point) {
        self.scene.take_in(inner.scene, at);
        for (lanes, (inner, by)) in self
            .lanes
            .iter_mut()
            .zip(inner.lanes.into_iter().zip([at.x, at.y]))
        {
            lanes.extend(inner.into_iter().map(|lane| lane + by));
        }
    }
}

pub fn place(plan: &Plan, grid: &Grid) -> Placed {
    let mut members: HashMap<Option<usize>, Vec<Target>> = HashMap::new();
    let nodes = (0..plan.nodes.len()).map(Target::Node);
    for target in nodes.chain((0..plan.groups.len()).map(Target::Group)) {
        members
            .entry(plan.group_of(target))
            .or_default()
            .push(target);
    }
    inside(plan, grid, &members, None)
}

/// Places what is directly in `root`.
fn inside(
    plan: &Plan,
    grid: &Grid,
    members: &HashMap<Option<usize>, Vec<Target>>,
    root: Option<usize>,
) -> Placed {
    let targets = members.get(&root).map_or(&[][..], Vec::as_slice);
    if targets.is_empty() {
        return Placed::default();
    }
    let places: Vec<Place> = targets.iter().map(|&target| grid.of(target)).collect();
    let mut inner: Vec<Option<Placed>> = Vec::new();
    let mut sizes = Vec::new();
    for &target in targets {
        match target {
            Target::Node(node) => {
                sizes.push(plan.nodes[node].size());
                inner.push(None);
            }
            Target::Group(group) => {
                let placed = inside(plan, grid, members, Some(group));
                let title = plan.groups[group].title.size;
                let size = placed.scene.size;
                sizes.push(Size::new(
                    size.width.max(title.width) + 2.0 * grid.padding,
                    size.height + top(grid, title) + grid.padding,
                ));
                inner.push(Some(placed));
            }
        }
    }
    // those that share a cell, from top to bottom
    let mut stacks: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (index, cell) in cells(&places, grid.columns).into_iter().enumerate() {
        stacks.entry(cell).or_default().push(index);
    }
    let height_of = |stack: &[usize]| {
        let gaps = grid.cell_gap * (stack.len() - 1) as f32;
        stack.iter().map(|&index| sizes[index].height).sum::<f32>() + gaps
    };
    let mut rows = Tracks::new(
        stacks
            .iter()
            .map(|(&(row, _), stack)| (row, height_of(stack))),
    );
    let mut columns = Tracks::new(
        stacks
            .iter()
            .flat_map(|(&(_, column), stack)| stack.iter().map(move |&index| (column, index)))
            .map(|(column, index)| (column, sizes[index].width)),
    );
    rows.spread(grid.row_gap);
    columns.spread(grid.column_gap);
    make_room_for_texts(plan, targets, &stacks, &mut rows, &mut columns);
    let mut placed = Placed {
        scene: Scene {
            size: Size::new(columns.end(), rows.end()),
            ..Scene::default()
        },
        lanes: [columns.lanes(), rows.lanes()],
    };
    for ((row, column), stack) in &stacks {
        let (top_of_row, row_height) = rows.room(*row);
        let (left, width) = columns.room(*column);
        // all of a stack are on the side the first of them names
        let side = stack.iter().find_map(|&index| places[index].down);
        let free = row_height - height_of(stack);
        let mut y = top_of_row + free * side.unwrap_or(Side::Center).share();
        for &index in stack {
            let size = sizes[index];
            let side = places[index].across.unwrap_or(Side::Center);
            let x = left + (width - size.width) * side.share();
            let rect = Rect::new(x, y, size.width, size.height);
            y += size.height + grid.cell_gap;
            match targets[index] {
                Target::Node(node) => placed.scene.nodes.push((node, rect)),
                Target::Group(group) => {
                    placed.scene.groups.push((group, rect));
                    let inner = inner[index].take().unwrap_or_default();
                    let aside = (size.width - inner.scene.size.width) / 2.0;
                    let title = plan.groups[group].title.size;
                    let corner = Point::new(rect.x + aside, rect.y + top(grid, title));
                    placed.take_in(inner, corner);
                }
            }
        }
    }
    placed
}

/// From a group's upper edge to what is in it.
fn top(grid: &Grid, title: Size) -> f32 {
    let title = if title.height > 0.0 {
        title.height + grid.title_gap
    } else {
        0.0
    };
    // the title is not as far from the edge as other things are
    (8.0 + title).max(grid.padding)
}

/// The row and the column of each: those it names, and where it names none, the first that are
/// free.
fn cells(places: &[Place], columns: usize) -> Vec<(i64, i64)> {
    let columns = match columns {
        0 => (places.len() as f32).sqrt().ceil().max(1.0) as i64,
        columns => columns as i64,
    };
    let named = places
        .iter()
        .filter_map(|place| place.row.zip(place.column));
    let mut taken: HashSet<(i64, i64)> = named.collect();
    let mut next = 0;
    let mut cells = Vec::new();
    for place in places {
        let cell = match (place.row, place.column) {
            (Some(row), Some(column)) => (row, column),
            (Some(row), None) => free((1..).map(|column| (row, column)), &taken),
            (None, Some(column)) => free((1..).map(|row| (row, column)), &taken),
            (None, None) => loop {
                let cell = (next / columns + 1, next % columns + 1);
                next += 1;
                if !taken.contains(&cell) {
                    break cell;
                }
            },
        };
        taken.insert(cell);
        cells.push(cell);
    }
    cells
}

fn free(mut cells: impl Iterator<Item = (i64, i64)>, taken: &HashSet<(i64, i64)>) -> (i64, i64) {
    let found = cells.find(|cell| !taken.contains(cell));
    found.expect("there are more cells than boxes")
}

/// The rows, or the columns, that hold something.
struct Tracks {
    /// By number: how large it is.
    sizes: BTreeMap<i64, f32>,
    /// What is free after each but the last.
    gaps: Vec<f32>,
}

impl Tracks {
    fn new(boxes: impl Iterator<Item = (i64, f32)>) -> Self {
        let mut sizes: BTreeMap<i64, f32> = BTreeMap::new();
        for (track, size) in boxes {
            let largest = sizes.entry(track).or_default();
            *largest = largest.max(size);
        }
        Self {
            sizes,
            gaps: Vec::new(),
        }
    }

    fn spread(&mut self, gap: f32) {
        self.gaps = vec![gap; self.sizes.len() - 1];
    }

    /// The position among those there are, of each number.
    fn orders(&self) -> HashMap<i64, usize> {
        self.sizes
            .keys()
            .enumerate()
            .map(|(order, &track)| (track, order))
            .collect()
    }

    /// Where a track starts, and how large it is.
    fn room(&self, track: i64) -> (f32, f32) {
        let before = self.sizes.range(..track).zip(&self.gaps);
        let start = before.map(|((_, size), gap)| size + gap).sum();
        (start, self.sizes[&track])
    }

    fn end(&self) -> f32 {
        self.sizes.values().sum::<f32>() + self.gaps.iter().sum::<f32>()
    }

    /// Two lines in every gap, and two on each side.
    fn lanes(&self) -> Vec<f32> {
        let mut lanes = vec![-10.0, -18.0, self.end() + 10.0, self.end() + 18.0];
        let mut at = 0.0;
        for (size, gap) in self.sizes.values().zip(&self.gaps) {
            at += size;
            lanes.extend([at + gap / 3.0, at + gap * 2.0 / 3.0]);
            at += gap;
        }
        lanes
    }
}

/// Makes the gap between two neighbours as wide as the text on a link between them.
fn make_room_for_texts(
    plan: &Plan,
    targets: &[Target],
    stacks: &BTreeMap<(i64, i64), Vec<usize>>,
    rows: &mut Tracks,
    columns: &mut Tracks,
) {
    let (row_at, column_at) = (rows.orders(), columns.orders());
    let mut cell_of = HashMap::new();
    for ((row, column), stack) in stacks {
        for &index in stack {
            cell_of.insert(targets[index], (row_at[row], column_at[column]));
        }
    }
    for link in plan.links {
        let (Some(from), Some(to)) = (cell_of.get(&link.from), cell_of.get(&link.to)) else {
            continue;
        };
        let texts = [&link.label, &link.start_label, &link.end_label].map(|text| text.size);
        if texts.iter().all(|size| size.width == 0.0) {
            continue;
        }
        if from.0 == to.0 && from.1.abs_diff(to.1) == 1 {
            let gap = &mut columns.gaps[from.1.min(to.1)];
            *gap = gap.max(texts.iter().map(|size| size.width).sum::<f32>() + 36.0);
        } else if from.1 == to.1 && from.0.abs_diff(to.0) == 1 {
            let gap = &mut rows.gaps[from.0.min(to.0)];
            *gap = gap.max(texts.iter().map(|size| size.height).sum::<f32>() + 30.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_names_no_cell_gets_the_next_free_one() {
        let place = |row: i64, column: i64| Place {
            row: (row != 0).then_some(row),
            column: (column != 0).then_some(column),
            ..Place::default()
        };
        let places = [
            place(0, 0),
            place(1, 1),
            place(0, 0),
            place(1, 0),
            place(0, 2),
            place(-5, 9),
        ];
        // 1,1 is taken; three columns
        let expected = [(1, 2), (1, 1), (1, 3), (1, 4), (2, 2), (-5, 9)];
        assert_eq!(cells(&places, 0), expected);
        assert_eq!(cells(&[place(0, 0); 3], 1), [(1, 1), (2, 1), (3, 1)]);
    }

    #[test]
    fn empty_rows_take_no_room() {
        let mut tracks = Tracks::new([(1, 10.0), (100, 20.0), (1, 15.0)].into_iter());
        tracks.spread(5.0);
        assert_eq!((tracks.room(100), tracks.end()), ((20.0, 20.0), 40.0));
    }
}
