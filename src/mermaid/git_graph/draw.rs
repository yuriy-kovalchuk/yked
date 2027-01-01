//! Drawing a git graph. Everything is placed along time and across the branches; [`Axes`] turns
//! that the way the graph goes.

use super::{Commit, Flow, GitGraph, Look};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error, Rgb};

const DOT: f32 = 9.0;
/// The least from a commit to the next, and from a branch to the next.
const STEP: f32 = 50.0;
const LANE: f32 = 74.0;
/// How round the corners of lines are.
const CORNER: f32 = 16.0;

#[derive(Clone, Copy)]
struct Axes {
    flow: Flow,
    step: f32,
    lane: f32,
}

impl Axes {
    fn point(self, along: f32, across: f32) -> Point {
        match self.flow {
            Flow::Right => Point::new(along, across),
            Flow::Down => Point::new(across, along),
            Flow::Up => Point::new(across, -along),
        }
    }
}

impl Diagram for GitGraph {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let labels: Vec<Label> = self.commits.iter().map(|c| self.label_of(c)).collect();
        let columns = self.columns();
        let axes = self.axes(&labels, &columns);
        let at = |index: usize| {
            let commit = &self.commits[index];
            let along = columns[index] as f32 * axes.step;
            (along, commit.branch as f32 * axes.lane)
        };
        let last = columns.iter().max().map_or(0.0, |&last| last as f32);
        let end = last * axes.step + STEP * 0.7;
        let mut svg = Svg::default();
        let mut bounds = Rect::between(
            axes.point(-DOT, -DOT),
            axes.point(
                end,
                self.branches.len().saturating_sub(1) as f32 * axes.lane + DOT,
            ),
        );
        if self.shows_branches {
            bounds = bounds.with(self.draw_branches(&mut svg, axes, end, colors));
        }
        for (index, commit) in self.commits.iter().enumerate() {
            let starts = commit.parent.map(|parent| (parent, false));
            let brings = commit.other.map(|other| (other, true));
            for (from, is_merge) in starts.into_iter().chain(brings) {
                // what comes in keeps the colour of where it comes from
                let branch = if is_merge {
                    self.commits[from].branch
                } else {
                    commit.branch
                };
                let style = Style::line(color_of(branch, colors), 4.0);
                svg.path(
                    &way(axes, at(from), at(index), is_merge),
                    Point::default(),
                    &style,
                );
            }
        }
        for (index, (commit, label)) in self.commits.iter().zip(&labels).enumerate() {
            let (along, across) = at(index);
            let center = axes.point(along, across);
            draw_dot(&mut svg, commit, center, colors);
            bounds = bounds.with(self.draw_label(&mut svg, label, center, colors));
            bounds = bounds.with(self.draw_tags(&mut svg, commit, center, colors));
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl GitGraph {
    fn label_of(&self, commit: &Commit) -> Label {
        if self.shows_labels {
            Label::plain(&commit.id)
        } else {
            Label::default()
        }
    }

    fn axes(&self, labels: &[Label], columns: &[usize]) -> Axes {
        let widest = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max);
        let label = widest(&mut labels.iter().map(|label| label.size.width));
        let tags = self.commits.iter().flat_map(|commit| &commit.tags);
        let tag = widest(&mut tags.map(|tag| tag_size(&Label::plain(tag)).width));
        let (step, lane) = match self.flow {
            Flow::Right => {
                let tags = self.commits.iter().map(|commit| commit.tags.len());
                let tags = tags.max().unwrap_or(0) as f32;
                let below = if self.turns_labels { label * 0.7 } else { 0.0 };
                let words = if self.turns_labels { 0.0 } else { label + 14.0 };
                (
                    words.max(STEP),
                    LANE.max(50.0 + below.min(120.0) + 26.0 * tags),
                )
            }
            // the texts stand on both sides of a commit
            _ => (STEP, LANE.max(label + tag + 50.0)),
        };
        Axes {
            flow: self.flow,
            step: if tag > 0.0 && self.flow == Flow::Right {
                step.max(tag.min(160.0) * 0.6)
                    .max(self.step_for_tags(columns))
            } else {
                step
            },
            lane,
        }
    }

    /// The step that keeps the tags of commits after each other on a branch apart.
    fn step_for_tags(&self, columns: &[usize]) -> f32 {
        const BETWEEN: f32 = 6.0;
        // the last commit with tags on each branch: its column, and half the room they take
        let mut last: Vec<Option<(usize, f32)>> = vec![None; self.branches.len()];
        let mut step: f32 = 0.0;
        for (commit, &column) in self.commits.iter().zip(columns) {
            let widths = commit
                .tags
                .iter()
                .map(|tag| tag_size(&Label::plain(tag)).width);
            let half = widths.fold(0.0, f32::max) / 2.0;
            if half == 0.0 {
                continue;
            }
            if let Some((before, other)) = last[commit.branch].replace((column, half)) {
                let steps = column.saturating_sub(before).max(1) as f32;
                step = step.max((half + other + BETWEEN) / steps);
            }
        }
        step
    }

    /// How many steps into the graph each commit is.
    fn columns(&self) -> Vec<usize> {
        let mut columns: Vec<usize> = Vec::new();
        for (index, commit) in self.commits.iter().enumerate() {
            let parents = commit.parent.into_iter().chain(commit.other);
            let after = parents.map(|parent| columns[parent] + 1).max();
            columns.push(if self.is_parallel {
                after.unwrap_or(0)
            } else {
                index
            });
        }
        columns
    }

    /// The lines of the branches and their names, and the room those take.
    fn draw_branches(&self, svg: &mut Svg, axes: Axes, end: f32, colors: &Colors) -> Rect {
        let mut room = Rect::default();
        for (index, name) in self.branches.iter().enumerate() {
            let across = index as f32 * axes.lane;
            let line = Style::line(colors.group_line, 1.0).dashed("3 4");
            svg.line(
                axes.point(-STEP * 0.5, across),
                axes.point(end, across),
                &line,
            );
            let label = Label::new(name, 200.0);
            let size = Size::new(label.size.width + 18.0, label.size.height + 8.0);
            let start = axes.point(-STEP * 0.5, across);
            let center = match axes.flow {
                Flow::Right => start.moved(-size.width / 2.0, 0.0),
                Flow::Down => start.moved(0.0, -size.height / 2.0),
                Flow::Up => start.moved(0.0, size.height / 2.0),
            };
            let rect = Rect::around(center, size);
            let color = color_of(index, colors);
            let style = Style::filled(color, color);
            svg.rect(rect, 4.0, &style);
            svg.label(&label, center, &style.text_color(colors));
            room = room.with(rect);
        }
        room
    }

    /// A commit's name, under it or to its right.
    fn draw_label(&self, svg: &mut Svg, label: &Label, center: Point, colors: &Colors) -> Rect {
        let size = label.size;
        let color = colors.text.to_string();
        if label.is_empty() {
            return Rect::around(center, Size::default());
        }
        if self.flow != Flow::Right {
            let at = center.moved(DOT + 8.0, -size.height / 2.0);
            svg.text(label, at, Align::Start, &color);
            return Rect::new(at.x, at.y, size.width, size.height);
        }
        if !self.turns_labels {
            let at = center.moved(0.0, DOT + 6.0 + size.height / 2.0);
            svg.label(label, at, &color);
            return Rect::around(at, size);
        }
        // its end is under the commit
        let end = center.moved(6.0, DOT + 6.0);
        let mut text = Svg::default();
        let at = end.moved(-size.width, 0.0);
        text.text(label, at, Align::Start, &color);
        svg.turned(text, end, -45.0);
        let side = (size.width + size.height) * 0.71;
        Rect::new(end.x - side, end.y, side + size.height * 0.71, side)
    }

    /// A commit's tags, above it or to its left.
    fn draw_tags(&self, svg: &mut Svg, commit: &Commit, center: Point, colors: &Colors) -> Rect {
        let mut room = Rect::around(center, Size::default());
        for (index, tag) in commit.tags.iter().enumerate() {
            let label = Label::plain(tag);
            let size = tag_size(&label);
            let row = index as f32 * (size.height + 3.0);
            let at = match self.flow {
                Flow::Right => center.moved(0.0, -DOT - 6.0 - size.height / 2.0 - row),
                _ => center.moved(-DOT - 8.0 - size.width / 2.0, -row),
            };
            let rect = Rect::around(at, size);
            svg.rect(rect, 3.0, &Style::filled(colors.note, colors.note_line));
            svg.label(&label, at, &colors.text.to_string());
            room = room.with(rect);
        }
        room
    }
}

fn tag_size(label: &Label) -> Size {
    Size::new(label.size.width + 12.0, label.size.height + 2.0)
}

fn color_of(branch: usize, colors: &Colors) -> Rgb {
    colors.series[branch % colors.series.len()]
}

/// The line from one commit to another, both given along and across. A new branch leaves its
/// parent at once and then runs on its own; what is merged runs on its own up to the merge.
fn way(axes: Axes, from: (f32, f32), to: (f32, f32), is_merge: bool) -> String {
    let place = |along: f32, across: f32| {
        let p = axes.point(along, across);
        format!("{:.1} {:.1}", p.x, p.y)
    };
    let (start, end) = (place(from.0, from.1), place(to.0, to.1));
    if from.1 == to.1 {
        return format!("M{start}L{end}");
    }
    let round = CORNER.min((to.0 - from.0).abs());
    let side = round * (to.1 - from.1).signum();
    let (before, corner, after) = if is_merge {
        (
            place(to.0 - round, from.1),
            place(to.0, from.1),
            place(to.0, from.1 + side),
        )
    } else {
        (
            place(from.0, to.1 - side),
            place(from.0, to.1),
            place(from.0 + round, to.1),
        )
    };
    format!("M{start}L{before}Q{corner} {after}L{end}")
}

fn draw_dot(svg: &mut Svg, commit: &Commit, center: Point, colors: &Colors) {
    let color = color_of(commit.branch, colors);
    let filled = Style {
        width: Some("2".to_string()),
        ..Style::filled(color, colors.background)
    };
    let hole = Style::filled(colors.background, colors.background);
    let circle = |radius: f32| {
        format!(
            "M-{radius} 0A{radius} {radius} 0 1 0 {radius} 0A{radius} {radius} 0 1 0 -{radius} 0Z"
        )
    };
    match commit.look {
        Look::Highlight => {
            let side = 2.0 * DOT + 4.0;
            svg.rect(Rect::around(center, Size::new(side, side)), 2.0, &filled);
            svg.rect(Rect::around(center, Size::new(DOT, DOT)), 1.0, &hole);
            return;
        }
        _ => svg.path(&circle(DOT + 1.0), center, &filled),
    }
    match commit.look {
        Look::Merge => svg.path(&circle(DOT * 0.5), center, &hole),
        Look::Reverse => {
            let arm = DOT * 0.5;
            let cross = format!("M-{arm} -{arm}L{arm} {arm}M-{arm} {arm}L{arm} -{arm}");
            svg.path(&cross, center, &Style::line(colors.background, 2.5));
        }
        Look::CherryPick => {
            for x in [-3.2, 3.2] {
                svg.path(&circle(2.2), center.moved(x, 2.2), &hole);
            }
            let stems = "M-3.2 1L0 -5L3.2 1";
            svg.path(stems, center, &Style::line(colors.background, 1.3));
        }
        Look::Normal | Look::Highlight => {}
    }
}
