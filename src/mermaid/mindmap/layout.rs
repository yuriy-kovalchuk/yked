//! Where a mindmap's nodes go: every node beside its parent, in the middle of its own children.

use super::Node;
use crate::mermaid::geometry::{Point, Size};

/// Between a node and its children, and between one of them and the next.
const ALONG: f32 = 50.0;
const BETWEEN: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The middle of each node, and the side of the root it is on.
pub fn layout(nodes: &[Node], sizes: &[Size]) -> Vec<(Point, Side)> {
    let heights = heights(nodes, sizes);
    let sides = sides(nodes, &heights);
    let mut children_height = [vec![0.0; nodes.len()], vec![0.0; nodes.len()]];
    for (index, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent {
            children_height[sides[index] as usize][parent] += heights[index] + BETWEEN;
        }
    }
    let mut places = vec![(Point::default(), Side::Right); nodes.len()];
    // where the next child of each node starts, on each side
    let mut next = [vec![0.0; nodes.len()], vec![0.0; nodes.len()]];
    for (index, node) in nodes.iter().enumerate() {
        let side = sides[index];
        let mut at = Point::default();
        if let Some(parent) = node.parent {
            let (from, _) = places[parent];
            let out = (sizes[parent].width + sizes[index].width) / 2.0 + ALONG;
            let top = &mut next[side as usize][parent];
            at = Point::new(from.x + out * side.sign(), *top + heights[index] / 2.0);
            *top += heights[index] + BETWEEN;
        }
        places[index] = (at, side);
        for (next, height) in next.iter_mut().zip(&children_height) {
            next[index] = at.y - (height[index] - BETWEEN) / 2.0;
        }
    }
    places
}

/// The height of each node with all that comes from it.
fn heights(nodes: &[Node], sizes: &[Size]) -> Vec<f32> {
    let mut heights = vec![0.0; nodes.len()];
    let mut of_children = vec![0.0; nodes.len()];
    for (index, node) in nodes.iter().enumerate().rev() {
        heights[index] = f32::max(sizes[index].height, of_children[index] - BETWEEN);
        if let Some(parent) = node.parent {
            of_children[parent] += heights[index] + BETWEEN;
        }
    }
    heights
}

/// The side of each node: the root's first children go right, up to about half of the height,
/// and the others left.
fn sides(nodes: &[Node], heights: &[f32]) -> Vec<Side> {
    let children = || {
        nodes
            .iter()
            .zip(heights)
            .filter(|(node, _)| node.depth == 1)
    };
    let total: f32 = children().map(|(_, height)| height).sum();
    let mut before = 0.0;
    let of_branch: Vec<Side> = children()
        .map(|(_, height)| {
            let side = if before < total / 2.0 {
                Side::Right
            } else {
                Side::Left
            };
            before += height;
            side
        })
        .collect();
    nodes
        .iter()
        .map(|node| of_branch.get(node.branch).copied().unwrap_or(Side::Right))
        .collect()
}
