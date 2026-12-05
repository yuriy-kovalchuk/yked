//! How the editor area is split into windows: a tree of side-by-side and stacked splits.
//! It only knows window ids and rectangles, so drawing and moving between windows agree.

/// A window's id; it stays the same while other windows open and close.
pub type WindowId = usize;

/// A rectangle of screen cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Area {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Area {
    fn right(self) -> u16 {
        self.x + self.width
    }

    fn bottom(self) -> u16 {
        self.y + self.height
    }
}

/// The least a window can be resized to: a tab bar and a line of text, and a few columns.
const MIN_HEIGHT: u16 = 2;
const MIN_WIDTH: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Down,
    Up,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layout {
    Window(WindowId),
    /// Children side by side (`vertical`, as vim's `:vsplit`), or stacked.
    Split {
        vertical: bool,
        children: Vec<Layout>,
        /// Each child's share of the space, in cells as last resized; empty: equal shares.
        /// Opening or closing a window in the split makes them equal again (vim's
        /// 'equalalways').
        sizes: Vec<u16>,
    },
}

impl Layout {
    /// The windows in order: left to right, top to bottom.
    pub fn windows(&self) -> Vec<WindowId> {
        match self {
            Layout::Window(id) => vec![*id],
            Layout::Split { children, .. } => children.iter().flat_map(Layout::windows).collect(),
        }
    }

    /// Puts `new` beside `existing` (after it: right of it, or below it).
    pub fn split(&mut self, existing: WindowId, new: WindowId, vertical: bool) {
        match self {
            Layout::Window(id) if *id == existing => {
                *self = Layout::Split {
                    vertical,
                    children: vec![Layout::Window(existing), Layout::Window(new)],
                    sizes: Vec::new(),
                };
            }
            Layout::Window(_) => {}
            Layout::Split {
                vertical: direction,
                children,
                sizes,
            } => {
                // a split in the same direction as its parent joins it, so three splits share
                // the space equally instead of nesting
                let position = children
                    .iter()
                    .position(|child| *child == Layout::Window(existing));
                match position {
                    Some(index) if *direction == vertical => {
                        children.insert(index + 1, Layout::Window(new));
                        sizes.clear();
                    }
                    _ => children
                        .iter_mut()
                        .for_each(|child| child.split(existing, new, vertical)),
                }
            }
        }
    }

    /// Takes `window` out; a split left with one child becomes that child.
    pub fn remove(&mut self, window: WindowId) {
        if let Layout::Split {
            children, sizes, ..
        } = self
        {
            let count = children.len();
            children.retain(|child| *child != Layout::Window(window));
            if children.len() < count {
                sizes.clear();
            }
            children.iter_mut().for_each(|child| child.remove(window));
            if children.len() == 1 {
                *self = children.remove(0);
            }
        }
    }

    /// Each window's rectangle within `area`. Side-by-side windows share the width (equally
    /// until resized), with one column between them for a divider; stacked windows share the
    /// height.
    pub fn arrange(&self, area: Area) -> Vec<(WindowId, Area)> {
        match self {
            Layout::Window(id) => vec![(*id, area)],
            Layout::Split {
                vertical,
                children,
                sizes,
            } => {
                let cells = shares(sizes, children.len(), room(area, *vertical, children.len()));
                children
                    .iter()
                    .zip(parts(area, *vertical, &cells))
                    .flat_map(|(child, part)| child.arrange(part))
                    .collect()
            }
        }
    }

    /// `Ctrl+W =`: every window gets an equal share again.
    pub fn equalize(&mut self) {
        if let Layout::Split {
            children, sizes, ..
        } = self
        {
            sizes.clear();
            children.iter_mut().for_each(Layout::equalize);
        }
    }

    /// `Ctrl+W +` and the like: `window` grows by `cells` (shrinks, when negative) in the
    /// nearest split of its kind (`vertical`: side by side, so wider), as laid out in `area`.
    /// The room comes from the windows after it, then before it; each keeps its least size.
    pub fn resize(&mut self, window: WindowId, vertical: bool, cells: i32, area: Area) {
        let min = least(vertical);
        self.adjust(area, window, vertical, false, &mut |sizes, index, _| {
            let count = sizes.len();
            if cells >= 0 {
                let mut wanted = u16::try_from(cells).unwrap_or(u16::MAX);
                for other in (index + 1..count).chain((0..index).rev()) {
                    let taken = wanted.min(sizes[other].saturating_sub(min));
                    sizes[other] -= taken;
                    sizes[index] += taken;
                    wanted -= taken;
                }
            } else {
                let wanted = u16::try_from(cells.unsigned_abs()).unwrap_or(u16::MAX);
                let given = wanted.min(sizes[index].saturating_sub(min));
                let other = if index + 1 < count {
                    index + 1
                } else {
                    index - 1
                };
                sizes[index] -= given;
                sizes[other] += given;
            }
        });
    }

    /// A drag of the edge before `window` (the divider on its left when `vertical`, otherwise
    /// its top) to column or row `to`; the windows on both sides keep their least size.
    pub fn drag_edge(&mut self, window: WindowId, vertical: bool, to: u16, area: Area) {
        let min = least(vertical);
        let gap = u16::from(vertical);
        self.adjust(area, window, vertical, true, &mut |sizes, index, start| {
            let before = index - 1;
            let before_start = start + sizes[..before].iter().map(|size| size + gap).sum::<u16>();
            let wanted = i32::from(to) - i32::from(before_start);
            let shrink = -i32::from(sizes[before].saturating_sub(min));
            let grow = i32::from(sizes[index].saturating_sub(min));
            let change = (wanted - i32::from(sizes[before])).clamp(shrink, grow);
            sizes[before] = sizes[before].saturating_add_signed(change as i16);
            sizes[index] = sizes[index].saturating_add_signed(-change as i16);
        });
    }

    /// Finds the innermost split of kind `vertical` holding `window` (with a child before
    /// the window's, when `needs_before`), and lets `apply` change its children's sizes in
    /// cells, given the index of the child holding the window and where the split starts.
    /// Returns whether one was found.
    fn adjust(
        &mut self,
        area: Area,
        window: WindowId,
        vertical: bool,
        needs_before: bool,
        apply: &mut dyn FnMut(&mut [u16], usize, u16),
    ) -> bool {
        let Layout::Split {
            vertical: direction,
            children,
            sizes,
        } = self
        else {
            return false;
        };
        let Some(index) = children
            .iter()
            .position(|child| child.windows().contains(&window))
        else {
            return false;
        };
        let mut cells = shares(
            sizes,
            children.len(),
            room(area, *direction, children.len()),
        );
        let part = parts(area, *direction, &cells)[index];
        if children[index].adjust(part, window, vertical, needs_before, apply) {
            return true;
        }
        if *direction != vertical || (needs_before && index == 0) {
            return false;
        }
        apply(&mut cells, index, if vertical { area.x } else { area.y });
        *sizes = cells;
        true
    }

    /// `Ctrl+W x`: `window` trades places with the next window of its split (the one before,
    /// when it is the last); the other window's id, or `None` when that one is split itself.
    pub fn exchange(&mut self, window: WindowId) -> Option<WindowId> {
        self.with_parent(window, &mut |children, sizes, index| {
            let other = if index + 1 < children.len() {
                index + 1
            } else {
                index.checked_sub(1)?
            };
            let Layout::Window(id) = children[other] else {
                return None;
            };
            children.swap(index, other);
            if sizes.len() == children.len() {
                sizes.swap(index, other);
            }
            Some(id)
        })
        .flatten()
    }

    /// `Ctrl+W r` / `Ctrl+W R` (`forward` false): the windows of `window`'s split move one
    /// place on, the last becoming the first (or back). False when one of them is split.
    pub fn rotate(&mut self, window: WindowId, forward: bool) -> bool {
        self.with_parent(window, &mut |children, sizes, _| {
            if !children
                .iter()
                .all(|child| matches!(child, Layout::Window(_)))
            {
                return false;
            }
            let has_sizes = sizes.len() == children.len();
            if forward {
                children.rotate_right(1);
                if has_sizes {
                    sizes.rotate_right(1);
                }
            } else {
                children.rotate_left(1);
                if has_sizes {
                    sizes.rotate_left(1);
                }
            }
            true
        })
        .unwrap_or(true)
    }

    /// `Ctrl+W H` / `J` / `K` / `L`: `window` moves to that side of the whole area, as wide
    /// or as tall as it.
    pub fn move_to_edge(&mut self, window: WindowId, direction: Direction) {
        if *self == Layout::Window(window) {
            return;
        }
        self.remove(window);
        let vertical = matches!(direction, Direction::Left | Direction::Right);
        let at_start = matches!(direction, Direction::Left | Direction::Up);
        let moved = Layout::Window(window);
        match self {
            Layout::Split {
                vertical: direction,
                children,
                sizes,
            } if *direction == vertical => {
                if at_start {
                    children.insert(0, moved);
                } else {
                    children.push(moved);
                }
                sizes.clear();
            }
            _ => {
                let rest = std::mem::replace(self, Layout::Window(window));
                let children = if at_start {
                    vec![moved, rest]
                } else {
                    vec![rest, moved]
                };
                *self = Layout::Split {
                    vertical,
                    children,
                    sizes: Vec::new(),
                };
            }
        }
    }

    /// Calls `apply` with the children and sizes of the split holding `window` itself, and
    /// its index there; `None` when no split holds it.
    fn with_parent<R, F>(&mut self, window: WindowId, apply: &mut F) -> Option<R>
    where
        F: FnMut(&mut Vec<Layout>, &mut Vec<u16>, usize) -> R,
    {
        let Layout::Split {
            children, sizes, ..
        } = self
        else {
            return None;
        };
        match children
            .iter()
            .position(|child| *child == Layout::Window(window))
        {
            Some(index) => Some(apply(children, sizes, index)),
            None => children
                .iter_mut()
                .find_map(|child| child.with_parent(window, apply)),
        }
    }

    /// The window next to `from` in `direction`, as laid out in `area`.
    pub fn neighbour(&self, from: WindowId, direction: Direction, area: Area) -> Option<WindowId> {
        let arranged = self.arrange(area);
        let (_, here) = *arranged.iter().find(|(id, _)| *id == from)?;
        arranged
            .iter()
            .filter(|(id, _)| *id != from)
            .filter_map(|&(id, there)| {
                // side-by-side windows have a divider column between them; stacked ones touch
                let (is_beside, shared) = match direction {
                    Direction::Left => (
                        there.right() + 1 == here.x,
                        overlap(here.y, here.bottom(), there.y, there.bottom()),
                    ),
                    Direction::Right => (
                        here.right() + 1 == there.x,
                        overlap(here.y, here.bottom(), there.y, there.bottom()),
                    ),
                    Direction::Up => (
                        there.bottom() == here.y,
                        overlap(here.x, here.right(), there.x, there.right()),
                    ),
                    Direction::Down => (
                        here.bottom() == there.y,
                        overlap(here.x, here.right(), there.x, there.right()),
                    ),
                };
                (is_beside && shared > 0).then_some((id, shared, there))
            })
            // the one sharing the most edge; on a tie, the upper or leftmost
            .min_by_key(|&(_, shared, there)| (std::cmp::Reverse(shared), there.y, there.x))
            .map(|(id, _, _)| id)
    }
}

/// The least size of a window across a split of kind `vertical`.
fn least(vertical: bool) -> u16 {
    if vertical { MIN_WIDTH } else { MIN_HEIGHT }
}

/// The cells `count` children share in `area`: side by side, all but the divider columns.
fn room(area: Area, vertical: bool, count: usize) -> u16 {
    if vertical {
        area.width.saturating_sub(count as u16 - 1)
    } else {
        area.height
    }
}

/// How many of `total` cells each of `count` children gets: in proportion to `sizes` when
/// there is one per child, otherwise equally; the first ones get the leftover cells.
fn shares(sizes: &[u16], count: usize, total: u16) -> Vec<u16> {
    let equal = vec![1; count];
    let weights = if sizes.len() == count && sizes.iter().any(|&size| size > 0) {
        sizes
    } else {
        &equal
    };
    let sum: u32 = weights.iter().map(|&weight| u32::from(weight)).sum();
    let mut cells: Vec<u16> = weights
        .iter()
        .map(|&weight| (u32::from(total) * u32::from(weight) / sum) as u16)
        .collect();
    let mut left = total - cells.iter().sum::<u16>();
    for cell in &mut cells {
        if left == 0 {
            break;
        }
        *cell += 1;
        left -= 1;
    }
    cells
}

/// The rectangles of children `cells` big, one after another in `area`; side by side, with
/// a divider column between them.
fn parts(area: Area, vertical: bool, cells: &[u16]) -> Vec<Area> {
    let mut offset = 0;
    cells
        .iter()
        .map(|&size| {
            let part = if vertical {
                Area {
                    x: area.x + offset,
                    width: size,
                    ..area
                }
            } else {
                Area {
                    y: area.y + offset,
                    height: size,
                    ..area
                }
            };
            offset += size + u16::from(vertical);
            part
        })
        .collect()
}

fn overlap(start: u16, end: u16, other_start: u16, other_end: u16) -> u16 {
    end.min(other_end).saturating_sub(start.max(other_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 101,
        height: 40,
    };

    /// 1 | 2 side by side, with 3 below 2.
    fn three() -> Layout {
        let mut layout = Layout::Window(1);
        layout.split(1, 2, true);
        layout.split(2, 3, false);
        layout
    }

    #[test]
    fn splits_nest_and_same_direction_splits_share_the_space() {
        assert_eq!(
            three(),
            Layout::Split {
                vertical: true,
                children: vec![
                    Layout::Window(1),
                    Layout::Split {
                        vertical: false,
                        children: vec![Layout::Window(2), Layout::Window(3)],
                        sizes: Vec::new(),
                    }
                ],
                sizes: Vec::new(),
            }
        );
        let mut row = Layout::Window(1);
        row.split(1, 2, true);
        row.split(1, 3, true);
        assert_eq!(row.windows(), [1, 3, 2]);
    }

    #[test]
    fn arranging_shares_space_and_leaves_a_divider_column() {
        let arranged = three().arrange(SCREEN);
        let area = |id| arranged.iter().find(|(window, _)| *window == id).unwrap().1;
        assert_eq!(
            area(1),
            Area {
                x: 0,
                y: 0,
                width: 50,
                height: 40
            }
        );
        assert_eq!(
            area(2),
            Area {
                x: 51,
                y: 0,
                width: 50,
                height: 20
            }
        );
        assert_eq!(
            area(3),
            Area {
                x: 51,
                y: 20,
                width: 50,
                height: 20
            }
        );
    }

    #[test]
    fn neighbours_by_direction() {
        let layout = three();
        assert_eq!(layout.neighbour(1, Direction::Right, SCREEN), Some(2));
        assert_eq!(layout.neighbour(2, Direction::Down, SCREEN), Some(3));
        assert_eq!(layout.neighbour(3, Direction::Up, SCREEN), Some(2));
        assert_eq!(layout.neighbour(3, Direction::Left, SCREEN), Some(1));
        assert_eq!(layout.neighbour(1, Direction::Left, SCREEN), None);
        assert_eq!(layout.neighbour(2, Direction::Right, SCREEN), None);
    }

    #[test]
    fn resizing_takes_room_from_the_neighbours_and_keeps_their_least_size() {
        let mut layout = three();
        let size = |layout: &Layout, id| {
            let arranged = layout.arrange(SCREEN);
            let area = arranged.iter().find(|(window, _)| *window == id).unwrap().1;
            (area.width, area.height)
        };
        // 2 grows taller, from 3 below it; 1 beside them is untouched
        layout.resize(2, false, 5, SCREEN);
        assert_eq!(size(&layout, 2), (50, 25));
        assert_eq!(size(&layout, 3), (50, 15));
        assert_eq!(size(&layout, 1), (50, 40));
        // 3 is last: shrinking it gives the room to the one before it
        layout.resize(3, false, -3, SCREEN);
        assert_eq!(size(&layout, 2), (50, 28));
        // wider: the outer split, side by side
        layout.resize(3, true, 10, SCREEN);
        assert_eq!(size(&layout, 1), (40, 40));
        assert_eq!(size(&layout, 2), (60, 28));
        // never below the least size, however far
        layout.resize(1, true, 500, SCREEN);
        assert_eq!(size(&layout, 2).0, MIN_WIDTH);
        assert_eq!(size(&layout, 1).0, 100 - MIN_WIDTH);
        // the sizes keep their proportions on a smaller screen
        let half = Area {
            width: 51,
            height: 20,
            ..SCREEN
        };
        let arranged = layout.arrange(half);
        let width = |id| {
            arranged
                .iter()
                .find(|(window, _)| *window == id)
                .unwrap()
                .1
                .width
        };
        assert_eq!((width(1), width(2)), (48, 2));

        // Ctrl+W = shares equally again; so does a new window in the split
        layout.equalize();
        assert_eq!(layout, three());
        layout.resize(2, false, 5, SCREEN);
        layout.split(3, 4, false);
        let mut fresh = three();
        fresh.split(3, 4, false);
        assert_eq!(layout, fresh);
    }

    #[test]
    fn dragging_an_edge_moves_it_to_the_mouse() {
        let mut layout = three();
        // the divider between 1 and 2 is column 50; dragged to 30, 1 is 30 wide
        layout.drag_edge(2, true, 30, SCREEN);
        let arranged = layout.arrange(SCREEN);
        let area = |id| arranged.iter().find(|(window, _)| *window == id).unwrap().1;
        assert_eq!((area(1).width, area(2).x, area(2).width), (30, 31, 70));
        // 3's top, row 20, dragged up to row 5
        layout.drag_edge(3, false, 5, SCREEN);
        let arranged = layout.arrange(SCREEN);
        let area = |id| arranged.iter().find(|(window, _)| *window == id).unwrap().1;
        assert_eq!((area(2).height, area(3).y, area(3).height), (5, 5, 35));
        // nothing is before 1 or 2 in their splits: no edge to drag
        let before = layout.clone();
        layout.drag_edge(1, true, 10, SCREEN);
        layout.drag_edge(2, false, 10, SCREEN);
        assert_eq!(layout, before);
        // past the far side: the window there keeps its least size
        layout.drag_edge(3, false, 100, SCREEN);
        let arranged = layout.arrange(SCREEN);
        let area = |id| arranged.iter().find(|(window, _)| *window == id).unwrap().1;
        assert_eq!(area(3).height, MIN_HEIGHT);
    }

    #[test]
    fn windows_trade_places_rotate_and_move_to_an_edge() {
        let mut layout = three();
        assert_eq!(layout.exchange(2), Some(3));
        assert_eq!(layout.windows(), [1, 3, 2]);
        assert_eq!(layout.exchange(2), Some(3));
        assert_eq!(layout.windows(), [1, 2, 3]);
        // 1's neighbour is a split, not a window
        assert_eq!(layout.exchange(1), None);
        assert!(!layout.rotate(1, true));
        assert!(layout.rotate(2, true));
        assert_eq!(layout.windows(), [1, 3, 2]);
        assert!(layout.rotate(2, false));
        assert_eq!(layout.windows(), [1, 2, 3]);

        let mut layout = three();
        layout.move_to_edge(3, Direction::Up);
        assert_eq!(layout.windows(), [3, 1, 2]);
        let arranged = layout.arrange(SCREEN);
        assert_eq!(arranged[0].1.width, SCREEN.width);
        let mut layout = three();
        layout.move_to_edge(1, Direction::Right);
        assert_eq!(layout.windows(), [2, 3, 1]);
        let mut single = Layout::Window(1);
        single.move_to_edge(1, Direction::Left);
        assert_eq!(single, Layout::Window(1));
    }

    #[test]
    fn removing_a_window_collapses_its_split() {
        let mut layout = three();
        layout.remove(3);
        assert_eq!(
            layout,
            Layout::Split {
                vertical: true,
                children: vec![Layout::Window(1), Layout::Window(2)],
                sizes: Vec::new(),
            }
        );
        layout.remove(1);
        assert_eq!(layout, Layout::Window(2));
    }
}
