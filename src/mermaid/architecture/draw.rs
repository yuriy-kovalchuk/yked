//! Drawing an architecture diagram.

use super::place::{Places, TILE};
use super::{Architecture, Edge, End, Kind, Side, icon};
use crate::mermaid::chart::{Link, Target, line};
use crate::mermaid::geometry::{Point, Rect};
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

/// How far a line that has to turn goes out first.
const OUT: f32 = 24.0;

impl Diagram for Architecture {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let places = self.places();
        let mut svg = Svg::default();
        // a group is drawn before those in it
        let mut groups: Vec<usize> = (0..self.items.len())
            .filter(|&item| matches!(self.items[item].kind, Kind::Group { .. }))
            .collect();
        groups.sort_by_key(|&group| self.around(group).count());
        let ground = Style::filled(colors.group, colors.group_line).dashed("6 5");
        for &group in &groups {
            svg.rect(places.rects[group], 4.0, &ground);
        }
        let ways: Vec<Vec<Point>> = self
            .edges
            .iter()
            .map(|edge| way(self, edge, &places))
            .collect();
        for (edge, way) in self.edges.iter().zip(&ways) {
            line::draw(&mut svg, &link(edge), way.clone(), (&[], &[]), colors);
        }
        let all = places.rects.iter().copied();
        let mut bounds = all
            .reduce(Rect::with)
            .unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
        for item in 0..self.items.len() {
            self.draw_item(&mut svg, item, &places, colors);
        }
        for (edge, way) in self.edges.iter().zip(&ways) {
            let corners = way
                .iter()
                .map(|point| Rect::new(point.x, point.y, 0.0, 0.0));
            bounds = corners.fold(bounds, Rect::with);
            let at = longest_middle(way);
            line::draw_text(&mut svg, &link(edge), at, colors);
            bounds = bounds.with(Rect::around(at, edge.label.size));
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Architecture {
    fn draw_item(&self, svg: &mut Svg, item: usize, places: &Places, colors: &Colors) {
        let tile = Style::in_color(&colors.series[0].to_string(), colors);
        let on_tile = tile.text_color(colors);
        let (center, rect) = (places.centers[item], places.rects[item]);
        let color = colors.text.to_string();
        match &self.items[item].kind {
            Kind::Junction => {
                svg.circle(center, 3.0, &Style::filled(colors.line, colors.line));
            }
            Kind::Service { icon, label } => {
                icon::draw(svg, icon, center, TILE, &tile, &on_tile);
                let under = Point::new(center.x, center.y + TILE / 2.0 + 4.0);
                svg.text(label, under, Align::Middle, &color);
            }
            Kind::Group { icon, label } => {
                let mut left = rect.x + 10.0;
                if !icon.is_empty() {
                    let at = Point::new(left + 11.0, rect.y + 19.0);
                    icon::draw(svg, icon, at, 22.0, &tile, &on_tile);
                    left += 28.0;
                }
                svg.text(label, Point::new(left, rect.y + 8.5), Align::Start, &color);
            }
        }
    }
}

fn link(edge: &Edge) -> Link {
    let [start, end] = edge.ends;
    Link {
        start: start.head,
        end: end.head,
        label: edge.label.clone(),
        ..Link::new(Target::Node(start.item), Target::Node(end.item))
    }
}

/// Where a line starts: at the side of its item, or at that of the group around it.
fn port(chart: &Architecture, end: End, places: &Places) -> Point {
    let center = places.centers[end.item];
    let parent = chart.items[end.item].parent;
    let rect = match (&chart.items[end.item].kind, parent.filter(|_| end.is_group)) {
        (_, Some(group)) => places.rects[group],
        (Kind::Junction, None) => return center,
        (_, None) => {
            // beside the tile, and under the name
            let (rect, half) = (places.rects[end.item], TILE / 2.0);
            Rect::new(center.x - half, rect.y, TILE, rect.height)
        }
    };
    match end.side {
        Side::Left => Point::new(rect.x, center.y),
        Side::Right => Point::new(rect.right(), center.y),
        Side::Top => Point::new(center.x, rect.y),
        Side::Bottom => Point::new(center.x, rect.bottom()),
    }
}

/// The corners of an edge, which runs up, down and sideways only.
fn way(chart: &Architecture, edge: &Edge, places: &Places) -> Vec<Point> {
    let [from, to] = edge.ends.map(|end| port(chart, end, places));
    let sides = edge.ends.map(|end| end.side);
    let [is_level, ends_level] = sides.map(|side| side.out().1 == 0);
    let (out, back) = (sides[0].out(), sides[1].out());
    if is_level != ends_level {
        let corner = if is_level {
            Point::new(to.x, from.y)
        } else {
            Point::new(from.x, to.y)
        };
        return vec![from, corner, to];
    }
    // both leave sideways, or both up or down: across in the middle, or outside of both
    let between = |a: f32, b: f32, out: i32| match out {
        1 => a.max(b) + OUT,
        _ => a.min(b) - OUT,
    };
    let is_same = out == back;
    if is_level {
        let x = if is_same {
            between(from.x, to.x, out.0)
        } else {
            (from.x + to.x) / 2.0
        };
        vec![from, Point::new(x, from.y), Point::new(x, to.y), to]
    } else {
        let y = if is_same {
            between(from.y, to.y, out.1)
        } else {
            (from.y + to.y) / 2.0
        };
        vec![from, Point::new(from.x, y), Point::new(to.x, y), to]
    }
}

/// The middle of the longest step, where a text has the most room.
fn longest_middle(way: &[Point]) -> Point {
    let length = |step: &&[Point]| (step[1].x - step[0].x).hypot(step[1].y - step[0].y);
    let steps = way.windows(2);
    let longest = steps.max_by(|a, b| length(a).total_cmp(&length(b)));
    longest.map_or(Point::default(), |step| {
        Point::new((step[0].x + step[1].x) / 2.0, (step[0].y + step[1].y) / 2.0)
    })
}
