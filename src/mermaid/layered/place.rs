//! The `x` of everything. Each thing that has one (a node, the bends of an edge, which share
//! theirs so that long lines are straight, a group's left and right edge) must be some way right
//! of its neighbours; within that, each is moved towards what it is joined to until it settles.

use super::order::Ranks;
use super::{BOX_GAP, Chain, Graph, LINE_GAP, Vertex};

/// Times everything is moved; most layouts settle long before.
const ROUNDS: usize = 60;

/// Each vertex's `x`, and each group's left and right edge.
pub fn place(
    graph: &Graph,
    vertices: &[Vertex],
    chains: &[Chain],
    ranks: &Ranks,
) -> (Vec<f32>, Vec<(f32, f32)>) {
    let mut is_split = vec![false; chains.len()];
    // bends that share an `x` may not fit beside each other: those edges get one for each bend
    let (slots, order) = loop {
        let slots = Slots::of(graph, vertices, ranks, &is_split);
        let order = slots.topological();
        if order.len() == slots.right_of.len() {
            break (slots, order);
        }
        let mut is_stuck = vec![true; slots.right_of.len()];
        order.iter().for_each(|&slot| is_stuck[slot] = false);
        let mut has_split = false;
        for (vertex, &slot) in vertices.iter().zip(&slots.of_vertex) {
            if let Some(edge) = vertex.edge.filter(|_| is_stuck[slot]) {
                has_split |= !std::mem::replace(&mut is_split[edge], true);
            }
        }
        if !has_split {
            break (slots, order);
        }
    };
    let xs = slots.settled(&order, &pulls(vertices, chains, &slots.of_vertex));
    let at = |vertex: usize| xs[slots.of_vertex[vertex]];
    let borders = (0..graph.groups.len())
        .map(|group| (xs[2 * group], xs[2 * group + 1]))
        .collect();
    ((0..vertices.len()).map(at).collect(), borders)
}

/// What each slot is joined to, and how hard that pulls.
fn pulls(vertices: &[Vertex], chains: &[Chain], slot: &[usize]) -> Vec<Vec<(usize, f32)>> {
    let count = slot.iter().max().map_or(0, |last| last + 1);
    let mut pulls = vec![Vec::new(); count];
    for pair in chains.iter().flat_map(|chain| chain.vertices.windows(2)) {
        let (a, b) = (slot[pair[0]], slot[pair[1]]);
        if a != b {
            let bends = pair.iter().filter(|&&v| vertices[v].edge.is_some()).count();
            let weight = [1.0, 2.0, 6.0][bends];
            pulls[a].push((b, weight));
            pulls[b].push((a, weight));
        }
    }
    pulls
}

/// The things with an `x`: the groups' left and right edges first, then the vertices.
struct Slots {
    of_vertex: Vec<usize>,
    groups: usize,
    /// The slots right of each one and how far at least; and left of it.
    right_of: Vec<Vec<(usize, f32)>>,
    left_of: Vec<Vec<(usize, f32)>>,
}

impl Slots {
    fn of(graph: &Graph, vertices: &[Vertex], ranks: &Ranks, is_split: &[bool]) -> Self {
        let groups = graph.groups.len();
        let mut count = 2 * groups;
        let mut shared = vec![None; is_split.len()];
        let mut of_vertex = Vec::with_capacity(vertices.len());
        for vertex in vertices {
            let old = vertex
                .edge
                .filter(|&e| !is_split[e])
                .and_then(|e| shared[e]);
            of_vertex.push(old.unwrap_or(count));
            if old.is_none() {
                if let Some(edge) = vertex.edge {
                    shared[edge] = Some(count);
                }
                count += 1;
            }
        }
        let mut slots = Self {
            of_vertex,
            groups,
            right_of: vec![Vec::new(); count],
            left_of: vec![Vec::new(); count],
        };
        for (index, group) in graph.groups.iter().enumerate() {
            slots.keep_apart(2 * index, 2 * index + 1, group.min_width);
        }
        for row in ranks {
            slots.keep_row_apart(graph, vertices, row);
        }
        slots
    }

    fn keep_apart(&mut self, left: usize, right: usize, gap: f32) {
        self.right_of[left].push((right, gap));
        self.left_of[right].push((left, gap));
    }

    /// From left to right through a rank: into and out of groups, from vertex to vertex.
    fn keep_row_apart(&mut self, graph: &Graph, vertices: &[Vertex], row: &[usize]) {
        // the slot before, the room it needs on its right, and whether it is a bend
        let mut before: Option<(usize, f32, bool)> = None;
        let mut inside: &[usize] = &[];
        let end: &[usize] = &[];
        let rows = row.iter().map(|&v| (Some(v), &vertices[v].groups[..]));
        for (vertex, groups) in rows.chain([(None, end)]) {
            let shared = inside
                .iter()
                .zip(groups)
                .take_while(|(a, b)| a == b)
                .count();
            for &group in inside[shared..].iter().rev() {
                if let Some((slot, room, _)) = before {
                    let padding = graph.groups[group].padding.right;
                    self.keep_apart(slot, 2 * group + 1, room + padding);
                }
                before = Some((2 * group + 1, 0.0, false));
            }
            let gap = |before: Option<(usize, f32, bool)>, is_bend: bool| {
                before.map(|(slot, room, was_bend)| {
                    let gap = if is_bend || was_bend {
                        LINE_GAP
                    } else {
                        BOX_GAP
                    };
                    (
                        slot,
                        room + if is_bend && was_bend { gap * 1.5 } else { gap },
                    )
                })
            };
            let mut room_before = gap(before, vertex.is_some_and(|v| is_bend(&vertices[v])));
            for &group in &groups[shared..] {
                let outer = gap(before, false).filter(|_| room_before.is_some());
                let from = if before.is_some_and(|(slot, ..)| slot < 2 * self.groups) {
                    room_before
                } else {
                    outer
                };
                if let Some((slot, room)) = from {
                    self.keep_apart(slot, 2 * group, room);
                }
                before = Some((2 * group, 0.0, false));
                room_before = Some((2 * group, graph.groups[group].padding.left));
            }
            if let Some(vertex) = vertex {
                let (slot, extent) = (self.of_vertex[vertex], vertices[vertex].extent);
                if let Some((left, room)) = room_before {
                    self.keep_apart(left, slot, room + extent.left);
                }
                before = Some((slot, extent.right, is_bend(&vertices[vertex])));
            }
            inside = groups;
        }
    }

    /// The slots, each after all that are left of it; without those in a circle.
    fn topological(&self) -> Vec<usize> {
        let mut waits: Vec<usize> = self.left_of.iter().map(Vec::len).collect();
        let mut order: Vec<usize> = (0..waits.len()).filter(|&slot| waits[slot] == 0).collect();
        let mut next = 0;
        while let Some(&slot) = order.get(next) {
            next += 1;
            for &(right, _) in &self.right_of[slot] {
                waits[right] -= 1;
                if waits[right] == 0 {
                    order.push(right);
                }
            }
        }
        order
    }

    /// The `x` of each slot: all the way left at first, then moved by what pulls at it as far
    /// as its neighbours let it.
    fn settled(&self, order: &[usize], pulls: &[Vec<(usize, f32)>]) -> Vec<f32> {
        let mut xs = vec![0.0f32; self.right_of.len()];
        let low = |xs: &[f32], slot: usize| {
            let bounds = self.left_of[slot].iter().map(|&(left, gap)| xs[left] + gap);
            bounds.fold(f32::MIN, f32::max)
        };
        let high = |xs: &[f32], slot: usize| {
            let bounds = self.right_of[slot]
                .iter()
                .map(|&(right, gap)| xs[right] - gap);
            bounds.fold(f32::MAX, f32::min)
        };
        for &slot in order {
            xs[slot] = low(&xs, slot).max(0.0);
        }
        for round in 0..ROUNDS {
            let mut moved = 0.0f32;
            let mut settle = |slot: usize| {
                let (low, high) = (low(&xs, slot), high(&xs, slot));
                let pulled = pulls.get(slot).filter(|pulls| !pulls.is_empty());
                let wanted = match pulled {
                    // a group is no wider than what is in it
                    _ if slot < 2 * self.groups && slot.is_multiple_of(2) => high,
                    _ if slot < 2 * self.groups => low,
                    Some(pulls) => {
                        let weight: f32 = pulls.iter().map(|(_, weight)| weight).sum();
                        let sum: f32 = pulls.iter().map(|&(to, weight)| xs[to] * weight).sum();
                        sum / weight
                    }
                    None => xs[slot],
                };
                let wanted = if wanted.abs() > 1e30 {
                    xs[slot]
                } else {
                    wanted
                };
                let x = wanted.min(high).max(low);
                moved = moved.max((x - xs[slot]).abs());
                xs[slot] = x;
            };
            if round % 2 == 0 {
                order.iter().rev().for_each(|&slot| settle(slot));
            } else {
                order.iter().for_each(|&slot| settle(slot));
            }
            if moved < 0.2 {
                break;
            }
        }
        xs
    }
}

fn is_bend(vertex: &Vertex) -> bool {
    vertex.edge.is_some()
}
