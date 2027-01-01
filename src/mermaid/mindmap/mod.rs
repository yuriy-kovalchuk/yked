//! Mindmaps: a tree that grows to both sides of its root.

mod layout;
mod parse;

pub use parse::read;

use super::chart::shape::Shape;
use super::chart::{Chart, Figure, Grid, Ground, Link, Shaped, Target};
use super::geometry::{Point, Rect};
use super::label::Label;
use super::svg::{Colors, Style, Svg};
use super::{Diagram, Drawing, Error};
use layout::{Side, layout};

#[derive(Debug)]
pub struct Mindmap {
    /// The root first, every other node after its parent.
    nodes: Vec<Node>,
    colors_by_depth: bool,
    grid: Option<Grid>,
}

#[derive(Debug)]
struct Node {
    label: Label,
    shape: &'static Shape,
    parent: Option<usize>,
    depth: usize,
    /// The child of the root it comes from, counted from 0.
    branch: usize,
}

impl Diagram for Mindmap {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let figures: Vec<Shaped> = self
            .nodes
            .iter()
            .map(|node| {
                let style = self.style_of(node, colors);
                Shaped::new(node.label.clone(), node.shape, Ground::Node, style, None)
            })
            .collect();
        if self.grid.is_some() {
            return self.in_grid(figures).draw(colors);
        }
        let sizes: Vec<_> = figures.iter().map(Figure::size).collect();
        let places = layout(&self.nodes, &sizes);
        let mut svg = Svg::default();
        let mut bounds = Rect::default();
        for ((node, &(at, side)), size) in self.nodes.iter().zip(&places).zip(&sizes) {
            bounds = bounds.with(Rect::around(at, *size));
            if let Some(parent) = node.parent {
                let (from, _) = places[parent];
                let out = sizes[parent].width / 2.0 * side.sign();
                // from the root, whose children are all around it, a line starts in its middle
                let start = if node.depth == 1 { 0.0 } else { out };
                let stroke = self.color_of(node, colors);
                let width = (7.0 - 2.0 * node.depth as f32).max(2.0);
                let end = at.moved(-size.width / 2.0 * side.sign(), 0.0);
                branch(
                    &mut svg,
                    from.moved(start, 0.0),
                    end,
                    &Style::line(stroke, width),
                );
            }
        }
        for ((figure, &(at, _)), size) in figures.iter().zip(&places).zip(&sizes) {
            figure.draw(&mut svg, Rect::around(at, *size), colors);
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Mindmap {
    /// The same nodes as a chart, which can be laid out as a grid.
    fn in_grid(&self, nodes: Vec<Shaped>) -> Chart<Shaped> {
        let links = self.nodes.iter().enumerate().filter_map(|(index, node)| {
            let (from, to) = (Target::Node(node.parent?), Target::Node(index));
            Some(Link::new(from, to))
        });
        Chart {
            links: links.collect(),
            grid: self.grid.clone(),
            nodes,
            ..Chart::default()
        }
    }

    fn color_of(&self, node: &Node, colors: &Colors) -> super::Rgb {
        let number = if self.colors_by_depth {
            node.depth - 1
        } else {
            node.branch
        };
        colors.series[number % colors.series.len()]
    }

    fn style_of(&self, node: &Node, colors: &Colors) -> Style {
        if node.parent.is_none() {
            return Style {
                bold: true,
                width: Some("2".to_string()),
                ..Style::default()
            };
        }
        let color = self.color_of(node, colors);
        Style::filled(color, color)
    }
}

/// A curve that leaves and arrives level.
fn branch(svg: &mut Svg, from: Point, to: Point, style: &Style) {
    let middle = (to.x - from.x) / 2.0;
    let (x, y) = (to.x - from.x, to.y - from.y);
    let path = format!("M0 0C{middle:.1} 0 {middle:.1} {y:.1} {x:.1} {y:.1}");
    svg.path(&path, from, style);
}

impl Side {
    fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}
