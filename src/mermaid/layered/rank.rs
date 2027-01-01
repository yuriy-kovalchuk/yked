//! Which rank each node is on: under everything that leads to it, as near as it can be.

use std::collections::HashSet;

use super::{End, Graph};

pub struct Ranking {
    pub ranks: Vec<usize>,
    /// Each edge's upper and lower node, and whether that turns it round: one that would close a
    /// circle is laid upwards.
    pub ends: Vec<(usize, usize, bool)>,
}

/// A node that must be at least `length` under another. Only those of edges pull it near.
struct Arc {
    from: usize,
    to: usize,
    length: usize,
    pulls: bool,
}

pub fn ranks(graph: &Graph, paths: &[Vec<usize>]) -> Ranking {
    let sides = Sides::of(graph, paths);
    let mut arcs = Vec::new();
    // stands between the two sides of an edge that has many nodes on both: each side then needs
    // an arc for each of its nodes, not for each pair
    let mut count = graph.nodes.len();
    // an edge's own arc comes first, then those that keep the rest of a group on its side
    let mut first_arc = Vec::new();
    for edge in &graph.edges {
        let length = edge.length.max(1 + usize::from(edge.label.is_some()));
        let (from, to) = (sides.last(&edge.from), sides.first(&edge.to));
        first_arc.push(arcs.len());
        let mut keep = |from: usize, to: usize, length: usize, pulls: bool| {
            arcs.push(Arc {
                from,
                to,
                length,
                pulls,
            });
        };
        keep(from[0], to[0], length, true);
        if from.len() > 1 && to.len() > 1 {
            from.iter()
                .for_each(|&node| keep(node, count, length, false));
            to.iter().for_each(|&node| keep(count, node, 0, false));
            count += 1;
        } else {
            from[1..]
                .iter()
                .for_each(|&node| keep(node, to[0], length, false));
            to[1..]
                .iter()
                .for_each(|&node| keep(from[0], node, length, false));
        }
    }
    let is_reversed = reversed(count, &arcs);
    for (arc, &turn) in arcs.iter_mut().zip(&is_reversed) {
        if turn {
            std::mem::swap(&mut arc.from, &mut arc.to);
        }
    }
    arcs.iter_mut().for_each(|arc| {
        if arc.from == arc.to {
            arc.length = 0;
        }
    });
    let mut ranks = nearest(count, &arcs);
    ranks.truncate(graph.nodes.len());
    let ends = first_arc
        .iter()
        .map(|&at| (arcs[at].from, arcs[at].to, is_reversed[at]))
        .collect();
    Ranking { ranks, ends }
}

/// The nodes an edge's end stands for. A group's are those nothing in it leads on from, where an
/// edge leaves it, or nothing in it leads to, where one comes in.
struct Sides {
    /// Each node by itself, to be lent out.
    nodes: Vec<usize>,
    first: Vec<Vec<usize>>,
    last: Vec<Vec<usize>>,
}

impl Sides {
    fn of(graph: &Graph, paths: &[Vec<usize>]) -> Self {
        let groups_of = |node: usize| {
            let group = graph.nodes[node].group;
            group.map_or(&[][..], |group| &paths[group])
        };
        // the nodes that lead on, or are led to, inside each group
        let mut leads_on = HashSet::new();
        let mut is_led_to = HashSet::new();
        for edge in &graph.edges {
            let (End::Node(from), End::Node(to)) = (edge.from, edge.to) else {
                continue;
            };
            let pairs = groups_of(from).iter().zip(groups_of(to));
            for (&group, _) in pairs.take_while(|(a, b)| a == b && from != to) {
                leads_on.insert((group, from));
                is_led_to.insert((group, to));
            }
        }
        let mut members = vec![Vec::new(); graph.groups.len()];
        for node in 0..graph.nodes.len() {
            for &group in groups_of(node) {
                members[group].push(node);
            }
        }
        let side = |inner: &HashSet<(usize, usize)>| {
            let of_group = |(group, members): (usize, &Vec<usize>)| {
                let at_it = members
                    .iter()
                    .filter(|&&node| !inner.contains(&(group, node)));
                let side: Vec<usize> = at_it.copied().collect();
                if side.is_empty() {
                    members.clone()
                } else {
                    side
                }
            };
            members.iter().enumerate().map(of_group).collect()
        };
        Self {
            first: side(&is_led_to),
            last: side(&leads_on),
            nodes: (0..graph.nodes.len()).collect(),
        }
    }

    fn first(&self, end: &End) -> &[usize] {
        match *end {
            End::Node(node) => &self.nodes[node..=node],
            End::Group(group) => &self.first[group],
        }
    }

    fn last(&self, end: &End) -> &[usize] {
        match *end {
            End::Node(node) => &self.nodes[node..=node],
            End::Group(group) => &self.last[group],
        }
    }
}

/// Which arcs to turn round so that none close a circle: those that lead back to a node still
/// being walked from, going through them in the order they were written.
fn reversed(count: usize, arcs: &[Arc]) -> Vec<bool> {
    #[derive(Clone, Copy, PartialEq)]
    enum Walk {
        Ahead,
        Open,
        Done,
    }
    let mut leaving = vec![Vec::new(); count];
    for (index, arc) in arcs.iter().enumerate() {
        leaving[arc.from].push(index);
    }
    let mut is_reversed = vec![false; arcs.len()];
    let mut walk = vec![Walk::Ahead; count];
    for root in 0..count {
        if walk[root] != Walk::Ahead {
            continue;
        }
        walk[root] = Walk::Open;
        let mut stack = vec![(root, 0)];
        while let Some((node, next)) = stack.pop() {
            let Some(&index) = leaving[node].get(next) else {
                walk[node] = Walk::Done;
                continue;
            };
            stack.push((node, next + 1));
            let to = arcs[index].to;
            match walk[to] {
                Walk::Open if to != node => is_reversed[index] = true,
                Walk::Ahead => {
                    walk[to] = Walk::Open;
                    stack.push((to, 0));
                }
                _ => {}
            }
        }
    }
    is_reversed
}

/// The ranks that keep every arc's length, with each node then moved to where the arcs that
/// pull at it are shortest.
fn nearest(count: usize, arcs: &[Arc]) -> Vec<usize> {
    let order = topological(count, arcs);
    let mut into = vec![Vec::new(); count];
    let mut out = vec![Vec::new(); count];
    for arc in arcs.iter().filter(|arc| arc.from != arc.to) {
        into[arc.to].push(arc);
        out[arc.from].push(arc);
    }
    let mut ranks = vec![0usize; count];
    for &node in &order {
        let lowest = into[node].iter().map(|arc| ranks[arc.from] + arc.length);
        ranks[node] = lowest.max().unwrap_or(0);
    }
    for round in 0..8 {
        let mut has_moved = false;
        let mut visit = |node: usize| {
            let low = into[node].iter().map(|arc| ranks[arc.from] + arc.length);
            let high = out[node].iter().map(|arc| ranks[arc.to] - arc.length);
            let (Some(high), low) = (high.min(), low.max().unwrap_or(0)) else {
                return;
            };
            let pull = |arcs: &[&Arc]| arcs.iter().filter(|arc| arc.pulls).count();
            let rank = match pull(&into[node]).cmp(&pull(&out[node])) {
                std::cmp::Ordering::Less => high,
                std::cmp::Ordering::Greater => low,
                std::cmp::Ordering::Equal => ranks[node].clamp(low, high.max(low)),
            };
            has_moved |= rank != ranks[node];
            ranks[node] = rank;
        };
        if round % 2 == 0 {
            order.iter().rev().for_each(|&node| visit(node));
        } else {
            order.iter().for_each(|&node| visit(node));
        }
        if !has_moved {
            break;
        }
    }
    let first = ranks.iter().min().copied().unwrap_or(0);
    ranks.iter_mut().for_each(|rank| *rank -= first);
    ranks
}

/// The nodes, each after all that lead to it.
fn topological(count: usize, arcs: &[Arc]) -> Vec<usize> {
    let mut waits = vec![0usize; count];
    let mut out = vec![Vec::new(); count];
    for arc in arcs.iter().filter(|arc| arc.from != arc.to) {
        waits[arc.to] += 1;
        out[arc.from].push(arc.to);
    }
    let mut order: Vec<usize> = (0..count).filter(|&node| waits[node] == 0).collect();
    let mut next = 0;
    while let Some(&node) = order.get(next) {
        next += 1;
        for &to in &out[node] {
            waits[to] -= 1;
            if waits[to] == 0 {
                order.push(to);
            }
        }
    }
    order
}
