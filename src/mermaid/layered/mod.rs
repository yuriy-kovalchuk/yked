//! Places boxes joined by lines, rank under rank, as dagre does for Mermaid: [`rank`] puts
//! every box under those that lead to it, [`order`] sorts each rank so that few lines cross,
//! and [`place`] gives everything its `x`. Groups stay together and never overlap a box that is
//! not in them. It always runs downwards; what runs sideways is turned by its caller.

mod order;
mod place;
mod rank;

use std::collections::HashSet;

use super::geometry::{Point, Rect, Size};

/// Between two ranks, and between neighbours in one.
const RANK_GAP: f32 = 44.0;
const BOX_GAP: f32 = 36.0;
/// Between a line and its neighbours.
const LINE_GAP: f32 = 14.0;

/// More boxes and bends than this are not worth the wait.
const MAX_VERTICES: usize = 6000;

/// The room something takes around its middle.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Extent {
    pub fn of(size: Size) -> Self {
        Self {
            left: size.width / 2.0,
            right: size.width / 2.0,
            top: size.height / 2.0,
            bottom: size.height / 2.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Node {
    pub extent: Extent,
    pub group: Option<usize>,
}

/// A group of nodes in a box. It holds at least one, and its parent comes before it in
/// [`Graph::groups`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Group {
    pub parent: Option<usize>,
    /// The room between its edge and what is in it.
    pub padding: Extent,
    pub min_width: f32,
    /// Whether it goes through all ranks, in the order of [`Graph::groups`] with the others that
    /// do. Such a one can be empty.
    pub is_lane: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Node(usize),
    Group(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct Edge {
    pub from: End,
    pub to: End,
    /// How many ranks it spans at least.
    pub length: usize,
    pub label: Option<Size>,
}

/// Where everything went.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub nodes: Vec<Point>,
    pub groups: Vec<Rect>,
    pub routes: Vec<Route>,
    pub size: Size,
}

/// An edge's way: straight down (or up) between each pair of points, in a curve from one pair
/// to the next. It starts and ends in the middle of its boxes' height.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    pub label: Option<Point>,
}

/// A place in a rank: a node, a bend of a long edge, or a stand-in that keeps a group's room in
/// a rank where it has no node.
#[derive(Debug, Clone, Default)]
struct Vertex {
    rank: usize,
    extent: Extent,
    /// The groups it is in, the outermost first.
    groups: Vec<usize>,
    /// The edge it is a bend of.
    edge: Option<usize>,
}

/// An edge laid downwards: its vertices from top to bottom.
#[derive(Debug, Clone, Default)]
struct Chain {
    vertices: Vec<usize>,
    is_reversed: bool,
    /// Which of its vertices holds its label.
    label: Option<usize>,
}

/// Lays `graph` out; `None` when it is too large.
pub fn layout(graph: &Graph) -> Option<Layout> {
    if graph.nodes.is_empty() {
        return Some(Layout::default());
    }
    let paths: Vec<Vec<usize>> = (0..graph.groups.len()).map(|g| path(graph, g)).collect();
    let ranking = rank::ranks(graph, &paths);
    let (vertices, chains, spans) = vertices_of(graph, &paths, &ranking)?;
    let lanes: Vec<usize> = (0..graph.groups.len())
        .filter(|&group| graph.groups[group].is_lane)
        .collect();
    let order = order::order(&vertices, &chains, graph.groups.len(), &lanes);
    let (xs, borders) = place::place(graph, &vertices, &chains, &order);
    let rows = Rows::of(graph, &vertices, &spans);
    let mut groups = group_boxes(graph, &borders, &spans, &rows);
    join(&mut groups, &lanes);
    let nodes: Vec<Point> = (0..graph.nodes.len())
        .map(|node| Point::new(xs[node], rows.middle[vertices[node].rank]))
        .collect();
    let routes = routes(&vertices, &chains, &xs, &rows);
    Some(at_origin(graph, nodes, groups, routes))
}

/// The groups around `group`, the outermost first, and itself.
fn path(graph: &Graph, group: usize) -> Vec<usize> {
    let mut path = vec![group];
    while let Some(parent) = graph.groups[path[path.len() - 1]].parent {
        path.push(parent);
    }
    path.reverse();
    path
}

type Spans = Vec<Option<(usize, usize)>>;

/// The vertices (the nodes first, then bends and stand-ins), each edge's chain of them, and the
/// first and last rank of each group.
fn vertices_of(
    graph: &Graph,
    paths: &[Vec<usize>],
    ranking: &rank::Ranking,
) -> Option<(Vec<Vertex>, Vec<Chain>, Spans)> {
    let mut vertices: Vec<Vertex> = graph
        .nodes
        .iter()
        .zip(&ranking.ranks)
        .map(|(node, &rank)| Vertex {
            rank,
            extent: node.extent,
            groups: node.group.map_or_else(Vec::new, |g| paths[g].clone()),
            edge: None,
        })
        .collect();
    let mut spans: Spans = vec![None; graph.groups.len()];
    for vertex in &vertices {
        for &group in &vertex.groups {
            let (first, last) = spans[group].unwrap_or((vertex.rank, vertex.rank));
            spans[group] = Some((first.min(vertex.rank), last.max(vertex.rank)));
        }
    }
    let last = vertices.iter().map(|vertex| vertex.rank).max().unwrap_or(0);
    for (span, group) in spans.iter_mut().zip(&graph.groups) {
        if group.is_lane {
            *span = Some((0, last));
        }
    }
    let covers = |group: usize, rank: usize| {
        spans[group].is_some_and(|(first, last)| (first..=last).contains(&rank))
    };
    let mut chains = Vec::new();
    for (index, edge) in graph.edges.iter().enumerate() {
        let (from, to, is_reversed) = ranking.ends[index];
        let (top, bottom) = (vertices[from].rank, vertices[to].rank);
        let mut chain = Chain {
            vertices: vec![from],
            is_reversed,
            label: None,
        };
        let middle = (top + bottom).div_ceil(2);
        for rank in top + 1..bottom {
            // a bend stays in the group its edge comes from, then in the one it goes to
            let inside = |vertex: usize| {
                let groups = &vertices[vertex].groups;
                let depth = groups.iter().take_while(|&&g| covers(g, rank)).count();
                groups[..depth].to_vec()
            };
            let (above, below) = (inside(from), inside(to));
            let groups = if above.len() >= below.len() {
                above
            } else {
                below
            };
            let label = edge.label.filter(|_| rank == middle);
            if label.is_some() {
                chain.label = Some(vertices.len());
            }
            chain.vertices.push(vertices.len());
            vertices.push(Vertex {
                rank,
                extent: label.map_or_else(Extent::default, Extent::of),
                groups,
                edge: Some(index),
            });
        }
        chain.vertices.push(to);
        chains.push(chain);
        if vertices.len() > MAX_VERTICES {
            return None;
        }
    }
    let places = |v: &Vertex| {
        let rank = v.rank;
        v.groups.iter().map(move |&g| (g, rank)).collect::<Vec<_>>()
    };
    let mut is_held: HashSet<(usize, usize)> = vertices.iter().flat_map(places).collect();
    // inner groups first: what keeps their room keeps that of those around them too
    for (group, span) in spans.iter().enumerate().rev() {
        let Some((first, last)) = *span else { continue };
        for rank in first..=last {
            if vertices.len() > MAX_VERTICES {
                return None;
            }
            if !is_held.contains(&(group, rank)) {
                is_held.extend(paths[group].iter().map(|&around| (around, rank)));
                vertices.push(Vertex {
                    rank,
                    groups: paths[group].clone(),
                    ..Vertex::default()
                });
            }
        }
    }
    (vertices.len() <= MAX_VERTICES).then_some((vertices, chains, spans))
}

/// The heights of the ranks.
struct Rows {
    top: Vec<f32>,
    middle: Vec<f32>,
    bottom: Vec<f32>,
}

impl Rows {
    /// Each rank as high as its highest vertex, with room between them for the edges of the
    /// groups that end and start there.
    fn of(graph: &Graph, vertices: &[Vertex], spans: &Spans) -> Self {
        let count = vertices.iter().map(|v| v.rank).max().unwrap_or(0) + 1;
        let mut above = vec![0.0f32; count];
        let mut below = vec![0.0f32; count];
        let mut starts = vec![0.0f32; count];
        let mut ends = vec![0.0f32; count];
        for vertex in vertices {
            let rank = vertex.rank;
            above[rank] = above[rank].max(vertex.extent.top);
            below[rank] = below[rank].max(vertex.extent.bottom);
            let around = vertex.groups.iter().filter_map(|&g| Some((g, spans[g]?)));
            let (mut start, mut end) = (0.0, 0.0);
            for (group, (first, last)) in around {
                let padding = graph.groups[group].padding;
                start += if first == rank { padding.top } else { 0.0 };
                end += if last == rank { padding.bottom } else { 0.0 };
            }
            starts[rank] = starts[rank].max(start);
            ends[rank] = ends[rank].max(end);
        }
        let mut rows = Self {
            top: Vec::new(),
            middle: Vec::new(),
            bottom: Vec::new(),
        };
        let mut y = 0.0;
        for rank in 0..count {
            y += starts[rank];
            rows.top.push(y);
            rows.middle.push(y + above[rank]);
            y += above[rank] + below[rank];
            rows.bottom.push(y);
            y += ends[rank] + RANK_GAP;
        }
        rows
    }
}

fn group_boxes(graph: &Graph, borders: &[(f32, f32)], spans: &Spans, rows: &Rows) -> Vec<Rect> {
    let mut boxes = vec![Rect::default(); graph.groups.len()];
    let mut inner: Vec<Option<(f32, f32)>> = spans
        .iter()
        .map(|span| span.map(|(first, last)| (rows.top[first], rows.bottom[last])))
        .collect();
    // a group's parent comes before it, so going backwards every group is done before its parent
    for group in (0..graph.groups.len()).rev() {
        let Some((top, bottom)) = inner[group] else {
            continue;
        };
        let Group {
            parent, padding, ..
        } = graph.groups[group];
        let (top, bottom) = (top - padding.top, bottom + padding.bottom);
        let (left, right) = borders[group];
        boxes[group] = Rect::new(left, top, right - left, bottom - top);
        if let Some((outer_top, outer_bottom)) = parent.and_then(|p| inner[p].as_mut()) {
            *outer_top = outer_top.min(top);
            *outer_bottom = outer_bottom.max(bottom);
        }
    }
    boxes
}

/// Makes lanes that stand beside each other meet, and all of them as long as the longest.
fn join(boxes: &mut [Rect], lanes: &[usize]) {
    let top = lanes
        .iter()
        .map(|&lane| boxes[lane].y)
        .fold(f32::MAX, f32::min);
    let bottom = lanes
        .iter()
        .map(|&lane| boxes[lane].bottom())
        .fold(f32::MIN, f32::max);
    for &lane in lanes {
        (boxes[lane].y, boxes[lane].height) = (top, bottom - top);
    }
    for pair in lanes.windows(2) {
        let middle = (boxes[pair[0]].right() + boxes[pair[1]].x) / 2.0;
        boxes[pair[0]].width = middle - boxes[pair[0]].x;
        boxes[pair[1]].width += boxes[pair[1]].x - middle;
        boxes[pair[1]].x = middle;
    }
}

fn routes(vertices: &[Vertex], chains: &[Chain], xs: &[f32], rows: &Rows) -> Vec<Route> {
    // the lines that leave a box on one side leave it side by side, in the order they go
    let mut sides: Vec<[Vec<(f32, usize)>; 2]> = vec![Default::default(); vertices.len()];
    for (index, chain) in chains.iter().enumerate() {
        if let [first, second, .., before, last] | [first, second @ before, last] =
            chain.vertices[..]
        {
            sides[first][1].push((xs[second], index));
            sides[last][0].push((xs[before], index));
        } else if let [first, last] = chain.vertices[..] {
            sides[first][1].push((xs[last], index));
            sides[last][0].push((xs[first], index));
        }
    }
    let mut port = |vertex: usize, side: usize, edge: usize| {
        let lines = &mut sides[vertex][side];
        lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let at = lines.iter().position(|&(_, e)| e == edge).unwrap_or(0);
        let extent = vertices[vertex].extent;
        let room = extent.left.min(extent.right) * 1.1;
        let step = (room / lines.len() as f32).min(24.0);
        xs[vertex] + (at as f32 - (lines.len() as f32 - 1.0) / 2.0) * step
    };
    chains
        .iter()
        .enumerate()
        .map(|(edge, chain)| {
            let (first, last) = (chain.vertices[0], chain.vertices[chain.vertices.len() - 1]);
            if first == last {
                return Route::default();
            }
            let (top, bottom) = (vertices[first].rank, vertices[last].rank);
            let x = port(first, 1, edge);
            let mut points = vec![
                Point::new(x, rows.middle[top]),
                Point::new(x, rows.bottom[top]),
            ];
            for &bend in &chain.vertices[1..chain.vertices.len() - 1] {
                let rank = vertices[bend].rank;
                points.push(Point::new(xs[bend], rows.top[rank]));
                points.push(Point::new(xs[bend], rows.bottom[rank]));
            }
            let x = port(last, 0, edge);
            points.push(Point::new(x, rows.top[bottom]));
            points.push(Point::new(x, rows.middle[bottom]));
            if chain.is_reversed {
                points.reverse();
            }
            let label = chain
                .label
                .map(|v| Point::new(xs[v], rows.middle[vertices[v].rank]));
            Route { points, label }
        })
        .collect()
}

/// Everything moved so that it starts at 0, 0, and the room it takes.
fn at_origin(
    graph: &Graph,
    mut nodes: Vec<Point>,
    mut groups: Vec<Rect>,
    mut routes: Vec<Route>,
) -> Layout {
    let (mut low, mut high) = (
        Point::new(f32::MAX, f32::MAX),
        Point::new(f32::MIN, f32::MIN),
    );
    let mut cover = |left: f32, top: f32, right: f32, bottom: f32| {
        low = Point::new(low.x.min(left), low.y.min(top));
        high = Point::new(high.x.max(right), high.y.max(bottom));
    };
    for (at, node) in nodes.iter().zip(&graph.nodes) {
        let e = node.extent;
        cover(at.x - e.left, at.y - e.top, at.x + e.right, at.y + e.bottom);
    }
    for group in &groups {
        if group.width > 0.0 {
            cover(group.x, group.y, group.right(), group.bottom());
        }
    }
    for (route, edge) in routes.iter().zip(&graph.edges) {
        for p in &route.points {
            cover(p.x - 2.0, p.y, p.x + 2.0, p.y);
        }
        if let (Some(at), Some(size)) = (route.label, edge.label) {
            let rect = Rect::around(at, size);
            cover(rect.x, rect.y, rect.right(), rect.bottom());
        }
    }
    for point in nodes
        .iter_mut()
        .chain(routes.iter_mut().flat_map(|r| &mut r.points))
    {
        *point = point.moved(-low.x, -low.y);
    }
    for route in &mut routes {
        route.label = route.label.map(|at| at.moved(-low.x, -low.y));
    }
    for group in &mut groups {
        *group = group.moved(-low.x, -low.y);
    }
    Layout {
        nodes,
        groups,
        routes,
        size: Size::new(high.x - low.x, high.y - low.y),
    }
}

#[cfg(test)]
mod tests;
