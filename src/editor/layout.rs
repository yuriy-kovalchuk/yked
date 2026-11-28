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
                };
            }
            Layout::Window(_) => {}
            Layout::Split {
                vertical: direction,
                children,
            } => {
                // a split in the same direction as its parent joins it, so three splits share
                // the space equally instead of nesting
                let position = children
                    .iter()
                    .position(|child| *child == Layout::Window(existing));
                match position {
                    Some(index) if *direction == vertical => {
                        children.insert(index + 1, Layout::Window(new));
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
        if let Layout::Split { children, .. } = self {
            children.retain(|child| *child != Layout::Window(window));
            children.iter_mut().for_each(|child| child.remove(window));
            if children.len() == 1 {
                *self = children.remove(0);
            }
        }
    }

    /// Each window's rectangle within `area`. Side-by-side windows share the width equally,
    /// with one column between them for a divider; stacked windows share the height.
    pub fn arrange(&self, area: Area) -> Vec<(WindowId, Area)> {
        match self {
            Layout::Window(id) => vec![(*id, area)],
            Layout::Split { vertical, children } => {
                let count = children.len() as u16;
                let (total, gap) = if *vertical {
                    (area.width.saturating_sub(count - 1), 1)
                } else {
                    (area.height, 0)
                };
                let mut offset = 0;
                let mut arranged = Vec::new();
                for (index, child) in children.iter().enumerate() {
                    // the first windows get the leftover cells
                    let size = total / count + u16::from((index as u16) < total % count);
                    let part = if *vertical {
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
                    offset += size + gap;
                    arranged.extend(child.arrange(part));
                }
                arranged
            }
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
                        children: vec![Layout::Window(2), Layout::Window(3)]
                    }
                ]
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
    fn removing_a_window_collapses_its_split() {
        let mut layout = three();
        layout.remove(3);
        assert_eq!(
            layout,
            Layout::Split {
                vertical: true,
                children: vec![Layout::Window(1), Layout::Window(2)]
            }
        );
        layout.remove(1);
        assert_eq!(layout, Layout::Window(2));
    }
}
