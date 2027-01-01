//! Swimlane diagrams: flowcharts whose outermost subgraphs are bands across the whole chart, one
//! for everybody who does a part of it.

use super::Error;
use super::chart::{Frame, Target};
use super::flowchart::{self, Flowchart};
use super::source::Source;

pub fn read(source: &Source) -> Result<Flowchart, Error> {
    let mut chart = flowchart::read(source)?;
    for group in chart
        .groups
        .iter_mut()
        .filter(|group| group.parent.is_none())
    {
        group.frame = Frame::Lane;
    }
    // nothing leads to or from what nobody does a thing in
    let is_empty: Vec<bool> = (0..chart.groups.len())
        .map(|group| {
            let inside = |of: Option<usize>| {
                let parent = |&at: &usize| chart.groups[at].parent;
                std::iter::successors(of, parent).any(|at| at == group)
            };
            !chart.nodes.iter().any(|node| inside(node.group))
        })
        .collect();
    let leads = |end: Target| !matches!(end, Target::Group(group) if is_empty[group]);
    chart
        .links
        .retain(|link| leads(link.from) && leads(link.to));
    Ok(chart)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::Diagram;
    use crate::mermaid::tests::COLORS;

    #[test]
    fn lanes_stand_side_by_side_in_their_order() {
        for direction in ["LR", "RL", "TB", "BT"] {
            let text = format!(
                "swimlane {direction}\nsubgraph One\na\nend\nsubgraph Two\nb --> c\nend\n\
                 subgraph Three\nend\nc --> a --> Three\nsubgraph Four\nsubgraph In\nd\nend\nend"
            );
            let chart = read(&Source::read(&text)).unwrap();
            let lanes = chart
                .groups
                .iter()
                .filter(|group| group.frame == Frame::Lane);
            assert_eq!((lanes.count(), chart.links.len()), (4, 2));
            let svg = chart.draw(&COLORS).unwrap().svg;
            // lanes are the boxes with square corners
            let rects: Vec<[f32; 4]> = svg
                .split("<rect ")
                .filter_map(|rect| rect.split("/>").next())
                .filter(|rect| rect.contains(r#"rx="0""#) && rect.contains("stroke"))
                .map(|rect| {
                    let mut numbers = rect.split('"').skip(1).step_by(2);
                    [0; 4].map(|_| numbers.next().unwrap().parse().unwrap())
                })
                .collect();
            assert_eq!(rects.len(), 4, "{svg}");
            let along = usize::from(direction == "LR" || direction == "RL");
            for pair in rects.windows(2) {
                let end = pair[0][along] + pair[0][along + 2];
                assert!((end - pair[1][along]).abs() < 0.2, "{direction}: {rects:?}");
                assert_eq!(pair[0][1 - along], pair[1][1 - along]);
                assert_eq!(pair[0][3 - along], pair[1][3 - along]);
            }
        }
    }
}
