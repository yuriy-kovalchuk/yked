//! Placing the nodes of a Sankey diagram: in columns by what comes before what, and up and down
//! by going back and forth between neighbours, as d3-sankey does.

use super::{Alignment, Flow, Sankey};
use crate::mermaid::geometry::{Rect, Size};

const ROUNDS: usize = 24;

pub struct Layout {
    pub size: Size,
    pub nodes: Vec<Rect>,
    /// For each flow, the middle of its band where it leaves and where it enters, and its width.
    pub bands: Vec<(f32, f32, f32)>,
}

/// Places the nodes, each of which needs so much `height` for its name.
pub fn layout(sankey: &Sankey, height: f32, column: f32) -> Layout {
    let columns = columns(sankey);
    let last = columns.iter().copied().max().unwrap_or(0);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); last + 1];
    for (node, &column) in columns.iter().enumerate() {
        members[column].push(node);
    }
    let values = values(sankey);
    let most = members.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let gap = sankey.node_gap.max(height);
    // half of the tallest column, at least, is nodes
    let tall = (gap * most as f32 * 2.0).max(400.0);
    let scale = members.iter().filter_map(|nodes| {
        let sum: f64 = nodes.iter().map(|&node| values[node]).sum();
        let room = tall - gap * (nodes.len() as f32 - 1.0);
        (sum > 0.0).then(|| f64::from(room) / sum)
    });
    let scale = scale.fold(f64::INFINITY, f64::min);
    let scale = if scale.is_finite() { scale } else { 0.0 };
    let heights: Vec<f32> = values.iter().map(|value| (value * scale) as f32).collect();

    let mut column = Columns {
        heights: heights.iter().map(|height| height.max(1.0)).collect(),
        tops: vec![0.0; values.len()],
        gap,
        tall,
        step: column,
    };
    for nodes in &members {
        column.stack(nodes);
    }
    // what flows into each node and out of it, with the node at the other end
    let mut into = vec![Vec::new(); values.len()];
    let mut out = into.clone();
    for flow in &sankey.flows {
        into[flow.to].push((flow.from, flow.value));
        out[flow.from].push((flow.to, flow.value));
    }
    for round in 0..ROUNDS {
        let pull = 0.99_f32.powi(round as i32);
        for nodes in members.iter_mut().skip(1) {
            column.pull(nodes, pull, &into);
        }
        for nodes in members.iter_mut().rev().skip(1) {
            column.pull(nodes, pull, &out);
        }
    }
    let nodes = (0..values.len()).map(|node| {
        let x = columns[node] as f32 * column.step;
        Rect::new(
            x,
            column.tops[node],
            sankey.node_width,
            column.heights[node],
        )
    });
    let nodes: Vec<Rect> = nodes.collect();
    Layout {
        size: Size::new(last as f32 * column.step + sankey.node_width, tall),
        bands: bands(&sankey.flows, &nodes, scale),
        nodes,
    }
}

/// What goes through each node.
pub fn values(sankey: &Sankey) -> Vec<f64> {
    let mut sides = vec![(0.0, 0.0); sankey.nodes.len()];
    for flow in &sankey.flows {
        sides[flow.from].0 += flow.value;
        sides[flow.to].1 += flow.value;
    }
    sides
        .into_iter()
        .map(|(out, into): (f64, f64)| out.max(into))
        .collect()
}

/// The column of each node.
fn columns(sankey: &Sankey) -> Vec<usize> {
    let count = sankey.nodes.len();
    let depths = steps(count, sankey.flows.iter().map(|flow| (flow.from, flow.to)));
    let heights = steps(count, sankey.flows.iter().map(|flow| (flow.to, flow.from)));
    let last = depths.iter().copied().max().unwrap_or(0);
    (0..count)
        .map(|node| match sankey.alignment {
            Alignment::Left => depths[node],
            Alignment::Right => last - heights[node],
            Alignment::Justify if heights[node] == 0 => last,
            Alignment::Center if depths[node] == 0 => {
                let out = sankey.flows.iter().filter(|flow| flow.from == node);
                let nearest = out.map(|flow| depths[flow.to]).min();
                nearest.map_or(0, |depth| depth - 1)
            }
            _ => depths[node],
        })
        .collect()
}

/// The longest way to each node along `edges`, which never lead back.
fn steps(count: usize, edges: impl Iterator<Item = (usize, usize)>) -> Vec<usize> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut waits_for = vec![0; count];
    for (from, to) in edges {
        next[from].push(to);
        waits_for[to] += 1;
    }
    let mut steps = vec![0; count];
    let mut ready: Vec<usize> = (0..count).filter(|&node| waits_for[node] == 0).collect();
    while let Some(node) = ready.pop() {
        for &to in &next[node] {
            steps[to] = steps[to].max(steps[node] + 1);
            waits_for[to] -= 1;
            if waits_for[to] == 0 {
                ready.push(to);
            }
        }
    }
    steps
}

/// The nodes while they are moved up and down.
struct Columns {
    heights: Vec<f32>,
    tops: Vec<f32>,
    gap: f32,
    tall: f32,
    /// From one column to the next.
    step: f32,
}

impl Columns {
    fn middle(&self, node: usize) -> f32 {
        self.tops[node] + self.heights[node] / 2.0
    }

    /// Puts `nodes` under each other, in the middle of the drawing.
    fn stack(&mut self, nodes: &[usize]) {
        let taken: f32 = nodes
            .iter()
            .map(|&node| self.heights[node] + self.gap)
            .sum();
        let mut y = ((self.tall - taken + self.gap) / 2.0).max(0.0);
        for &node in nodes {
            self.tops[node] = y;
            y += self.heights[node] + self.gap;
        }
    }

    /// Moves `nodes` towards the `joined` nodes of each, the more the more flows between them.
    fn pull(&mut self, nodes: &mut [usize], share: f32, joined: &[Vec<(usize, f64)>]) {
        for &node in nodes.iter() {
            let others = joined[node].iter();
            let sums = others.map(|&(other, value)| (f64::from(self.middle(other)) * value, value));
            let (sum, weight) = sums.fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            if weight > 0.0 {
                self.tops[node] += ((sum / weight) as f32 - self.middle(node)) * share;
            }
        }
        nodes.sort_by(|&a, &b| self.middle(a).total_cmp(&self.middle(b)));
        // down from those above, and back up from the lower edge
        let mut free = 0.0;
        for &node in nodes.iter() {
            self.tops[node] = self.tops[node].max(free);
            free = self.tops[node] + self.heights[node] + self.gap;
        }
        let mut free = self.tall;
        for &node in nodes.iter().rev() {
            self.tops[node] = self.tops[node].min(free - self.heights[node]);
            free = self.tops[node] - self.gap;
        }
    }
}

/// Where each flow's band is on both of its nodes, so that bands cross as little as can be.
fn bands(flows: &[Flow], nodes: &[Rect], scale: f64) -> Vec<(f32, f32, f32)> {
    let width = |flow: &Flow| (flow.value * scale) as f32;
    let place = |own: fn(&Flow) -> usize, other: fn(&Flow) -> usize| {
        let mut order: Vec<usize> = (0..flows.len()).collect();
        let key = |index: usize| nodes[other(&flows[index])].center().y;
        order.sort_by(|&a, &b| key(a).total_cmp(&key(b)));
        let mut free: Vec<f32> = nodes.iter().map(|node| node.y).collect();
        let mut places = vec![0.0; flows.len()];
        for index in order {
            let (node, width) = (own(&flows[index]), width(&flows[index]));
            places[index] = free[node] + width / 2.0;
            free[node] += width;
        }
        places
    };
    let out = place(|flow| flow.from, |flow| flow.to);
    let into = place(|flow| flow.to, |flow| flow.from);
    let widths = flows.iter().map(width);
    out.into_iter()
        .zip(into)
        .zip(widths)
        .map(|((out, into), width)| (out, into, width))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::sankey::read;
    use crate::mermaid::source::Source;

    fn columns_of(alignment: &str) -> Vec<usize> {
        let text = format!(
            "%%{{init: {{sankey: {{nodeAlignment: {alignment}}}}}}}%%\nsankey\n\
             a,b,1\nb,c,1\nx,c,1\na,y,1"
        );
        columns(&read(&Source::read(&text)).unwrap())
    }

    #[test]
    fn nodes_are_in_the_column_their_flows_allow() {
        // in the order a, b, c, x, y
        assert_eq!(columns_of("justify"), [0, 1, 2, 0, 2]);
        assert_eq!(columns_of("left"), [0, 1, 2, 0, 1]);
        assert_eq!(columns_of("right"), [0, 1, 2, 1, 2]);
        assert_eq!(columns_of("center"), [0, 1, 2, 1, 1]);
    }

    #[test]
    fn nodes_of_a_column_do_not_meet() {
        let text: String = (0..60)
            .map(|n| format!("a{},b{},{}\n", n % 7, n % 20, n + 1))
            .collect();
        let sankey = read(&Source::read(&format!("sankey\n{text}"))).unwrap();
        let layout = layout(&sankey, 21.0, 200.0);
        for (index, a) in layout.nodes.iter().enumerate() {
            assert!(a.y > -0.1 && a.bottom() < layout.size.height + 0.1, "{a:?}");
            for b in &layout.nodes[index + 1..] {
                let is_apart = a.bottom() + 20.0 < b.y || b.bottom() + 20.0 < a.y;
                assert!(a.x != b.x || is_apart, "{a:?} {b:?}");
            }
        }
    }
}
