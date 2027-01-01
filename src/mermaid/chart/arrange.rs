//! Where a chart's parts go. A group with a direction of its own is arranged by itself
//! first, and then is one box in what is around it; all others are laid out with their parent.

use std::collections::HashMap;

use super::{Direction, Frame, Plan, Target};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::layered::{self, Edge, End, Extent, Graph};

/// Between a group's edge and what is in it.
const PADDING: f32 = 16.0;
/// The room a link from a node to itself takes beside it.
const LOOP: f32 = 30.0;

/// Where the nodes, groups and links that are shown went.
#[derive(Debug, Default)]
pub struct Scene {
    pub nodes: Vec<(usize, Rect)>,
    pub groups: Vec<(usize, Rect)>,
    pub links: Vec<(usize, Way)>,
    pub size: Size,
}

/// The line a link takes, from the middle of what it joins, and where its text stands.
#[derive(Debug, Default)]
pub struct Way {
    pub points: Vec<Point>,
    pub label: Option<Point>,
}

impl Scene {
    /// Takes in `inner` with its corner at `at`.
    pub fn take_in(&mut self, inner: Scene, at: Point) {
        let moved = |(index, rect): (usize, Rect)| (index, rect.moved(at.x, at.y));
        self.nodes.extend(inner.nodes.into_iter().map(moved));
        self.groups.extend(inner.groups.into_iter().map(moved));
        self.links
            .extend(inner.links.into_iter().map(|(index, way)| {
                let points = way.points.iter().map(|p| p.moved(at.x, at.y)).collect();
                let label = way.label.map(|p| p.moved(at.x, at.y));
                (index, Way { points, label })
            }));
    }
}

/// Arranges all of `chart`; `None` when it is too large.
pub fn arrange(chart: &Plan) -> Option<Scene> {
    if let Some(grid) = chart.grid {
        return Some(grid.arrange(chart));
    }
    let arranger = Arranger {
        chart,
        is_apart: (0..chart.groups.len())
            .map(|group| is_apart(chart, group))
            .collect(),
    };
    arranger.inside(None, chart.direction)
}

/// Whether a group is arranged by itself: it holds nothing, or no link goes in or out of it and
/// it names a direction or leads to itself, which only a box can.
fn is_apart(chart: &Plan, group: usize) -> bool {
    if chart.groups[group].frame == Frame::Lane {
        return false;
    }
    let is_in = |target| chart.around(target).any(|around| around == group);
    let is_empty = !(0..chart.nodes.len()).any(|node| is_in(Target::Node(node)))
        && !(0..chart.groups.len()).any(|inner| is_in(Target::Group(inner)));
    let crosses = |link: &super::Link| is_in(link.from) != is_in(link.to);
    let itself = Target::Group(group);
    let is_looped = chart
        .links
        .iter()
        .any(|link| (link.from, link.to) == (itself, itself));
    let is_own = is_looped || chart.groups[group].direction.is_some();
    is_empty || (is_own && !chart.links.iter().any(crosses))
}

/// A box of the layout.
enum Member {
    Node(usize),
    /// A group arranged by itself.
    Group(usize, Scene),
}

struct Arranger<'a> {
    chart: &'a Plan<'a>,
    is_apart: Vec<bool>,
}

impl Arranger<'_> {
    /// The group that is arranged by itself around `target`.
    fn home(&self, target: Target) -> Option<usize> {
        let mut around = self.chart.around(target);
        around.find(|&group| self.is_apart[group])
    }

    /// Arranges what is in `root`, or on the whole chart.
    fn inside(&self, root: Option<usize>, direction: Direction) -> Option<Scene> {
        let chart = self.chart;
        let mut graph = Graph::default();
        let mut ends = HashMap::new();
        // the groups laid out here, by their number in the layout
        let mut groups = Vec::new();
        let mut members = Vec::new();
        let mut sizes = Vec::new();
        for (index, group) in chart.groups.iter().enumerate() {
            let target = Target::Group(index);
            if self.home(target) != root || self.is_apart[index] {
                continue;
            }
            ends.insert(target, End::Group(groups.len()));
            graph.groups.push(layered::Group {
                parent: group
                    .parent
                    .and_then(|p| groups.iter().position(|&g| g == p)),
                padding: self.padding(index, direction),
                // a lane's title runs along its start, whichever way that is
                min_width: if direction.is_sideways() && group.frame != Frame::Lane {
                    0.0
                } else {
                    group.title.size.width + 2.0 * PADDING
                },
                is_lane: group.frame == Frame::Lane,
            });
            groups.push(index);
        }
        let mut add = |target: Target, size: Size, member: Member| {
            let mut extent = Extent::of(turned(direction, size));
            let loops = self.room_for_loops(target, direction);
            extent.right += loops.width;
            extent.top = extent.top.max(loops.height / 2.0);
            extent.bottom = extent.bottom.max(loops.height / 2.0);
            ends.insert(target, End::Node(members.len()));
            members.push(member);
            sizes.push(size);
            graph.nodes.push(layered::Node {
                extent,
                group: chart
                    .group_of(target)
                    .and_then(|group| groups.iter().position(|&g| g == group)),
            });
        };
        for (index, node) in chart.nodes.iter().enumerate() {
            let target = Target::Node(index);
            if self.home(target) == root {
                let size = node.size();
                add(target, size, Member::Node(index));
            }
        }
        for (index, group) in chart.groups.iter().enumerate() {
            let target = Target::Group(index);
            if self.home(target) == root && self.is_apart[index] {
                let inner = self.inside(Some(index), group.direction.unwrap_or(direction))?;
                let size = framed(&group.title, inner.size);
                add(target, size, Member::Group(index, inner));
            }
        }
        let links: Vec<usize> = (0..chart.links.len())
            .filter(|&link| self.home(chart.links[link].from) == root)
            .collect();
        for &link in &links {
            let link = &chart.links[link];
            graph.edges.push(Edge {
                from: ends[&link.from],
                to: ends[&link.to],
                length: link.length,
                label: self.room_for_text(link, direction),
            });
        }
        let layout = layered::layout(&graph)?;
        let turn = Turn {
            direction,
            along: layout.size.height,
        };
        let mut scene = Scene {
            size: turned(direction, layout.size),
            ..Scene::default()
        };
        for (&group, rect) in groups.iter().zip(&layout.groups) {
            scene.groups.push((group, turn.rect(*rect)));
        }
        for (&link, route) in links.iter().zip(&layout.routes) {
            let way = if chart.links[link].from == chart.links[link].to {
                match ends[&chart.links[link].from] {
                    End::Node(at) => self.around_itself(link, layout.nodes[at], sizes[at], turn),
                    End::Group(_) => Way::default(),
                }
            } else {
                Way {
                    points: curve(&route.points).map(|p| turn.point(p)).collect(),
                    label: route.label.map(|p| turn.point(p)),
                }
            };
            scene.links.push((link, way));
        }
        for (member, &at) in members.into_iter().zip(&layout.nodes) {
            let center = turn.point(at);
            match member {
                Member::Node(index) => {
                    let node = &chart.nodes[index];
                    let size = node.size();
                    scene.nodes.push((index, Rect::around(center, size)));
                }
                Member::Group(index, inner) => {
                    let title = &chart.groups[index].title;
                    let rect = Rect::around(center, framed(title, inner.size));
                    scene.groups.push((index, rect));
                    let left = rect.x + (rect.width - inner.size.width) / 2.0;
                    let top = rect.y + PADDING + title.size.height;
                    scene.take_in(inner, Point::new(left, top));
                }
            }
        }
        Some(scene)
    }

    /// What a link's text takes along its way. Without one, the texts at both of its ends still
    /// need to be apart.
    fn room_for_text(&self, link: &super::Link, direction: Direction) -> Option<Size> {
        const BOTH_ENDS: Size = Size::new(1.0, 30.0);
        if link.from == link.to {
            return None;
        }
        if !link.label.is_empty() {
            return Some(turned(direction, padded(link.label.size)));
        }
        let widths = [&link.start_label, &link.end_label].map(|label| label.size.width);
        let has_both = widths.iter().all(|&width| width > 0.0);
        let along = if direction.is_sideways() {
            widths.iter().sum()
        } else {
            BOTH_ENDS.height
        };
        has_both.then(|| Size::new(BOTH_ENDS.width, along))
    }

    /// The room between a group's edge and what is in it, in the layout's directions.
    fn padding(&self, group: usize, direction: Direction) -> Extent {
        let title = self.chart.groups[group].title.size;
        let top = PADDING + title.height;
        let extent = |left, right, top, bottom| Extent {
            left,
            right,
            top,
            bottom,
        };
        if self.chart.groups[group].frame == Frame::Lane {
            return match direction {
                Direction::Down | Direction::Right => extent(PADDING, PADDING, top, PADDING),
                Direction::Up | Direction::Left => extent(PADDING, PADDING, PADDING, top),
            };
        }
        // sideways, nothing but its contents makes a group as wide as its title
        let is_in = |target| self.chart.around(target).any(|around| around == group);
        let widest = (0..self.chart.nodes.len())
            .filter(|&node| is_in(Target::Node(node)))
            .map(|node| &self.chart.nodes[node])
            .map(|node| node.size().width)
            .fold(0.0, f32::max);
        let has_links = self
            .chart
            .links
            .iter()
            .any(|l| is_in(l.from) && is_in(l.to));
        let inner = if has_links { 2.0 * widest } else { widest };
        let side = PADDING + ((title.width - inner) / 2.0).max(0.0);
        match direction {
            Direction::Down => extent(PADDING, PADDING, top, PADDING),
            Direction::Up => extent(PADDING, PADDING, PADDING, top),
            Direction::Right | Direction::Left => extent(top, PADDING, side, side),
        }
    }

    /// What links from `target` to itself need beside it.
    fn room_for_loops(&self, target: Target, direction: Direction) -> Size {
        self.loops(target).fold(Size::default(), |room, link| {
            let label = &self.chart.links[link].label;
            let text = turned(direction, padded(label.size)).height;
            Size::new(
                room.width + self.loop_width(link, direction),
                room.height.max(if label.is_empty() { 0.0 } else { text }),
            )
        })
    }

    /// The links from `target` to itself.
    fn loops(&self, target: Target) -> impl Iterator<Item = usize> + '_ {
        let links = self.chart.links.iter().enumerate();
        links
            .filter(move |(_, link)| link.from == target && link.to == target)
            .map(|(index, _)| index)
    }

    /// What one of them takes: its line goes around those before it, its text is beside it.
    fn loop_width(&self, link: usize, direction: Direction) -> f32 {
        let label = &self.chart.links[link].label;
        let text = turned(direction, padded(label.size)).width;
        LOOP + if label.is_empty() { 0.0 } else { text }
    }

    /// The way of a link from a box, whose middle is at `center`, to itself: out on one side of
    /// it and back.
    fn around_itself(&self, link: usize, center: Point, size: Size, turn: Turn) -> Way {
        let index = link;
        let link = &self.chart.links[index];
        let size = turned(turn.direction, size);
        let inner = self.loops(link.from).take_while(|&other| other != index);
        let inner: Vec<f32> = inner
            .map(|other| self.loop_width(other, turn.direction))
            .collect();
        let out = center.x + size.width / 2.0 + inner.iter().sum::<f32>() + LOOP;
        // further out, it leaves further from the middle
        let side = size.height * (0.45 - 0.25 / (1.0 + inner.len() as f32));
        // a curve goes three quarters of the way to the points that pull it, and around the texts
        // of the loops inside it
        let pulled = center.x + (out - center.x) / 0.75;
        let texts = self.loops(link.from).take_while(|&other| other != index);
        let highest = texts
            .map(|other| padded(self.chart.links[other].label.size))
            .map(|size| turned(turn.direction, size).height)
            .fold(0.0, f32::max);
        let bulge = side.max(highest / 1.5) + 8.0;
        let points = cubic([
            Point::new(center.x, center.y - side),
            Point::new(pulled, center.y - bulge),
            Point::new(pulled, center.y + bulge),
            Point::new(center.x, center.y + side),
        ]);
        let label = turned(turn.direction, padded(link.label.size));
        Way {
            points: points.map(|p| turn.point(p)).collect(),
            label: (!link.label.is_empty())
                .then(|| turn.point(Point::new(out + label.width / 2.0, center.y))),
        }
    }
}

/// The layout runs downwards; this turns it the way the chart goes.
#[derive(Clone, Copy)]
struct Turn {
    direction: Direction,
    /// The layout's height.
    along: f32,
}

impl Turn {
    fn point(self, p: Point) -> Point {
        match self.direction {
            Direction::Down => p,
            Direction::Up => Point::new(p.x, self.along - p.y),
            Direction::Right => Point::new(p.y, p.x),
            Direction::Left => Point::new(self.along - p.y, p.x),
        }
    }

    fn rect(self, rect: Rect) -> Rect {
        let corner = Point::new(rect.right(), rect.bottom());
        Rect::between(self.point(Point::new(rect.x, rect.y)), self.point(corner))
    }
}

fn turned(direction: Direction, size: Size) -> Size {
    if direction.is_sideways() {
        size.turned()
    } else {
        size
    }
}

/// A link's text with room around it.
fn padded(size: Size) -> Size {
    Size::new(size.width + 12.0, size.height + 6.0)
}

/// The size of a group around `inner`.
fn framed(title: &Label, inner: Size) -> Size {
    let is_empty = inner.height == 0.0;
    Size::new(
        inner.width.max(title.size.width) + 2.0 * PADDING,
        inner.height + title.size.height + if is_empty { PADDING } else { 2.0 * PADDING },
    )
}

/// A route as a line of short steps: straight along each pair of points, curved between pairs.
fn curve(points: &[Point]) -> impl Iterator<Item = Point> + '_ {
    points.windows(2).enumerate().flat_map(|(index, pair)| {
        let (a, b) = (pair[0], pair[1]);
        let middle = (a.y + b.y) / 2.0;
        let steps = if index % 2 == 0 {
            [a, a, b, b]
        } else {
            [a, Point::new(a.x, middle), Point::new(b.x, middle), b]
        };
        cubic(steps)
    })
}

/// A Bézier curve as a line of short steps.
pub fn cubic(points: [Point; 4]) -> impl Iterator<Item = Point> {
    let is_straight = points[0] == points[1] && points[2] == points[3];
    let steps = if is_straight { 1 } else { 14 };
    (0..=steps).map(move |step| {
        let t = step as f32 / steps as f32;
        let s = 1.0 - t;
        let weights = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        let mut at = Point::default();
        for (point, weight) in points.iter().zip(weights) {
            at = at.moved(point.x * weight, point.y * weight);
        }
        at
    })
}
