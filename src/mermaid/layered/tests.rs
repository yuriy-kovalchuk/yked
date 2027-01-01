use super::*;

/// A graph of `count` boxes of 60 by 30 joined by `edges`, each box in the group `groups` says.
fn graph(edges: &[(usize, usize)], groups: &[Option<usize>]) -> Graph {
    let node = |&group: &Option<usize>| Node {
        extent: Extent::of(Size::new(60.0, 30.0)),
        group,
    };
    let edge = |&(from, to): &(usize, usize)| Edge {
        from: End::Node(from),
        to: End::Node(to),
        length: 1,
        label: None,
    };
    let count = groups.iter().flatten().max().map_or(0, |last| last + 1);
    let group = Group {
        parent: None,
        padding: Extent {
            left: 10.0,
            right: 10.0,
            top: 20.0,
            bottom: 10.0,
        },
        min_width: 0.0,
        is_lane: false,
    };
    Graph {
        nodes: groups.iter().map(node).collect(),
        edges: edges.iter().map(edge).collect(),
        groups: vec![group; count],
    }
}

fn boxes(graph: &Graph, layout: &Layout) -> Vec<Rect> {
    let size = |e: Extent| Size::new(e.left + e.right, e.top + e.bottom);
    let nodes = graph.nodes.iter().zip(&layout.nodes);
    nodes
        .map(|(node, &at)| Rect::around(at, size(node.extent)))
        .collect()
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// That no two boxes overlap, and groups hold their boxes and no others.
fn assert_apart(graph: &Graph, layout: &Layout) {
    let boxes = boxes(graph, layout);
    for (i, &a) in boxes.iter().enumerate() {
        for (j, &b) in boxes.iter().enumerate().skip(i + 1) {
            assert!(!overlap(a, b), "{i} and {j}: {a:?} {b:?}");
        }
        for (g, &group) in layout.groups.iter().enumerate() {
            let is_in = graph.nodes[i].group == Some(g);
            let is_held = group.x <= a.x && a.right() <= group.right();
            assert!(if is_in { is_held } else { !overlap(a, group) }, "{i} {g}");
        }
    }
}

#[test]
fn a_row_goes_straight_down() {
    let graph = graph(&[(0, 1), (1, 2)], &[None; 3]);
    let layout = layout(&graph).unwrap();
    let [a, b, c] = layout.nodes[..] else {
        panic!("three boxes")
    };
    assert!(a.y < b.y && b.y < c.y);
    assert!((a.x - b.x).abs() < 0.5 && (b.x - c.x).abs() < 0.5);
}

#[test]
fn a_box_stands_over_the_middle_of_those_it_leads_to() {
    let graph = graph(&[(0, 1), (0, 2), (1, 3), (2, 3)], &[None; 4]);
    let layout = layout(&graph).unwrap();
    assert_apart(&graph, &layout);
    let [a, b, c, d] = layout.nodes[..] else {
        panic!("four boxes")
    };
    assert!(b.x < c.x, "in the order they were written");
    assert!((a.x - (b.x + c.x) / 2.0).abs() < 1.0, "{a:?} {b:?} {c:?}");
    assert!((a.x - d.x).abs() < 1.0);
}

#[test]
fn an_edge_back_goes_up() {
    let graph = graph(&[(0, 1), (1, 2), (2, 0)], &[None; 3]);
    let layout = layout(&graph).unwrap();
    assert!(layout.nodes[0].y < layout.nodes[2].y);
    let back = &layout.routes[2].points;
    assert!(back[0].y > back[back.len() - 1].y);
}

#[test]
fn lines_that_need_not_cross_do_not() {
    // written so that the order they come in crosses them
    let graph = graph(&[(0, 5), (1, 4), (2, 3)], &[None; 6]);
    let layout = layout(&graph).unwrap();
    for (from, to) in [(0, 5), (1, 4), (2, 3)] {
        let (a, b) = (layout.nodes[from], layout.nodes[to]);
        assert!((a.x - b.x).abs() < 1.0);
    }
}

#[test]
fn groups_hold_their_boxes_and_no_others() {
    let (one, two) = (Some(0), Some(1));
    let edges = [(0, 1), (2, 3), (4, 1), (4, 5), (1, 3), (5, 3), (0, 6)];
    let graph = graph(&edges, &[one, one, two, two, None, None, None]);
    let layout = layout(&graph).unwrap();
    assert_apart(&graph, &layout);
    assert!(!overlap(layout.groups[0], layout.groups[1]));
}

#[test]
fn a_label_gets_a_rank_to_stand_on() {
    let mut graph = graph(&[(0, 1), (0, 2)], &[None; 3]);
    graph.edges[0].label = Some(Size::new(200.0, 20.0));
    let layout = layout(&graph).unwrap();
    let at = layout.routes[0].label.unwrap();
    assert!(layout.nodes[0].y < at.y && at.y < layout.nodes[1].y);
    assert!(layout.routes[1].label.is_none());
}

#[test]
fn many_shapes_of_graph_keep_their_boxes_apart() {
    // numbers that look random and are the same every time
    let mut seed = 7u32;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as usize % below
    };
    for _ in 0..150 {
        let count = 2 + next(14);
        let groups: Vec<Option<usize>> = (0..count).map(|_| next(5).checked_sub(2)).collect();
        let edges: Vec<(usize, usize)> = (0..next(2 * count))
            .map(|_| (next(count), next(count)))
            .filter(|(a, b)| a != b)
            .collect();
        let graph = graph(&edges, &groups);
        let layout = layout(&graph).unwrap();
        assert_apart(&graph, &layout);
    }
}
