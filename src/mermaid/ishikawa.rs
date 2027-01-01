//! Ishikawa diagrams, also called fishbones: what led to something, as the bones on a spine.

use super::geometry::{Point, Rect, Size};
use super::label::{Label, WRAP_WIDTH};
use super::nesting::Nesting;
use super::source::Source;
use super::svg::{Align, Colors, Head, Style, Svg};
use super::{Diagram, Drawing, Error};

/// How much a bone goes to the left for each step away from the spine.
const SLANT: f32 = 0.5;
/// How far a smaller bone is from the one its cause is on.
const INSET: f32 = 26.0;
const GAP: f32 = 30.0;
const MAX_CAUSES: usize = 500;
const MAX_DEPTH: usize = 20;

#[derive(Debug)]
pub struct Ishikawa {
    event: Label,
    /// The bones on the spine, each with its causes.
    bones: Vec<Bone>,
}

#[derive(Debug)]
struct Bone {
    label: Label,
    /// In the order of the text: how deep each is under the bone, from 0, and what it says.
    causes: Vec<(usize, Label)>,
}

pub fn read(source: &Source) -> Result<Ishikawa, Error> {
    let mut nesting = Nesting::default();
    let mut event = None;
    let mut bones: Vec<Bone> = Vec::new();
    let mut count = 0;
    for line in source.body.lines().filter(|line| !line.trim().is_empty()) {
        if event.is_none() {
            event = Some(Label::new(line.trim(), 170.0).bold());
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        nesting.place(indent, count);
        count += 1;
        let label = Label::new(line.trim(), WRAP_WIDTH);
        match (nesting.depth(), bones.last_mut()) {
            (0, _) | (_, None) => bones.push(Bone {
                label: label.bold(),
                causes: Vec::new(),
            }),
            (depth, Some(bone)) => bone.causes.push((depth - 1, label)),
        }
        if count > MAX_CAUSES || nesting.depth() > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
    }
    let event = event.ok_or_else(|| source.cursor().error("what happened is missing"))?;
    Ok(Ishikawa { event, bones })
}

impl Bone {
    /// Where the line under each cause is: how far from the spine, on the upper side or not.
    fn rows(&self, is_upper: bool) -> Vec<f32> {
        let mut away = 14.0;
        let rows = self.causes.iter().map(|(_, label)| {
            // texts stand on their lines, which is towards the spine above it
            let (before, after) = if is_upper {
                (0.0, label.size.height)
            } else {
                (label.size.height, 0.0)
            };
            away += before + 6.0;
            let row = away;
            away += after + 6.0;
            row
        });
        rows.collect()
    }

    /// How long the line under a cause is: longer where others lead to it, whose bone goes up
    /// beside the text.
    fn width(&self, index: usize) -> f32 {
        let (depth, label) = &self.causes[index];
        let next = self.causes.get(index + 1);
        let beside = if next.is_some_and(|(other, _)| other > depth) {
            INSET
        } else {
            0.0
        };
        label.size.width + INSET + beside
    }

    /// How far its name is from the spine.
    fn length(&self) -> f32 {
        let causes = self
            .causes
            .iter()
            .map(|(_, label)| label.size.height + 12.0);
        (causes.sum::<f32>() + 24.0).max(70.0)
    }

    /// How far it goes to the left of where it is on the spine.
    fn reach(&self, is_upper: bool) -> f32 {
        let name = self.length() * SLANT + self.label.size.width / 2.0 + 14.0;
        let rows = self.rows(is_upper).into_iter().enumerate();
        rows.map(|(index, away)| {
            away * SLANT + self.causes[index].0 as f32 * INSET + self.width(index)
        })
        .fold(name, f32::max)
    }

    /// Draws it up or down from `root`, a place on the spine, and gives the room it takes.
    fn draw(&self, svg: &mut Svg, root: Point, is_upper: bool, colors: &Colors) -> Rect {
        let way = if is_upper { -1.0 } else { 1.0 };
        // on the bone `depth` bones away from this one, `away` from the spine
        let at = |depth: usize, away: f32| {
            Point::new(
                root.x - away * SLANT - depth as f32 * INSET,
                root.y + way * away,
            )
        };
        let text = colors.text.to_string();
        let line = Style::line(colors.line, 1.4);
        svg.line(at(0, self.length()), root, &Style::line(colors.line, 2.4));
        let rows = self.rows(is_upper);
        // the line of the last cause of each depth
        let mut last = [0.0; MAX_DEPTH + 2];
        for (index, (&(depth, ref label), &away)) in self.causes.iter().zip(&rows).enumerate() {
            let depth = depth.min(MAX_DEPTH);
            let end = at(depth, away);
            let start = Point::new(end.x - self.width(index), end.y);
            svg.line(start, end, &line);
            if depth > 0 {
                svg.line(at(depth, last[depth - 1]), end, &line);
            }
            last[depth] = away;
            let over = Point::new(start.x + 4.0, end.y - label.size.height - 2.0);
            svg.text(label, over, Align::Start, &text);
        }
        let size = Size::new(self.label.size.width + 24.0, self.label.size.height + 14.0);
        let name = at(0, self.length()).moved(0.0, way * size.height / 2.0);
        let name = Rect::around(name, size);
        svg.block(
            &self.label,
            name,
            &Style::filled(colors.node, colors.node_line),
            colors,
        );
        let left = root.x - self.reach(is_upper);
        name.with(Rect::new(left, root.y, root.x - left, 0.0))
    }
}

impl Diagram for Ishikawa {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let mut x = 0.0;
        let mut bounds = Rect::new(0.0, 0.0, 0.0, 0.0);
        // two and two, one above the spine and one below it
        for pair in self.bones.chunks(2) {
            let bones = || pair.iter().zip([true, false]);
            x += bones()
                .map(|(bone, is_upper)| bone.reach(is_upper))
                .fold(0.0, f32::max)
                + GAP;
            for (bone, is_upper) in bones() {
                bounds = bounds.with(bone.draw(&mut svg, Point::new(x, 0.0), is_upper, colors));
            }
        }
        let end = Point::new(x + 2.0 * GAP, 0.0);
        svg.line(
            Point::default(),
            Point::new(end.x - 6.0, 0.0),
            &Style::line(colors.line, 3.5),
        );
        svg.head(Head::Arrow, Point::default(), end, &colors.line.to_string());
        let size = Size::new(self.event.size.width + 32.0, self.event.size.height + 28.0);
        let head = Rect::new(end.x, -size.height / 2.0, size.width, size.height);
        let style = Style::in_color(&colors.series[0].to_string(), colors);
        svg.block(&self.event, head, &style, colors);
        Ok(svg.finish(bounds.with(head), colors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indentation_says_what_led_to_what() {
        let text =
            "ishikawa\n  Bad photo\n  User\n    Shaky\n  Lens\n    Dirty\n      Rain\n    Old";
        let fish = read(&Source::read(text)).unwrap();
        let causes: Vec<Vec<usize>> = fish
            .bones
            .iter()
            .map(|bone| bone.causes.iter().map(|&(depth, _)| depth).collect())
            .collect();
        assert_eq!(causes, [vec![0], vec![0, 1, 0]]);
        for is_upper in [true, false] {
            let rows = fish.bones[1].rows(is_upper);
            assert!(rows.is_sorted() && rows[2] < fish.bones[1].length());
        }
        assert!(read(&Source::read("ishikawa\n")).is_err());
    }
}
