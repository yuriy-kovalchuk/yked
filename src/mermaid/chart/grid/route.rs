//! The lines of a grid: across and down, around the boxes they do not join.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use super::Grid;
use super::cells::Placed;
use crate::mermaid::chart::arrange::{Scene, Way, cubic};
use crate::mermaid::chart::{Link, Plan, Target};
use crate::mermaid::geometry::{Point, Rect, Size};

/// Crossings in all; past this, lines go straight.
const MAX_CROSSINGS: usize = 60_000;
/// Steps of the search for all lines together.
const MAX_STEPS: usize = 300_000;
/// What a corner costs, as a length.
const BEND: u32 = 40;
/// Between lines that join the same two boxes.
const BESIDE: f32 = 14.0;
/// How near a line can come to a box it does not join.
const NEAR: f32 = 4.0;

/// Joins what is placed, and moves all of it to where the drawing starts.
pub fn join(plan: &Plan, grid: &Grid, placed: Placed) -> Scene {
    let Placed { mut scene, lanes } = placed;
    let nodes = scene
        .nodes
        .iter()
        .map(|&(node, rect)| (Target::Node(node), rect));
    let groups = scene
        .groups
        .iter()
        .map(|&(group, rect)| (Target::Group(group), rect));
    let rects: HashMap<Target, Rect> = nodes.chain(groups).collect();
    let ports = ports(plan, &rects);
    let mut streets = Streets::new(lanes, &ports, &rects);
    let mut texts: Vec<Rect> = Vec::new();
    for (index, (link, &[from, to])) in plan.links.iter().zip(&ports).enumerate() {
        let points = if link.from == link.to {
            around_itself(rects[&link.from])
        } else if is_around(plan, link) {
            // there is no outside to go around
            Vec::new()
        } else {
            let allowed = |target| is_allowed(plan, link, target);
            let found = streets.find(from, to, allowed);
            found.unwrap_or_else(|| vec![from, to])
        };
        let label = (!link.label.is_empty() && !points.is_empty()).then(|| {
            let at = place_text(link.label.size, &points, &scene, &texts);
            texts.push(Rect::around(at, link.label.size));
            at
        });
        let points = rounded(&points, grid.corner);
        scene.links.push((index, Way { points, label }));
    }
    let boxes = rects.values().copied().chain(texts);
    let points = scene.links.iter().flat_map(|(_, way)| &way.points);
    let points = points.map(|point| Rect::around(*point, Size::default()));
    let bounds = boxes.chain(points).reduce(Rect::with).unwrap_or_default();
    let mut all = Scene {
        size: Size::new(bounds.width, bounds.height),
        ..Scene::default()
    };
    all.take_in(scene, Point::new(-bounds.x, -bounds.y));
    all
}

/// Where each link starts and ends: the middle of its boxes, or beside that where more links
/// join the same two.
fn ports(plan: &Plan, rects: &HashMap<Target, Rect>) -> Vec<[Point; 2]> {
    let pair = |link: &Link| {
        let number = |target| match target {
            Target::Node(node) => (0, node),
            Target::Group(group) => (1, group),
        };
        let (from, to) = (number(link.from), number(link.to));
        (from.min(to), from.max(to))
    };
    let mut counts: HashMap<_, (usize, usize)> = HashMap::new();
    for link in plan.links {
        counts.entry(pair(link)).or_default().0 += 1;
    }
    let links = plan.links.iter().map(|link| {
        let (count, next) = counts.get_mut(&pair(link)).expect("all links are counted");
        let order = *next as f32 - (*count - 1) as f32 / 2.0;
        *next += 1;
        // both boxes have room for all of them
        let (from, to) = (rects[&link.from], rects[&link.to]);
        let step = |a: f32, b: f32| ((a.min(b) - 8.0).max(0.0) / *count as f32).min(BESIDE) * order;
        let (dx, dy) = (step(from.width, to.width), step(from.height, to.height));
        [from, to].map(|rect| rect.center().moved(dx, dy))
    });
    links.collect()
}

fn is_around(plan: &Plan, link: &Link) -> bool {
    let is_in = |inner: Target, outer: Target| matches!(outer, Target::Group(group) if plan.around(inner).any(|around| around == group));
    is_in(link.from, link.to) || is_in(link.to, link.from)
}

/// Whether `link` can go through `target`: one of its ends, what that is in, or what is in it.
fn is_allowed(plan: &Plan, link: &Link, target: Target) -> bool {
    [link.from, link.to].into_iter().any(|end| {
        let is_outer =
            matches!(target, Target::Group(group) if plan.around(end).any(|g| g == group));
        let is_inner =
            matches!(end, Target::Group(group) if plan.around(target).any(|g| g == group));
        end == target || is_outer || is_inner
    })
}

/// A line out of the right side of a box, and back into it.
fn around_itself(rect: Rect) -> Vec<Point> {
    let center = rect.center();
    let side = (rect.height / 4.0).min(12.0);
    let out = rect.right() + 26.0;
    vec![
        center.moved(0.0, -side),
        Point::new(out, center.y - side),
        Point::new(out, center.y + side),
        center.moved(0.0, side),
    ]
}

/// What the search for a way has found so far. It is kept from link to link, as most of them
/// reach only a small part of the grid. A state is a crossing and whether the way there went
/// down.
struct Reached {
    costs: Vec<u32>,
    before: Vec<usize>,
    /// The states with a cost.
    states: Vec<usize>,
}

impl Reached {
    fn new(crossings: usize) -> Self {
        Self {
            costs: vec![u32::MAX; 2 * crossings],
            before: vec![usize::MAX; 2 * crossings],
            states: Vec::new(),
        }
    }

    fn set(&mut self, state: usize, cost: u32, before: usize) {
        if self.costs[state] == u32::MAX {
            self.states.push(state);
        }
        self.costs[state] = cost;
        self.before[state] = before;
    }

    fn clear(&mut self) {
        for state in self.states.drain(..) {
            self.costs[state] = u32::MAX;
            self.before[state] = usize::MAX;
        }
    }
}

/// The lines links can go along, and what stands on them between each two crossings.
struct Streets {
    xs: Vec<f32>,
    ys: Vec<f32>,
    /// By crossing, what stands between it and the next to the right, and the next below.
    blocked: [Vec<Vec<Target>>; 2],
    /// How many links go there.
    used: [Vec<u32>; 2],
    reached: Reached,
    steps: usize,
}

impl Streets {
    fn new(lanes: [Vec<f32>; 2], ports: &[[Point; 2]], rects: &HashMap<Target, Rect>) -> Self {
        let sorted = |mut lanes: Vec<f32>| {
            lanes.sort_by(f32::total_cmp);
            lanes.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            lanes
        };
        let [mut xs, mut ys] = lanes;
        xs.extend(ports.iter().flatten().map(|port| port.x));
        ys.extend(ports.iter().flatten().map(|port| port.y));
        let (xs, ys) = (sorted(xs), sorted(ys));
        let count = xs.len() * ys.len();
        let count = if count > MAX_CROSSINGS { 0 } else { count };
        let mut streets = Self {
            blocked: [vec![Vec::new(); count], vec![Vec::new(); count]],
            used: [vec![0; count], vec![0; count]],
            reached: Reached::new(count),
            steps: 0,
            xs,
            ys,
        };
        if count > 0 {
            for (&target, &rect) in rects {
                streets.block(target, rect);
            }
        }
        streets
    }

    fn block(&mut self, target: Target, rect: Rect) {
        let across = (rect.x - NEAR, rect.right() + NEAR);
        let down = (rect.y - NEAR, rect.bottom() + NEAR);
        // the crossings in it, and the one before those
        let range = |lanes: &[f32], (start, end): (f32, f32)| {
            let first = lanes.partition_point(|&lane| lane <= start);
            (first, lanes.partition_point(|&lane| lane < end))
        };
        let (left, right) = range(&self.xs, across);
        let (top, bottom) = range(&self.ys, down);
        let width = self.xs.len();
        for y in top..bottom {
            for x in left.saturating_sub(1)..right {
                self.blocked[0][y * width + x].push(target);
            }
        }
        for y in top.saturating_sub(1)..bottom {
            for x in left..right {
                self.blocked[1][y * width + x].push(target);
            }
        }
    }

    fn nearest(lanes: &[f32], at: f32) -> usize {
        let after = lanes.partition_point(|&lane| lane < at);
        let near = after.saturating_sub(1)..(after + 1).min(lanes.len());
        let found = near.min_by(|&a, &b| (lanes[a] - at).abs().total_cmp(&(lanes[b] - at).abs()));
        found.unwrap_or(0)
    }

    /// The shortest way with few corners between two places, or `None` when there is none.
    fn find(
        &mut self,
        from: Point,
        to: Point,
        allowed: impl Fn(Target) -> bool,
    ) -> Option<Vec<Point>> {
        let width = self.xs.len();
        let count = self.blocked[0].len();
        if count == 0 || self.steps > MAX_STEPS {
            return None;
        }
        let crossing =
            |at: Point| Self::nearest(&self.ys, at.y) * width + Self::nearest(&self.xs, at.x);
        let (start, goal) = (crossing(from), crossing(to));
        let place = |at: usize| Point::new(self.xs[at % width], self.ys[at / width]);
        let end = place(goal);
        let left = |at: usize| {
            let at = place(at);
            ((at.x - end.x).abs() + (at.y - end.y).abs()) as u32
        };
        self.reached.clear();
        let mut next = BinaryHeap::new();
        for state in [2 * start, 2 * start + 1] {
            self.reached.set(state, 0, usize::MAX);
            next.push(Reverse((left(start), 0, state)));
        }
        let mut found = None;
        while let Some(Reverse((_, cost, state))) = next.pop() {
            let (at, was_down) = (state / 2, state % 2);
            if at == goal {
                found = Some(state);
                break;
            }
            if cost > self.reached.costs[state] {
                continue;
            }
            self.steps += 1;
            let ways = [
                // where to, which street, and the crossing it starts at
                (at % width + 1 < width).then(|| (at + 1, 0, at)),
                (!at.is_multiple_of(width)).then(|| (at - 1, 0, at - 1)),
                (at + width < count).then(|| (at + width, 1, at)),
                (at >= width).then(|| (at - width, 1, at - width)),
            ];
            for (to, is_down, street) in ways.into_iter().flatten() {
                let state_there = 2 * to + is_down;
                // no street makes the way there shorter than the one here
                if self.reached.costs[state_there] <= cost {
                    continue;
                }
                let (a, b) = (place(at), place(to));
                let length = ((a.x - b.x).abs() + (a.y - b.y).abs()).ceil() as u32;
                let bend = if is_down == was_down { 0 } else { BEND };
                let used = self.used[is_down][street].min(3);
                let shared = used.saturating_mul(length.saturating_add(12));
                let steps = [length, bend, shared];
                let cost = steps.into_iter().fold(cost, u32::saturating_add);
                let on_it = &self.blocked[is_down][street];
                if cost < self.reached.costs[state_there] && on_it.iter().all(|&on| allowed(on)) {
                    self.reached.set(state_there, cost, state);
                    next.push(Reverse((cost.saturating_add(left(to)), cost, state_there)));
                }
            }
        }
        let mut state = found?;
        let mut way = vec![state / 2];
        while self.reached.before[state] != usize::MAX {
            state = self.reached.before[state];
            way.push(state / 2);
        }
        way.reverse();
        let points: Vec<Point> = way.iter().map(|&at| place(at)).collect();
        for pair in way.windows(2) {
            let is_down = usize::from(pair[0].abs_diff(pair[1]) != 1 || width == 1);
            self.used[is_down][pair[0].min(pair[1])] += 1;
        }
        Some(corners(&points))
    }
}

/// `points` without those on a straight line between others.
fn corners(points: &[Point]) -> Vec<Point> {
    let mut corners: Vec<Point> = Vec::new();
    for &point in points {
        if let [.., a, b] = corners[..]
            && ((a.x == b.x && b.x == point.x) || (a.y == b.y && b.y == point.y))
        {
            corners.pop();
        }
        corners.push(point);
    }
    corners
}

/// A way with its corners made round, as a line of short steps.
fn rounded(points: &[Point], radius: f32) -> Vec<Point> {
    let mut way: Vec<Point> = points.first().copied().into_iter().collect();
    for corner in points.windows(3) {
        let (a, b, c) = (corner[0], corner[1], corner[2]);
        // no further than to the middle of each side
        let towards = |other: Point| {
            let (dx, dy) = (other.x - b.x, other.y - b.y);
            let length = dx.hypot(dy).max(0.01);
            let part = radius.min(length / 2.0) / length;
            b.moved(dx * part, dy * part)
        };
        if radius < 0.5 {
            way.push(b);
        } else {
            way.extend(cubic([towards(a), b, b, towards(c)]));
        }
    }
    way.extend(points.last().copied().filter(|_| points.len() > 1));
    way
}

/// The place for a text on a way: on its longest part where nothing else stands.
fn place_text(size: Size, points: &[Point], scene: &Scene, texts: &[Rect]) -> Point {
    let mut parts: Vec<(Point, Point)> = points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let length = |(a, b): &(Point, Point)| (a.x - b.x).hypot(a.y - b.y);
    parts.sort_by(|a, b| length(b).total_cmp(&length(a)));
    let places = parts.iter().flat_map(|&(a, b)| {
        [0.5, 0.35, 0.65, 0.2, 0.8].map(|part| a.moved((b.x - a.x) * part, (b.y - a.y) * part))
    });
    let is_free = |at: &Point| {
        let room = Rect::around(*at, Size::new(size.width + 6.0, size.height));
        let is_apart = |other: Rect| {
            room.right() <= other.x
                || other.right() <= room.x
                || room.bottom() <= other.y
                || other.bottom() <= room.y
        };
        let mut boxes = scene
            .nodes
            .iter()
            .map(|&(_, rect)| rect)
            .chain(texts.iter().copied());
        boxes.all(is_apart)
    };
    let mut places = places.peekable();
    let first = places.peek().copied().unwrap_or_default();
    places.find(is_free).unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_around_what_it_does_not_join() {
        let node = |index: usize, x: f32| (Target::Node(index), Rect::new(x, 0.0, 50.0, 40.0));
        let rects: HashMap<Target, Rect> = [node(0, 0.0), node(1, 100.0), node(2, 200.0)].into();
        let ends = [
            rects[&Target::Node(0)].center(),
            rects[&Target::Node(2)].center(),
        ];
        let lanes = [vec![-10.0, 75.0, 175.0, 260.0], vec![-10.0, 50.0]];
        let mut streets = Streets::new(lanes, &[ends], &rects);
        let way = streets
            .find(ends[0], ends[1], |target| target != Target::Node(1))
            .unwrap();
        assert!(way.len() >= 4);
        for pair in way.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.x == b.x || a.y == b.y);
            let part = Rect::between(a, b);
            let middle = rects[&Target::Node(1)];
            let is_apart = part.right() < middle.x
                || part.x > middle.right()
                || part.bottom() < middle.y
                || part.y > middle.bottom();
            assert!(is_apart, "{way:?}");
        }
        // the next one does not go the same way
        let other = streets
            .find(ends[0], ends[1], |target| target != Target::Node(1))
            .unwrap();
        assert_ne!(way, other);
        // and a box all around leaves no way out
        streets.block(Target::Group(0), Rect::new(60.0, -900.0, 5.0, 1800.0));
        assert_eq!(
            streets.find(ends[0], ends[1], |target| matches!(target, Target::Node(_))),
            None
        );
    }
}
