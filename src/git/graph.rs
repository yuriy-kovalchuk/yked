//! The Log's branch graph: each line of history keeps its column and colour
//! while it runs; a merge forks a new column off the commit, and columns waiting for the same
//! commit join it.

use super::log::Commit;

/// One character of a row of the graph, in a lane's colour (an index into a palette).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub color: usize,
}

const BLANK: Cell = Cell {
    glyph: ' ',
    color: 0,
};

/// A column, waiting for the commit `hash` further down.
#[derive(Debug, Clone)]
struct Lane {
    hash: String,
    color: usize,
}

/// How a column meets the commit's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joint {
    /// It came down waiting for this commit and ends here.
    Join,
    /// It starts here, for one of the commit's other parents.
    Fork,
    /// It already waits for one of the commit's other parents and goes on.
    Link,
}

/// The graph's rows, one per commit; each column takes two cells (a lane and a gap).
pub fn rows(commits: &[Commit]) -> Vec<Vec<Cell>> {
    let mut lanes = Vec::new();
    let mut colors = 0;
    commits
        .iter()
        .map(|commit| row(&mut lanes, &mut colors, commit))
        .collect()
}

fn row(lanes: &mut Vec<Option<Lane>>, colors: &mut usize, commit: &Commit) -> Vec<Cell> {
    let before = lanes.clone();
    let column = waiting_for(lanes, &commit.hash).unwrap_or_else(|| free_column(lanes, &before));
    let color = match &lanes[column] {
        Some(lane) => lane.color,
        None => new_color(colors),
    };
    let mut joints = Vec::new();
    for (index, lane) in lanes.iter_mut().enumerate() {
        if let Some(waiting) = lane.as_ref().filter(|lane| lane.hash == commit.hash)
            && index != column
        {
            joints.push((index, Joint::Join, waiting.color));
            *lane = None;
        }
    }
    lanes[column] = commit.parents.first().map(|parent| Lane {
        hash: parent.clone(),
        color,
    });
    for parent in commit.parents.iter().skip(1) {
        match waiting_for(lanes, parent).filter(|&index| index != column) {
            Some(index) => {
                let color = lanes[index].as_ref().map_or(0, |lane| lane.color);
                joints.push((index, Joint::Link, color));
            }
            None => {
                let index = free_column(lanes, &before);
                let color = new_color(colors);
                lanes[index] = Some(Lane {
                    hash: parent.clone(),
                    color,
                });
                joints.push((index, Joint::Fork, color));
            }
        }
    }
    let width = before.len().max(lanes.len());
    while lanes.last().is_some_and(Option::is_none) {
        lanes.pop();
    }
    draw(&before, column, color, &joints, width)
}

fn draw(
    before: &[Option<Lane>],
    column: usize,
    color: usize,
    joints: &[(usize, Joint, usize)],
    width: usize,
) -> Vec<Cell> {
    let ends = joints.iter().map(|joint| joint.0);
    let low = ends.clone().min().unwrap_or(column).min(column);
    let high = ends.max().unwrap_or(column).max(column);
    // a line across is coloured as the column it goes to
    let toward = |index: usize| {
        let nearest = if index > column {
            joints
                .iter()
                .filter(|joint| joint.0 >= index)
                .min_by_key(|joint| joint.0)
        } else {
            joints
                .iter()
                .filter(|joint| joint.0 <= index)
                .max_by_key(|joint| joint.0)
        };
        nearest.map_or(color, |joint| joint.2)
    };
    let across = |glyph| {
        move |index| Cell {
            glyph,
            color: toward(index),
        }
    };
    let line = across('─');
    let mut cells = Vec::with_capacity(width * 2);
    for index in 0..width {
        let is_spanned = low < index && index < high;
        let joint = joints.iter().find(|joint| joint.0 == index);
        let cell = if index == column {
            Cell {
                glyph: '●', color
            }
        } else if let Some(&(_, joint, color)) = joint {
            Cell {
                glyph: joint_glyph(joint, is_spanned, index > column),
                color,
            }
        } else if let Some(lane) = before.get(index).and_then(Option::as_ref) {
            let glyph = if is_spanned { '┼' } else { '│' };
            Cell {
                glyph,
                color: lane.color,
            }
        } else if is_spanned {
            line(index)
        } else {
            BLANK
        };
        cells.push(cell);
        if index + 1 < width {
            let is_crossed = low <= index && index < high;
            let far_side = if index >= column { index + 1 } else { index };
            cells.push(if is_crossed { line(far_side) } else { BLANK });
        }
    }
    cells
}

/// `is_spanned`: the line across goes on past it; `is_right`: it is right of the commit.
fn joint_glyph(joint: Joint, is_spanned: bool, is_right: bool) -> char {
    match (joint, is_spanned, is_right) {
        (Joint::Join, true, _) => '┴',
        (Joint::Fork, true, _) => '┬',
        (Joint::Link, true, _) => '┼',
        (Joint::Join, false, true) => '╯',
        (Joint::Join, false, false) => '╰',
        (Joint::Fork, false, true) => '╮',
        (Joint::Fork, false, false) => '╭',
        (Joint::Link, false, true) => '┤',
        (Joint::Link, false, false) => '├',
    }
}

fn waiting_for(lanes: &[Option<Lane>], hash: &str) -> Option<usize> {
    lanes
        .iter()
        .position(|lane| lane.as_ref().is_some_and(|lane| lane.hash == hash))
}

/// A column free in this row: empty now and above, so nothing ending here is drawn over.
fn free_column(lanes: &mut Vec<Option<Lane>>, before: &[Option<Lane>]) -> usize {
    let free = (0..lanes.len())
        .find(|&index| lanes[index].is_none() && before.get(index).is_none_or(Option::is_none));
    free.unwrap_or_else(|| {
        lanes.push(None);
        lanes.len() - 1
    })
}

fn new_color(colors: &mut usize) -> usize {
    *colors += 1;
    *colors - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The graph of commits given as `(hash, parents)`, a row as its glyphs.
    fn drawn(commits: &[(&str, &[&str])]) -> Vec<String> {
        let commits: Vec<Commit> = commits
            .iter()
            .map(|(hash, parents)| Commit {
                hash: hash.to_string(),
                parents: parents.iter().map(|parent| parent.to_string()).collect(),
                ..Commit::default()
            })
            .collect();
        rows(&commits)
            .iter()
            .map(|row| {
                let text: String = row.iter().map(|cell| cell.glyph).collect();
                text.trim_end().to_string()
            })
            .collect()
    }

    #[test]
    fn a_straight_history_is_one_column() {
        assert_eq!(drawn(&[("b", &["a"]), ("a", &[])]), ["●", "●"]);
    }

    #[test]
    fn a_merge_forks_a_column_that_joins_back_at_the_common_commit() {
        let graph = drawn(&[("m", &["a", "b"]), ("b", &["a"]), ("a", &[])]);
        assert_eq!(graph, ["●─╮", "│ ●", "●─╯"]);
    }

    #[test]
    fn two_branch_tips_on_one_commit_join_there() {
        let graph = drawn(&[("x", &["a"]), ("y", &["a"]), ("a", &[])]);
        assert_eq!(graph, ["●", "│ ●", "●─╯"]);
    }

    #[test]
    fn an_octopus_merge_forks_a_column_per_parent() {
        let graph = drawn(&[
            ("m", &["a", "b", "c"]),
            ("c", &["a"]),
            ("b", &["a"]),
            ("a", &[]),
        ]);
        assert_eq!(graph, ["●─┬─╮", "│ │ ●", "│ ● │", "●─┴─╯"]);
    }

    #[test]
    fn a_merge_of_a_column_already_running_links_to_it() {
        let graph = drawn(&[("t", &["x"]), ("m", &["a", "x"]), ("x", &["a"]), ("a", &[])]);
        assert_eq!(graph, ["●", "├─●", "● │", "●─╯"]);
    }

    #[test]
    fn a_line_across_crosses_the_columns_between() {
        let graph = drawn(&[("p", &["r"]), ("q", &["z"]), ("r", &["z", "w"])]);
        assert_eq!(graph, ["●", "│ ●", "●─┼─╮"]);
    }

    #[test]
    fn each_line_of_history_keeps_its_colour() {
        let commits: Vec<Commit> = [("m", vec!["a", "b"]), ("b", vec!["a"]), ("a", vec![])]
            .into_iter()
            .map(|(hash, parents)| Commit {
                hash: hash.into(),
                parents: parents.into_iter().map(String::from).collect(),
                ..Commit::default()
            })
            .collect();
        let rows = rows(&commits);
        let fork = rows[0][2].color;
        assert_ne!(fork, rows[0][0].color);
        assert_eq!(rows[1][2].color, fork, "b is on the forked column's colour");
        assert_eq!(rows[2][2].color, fork, "and so is its join");
    }
}
