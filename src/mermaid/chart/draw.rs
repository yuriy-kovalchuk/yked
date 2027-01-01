//! Drawing an arranged chart.

use super::arrange::{Scene, Way, arrange};
use super::{Group, Line, Link, Plan, Target};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Colors, Head, Style, Svg};
use crate::mermaid::{Drawing, Error};

pub fn draw(plan: &Plan, colors: &Colors) -> Result<Drawing, Error> {
    let mut scene = arrange(plan).ok_or(Error::TooLarge)?;
    // the group around another is drawn before it
    scene.groups.sort_by_key(|&(group, _)| group);
    let mut svg = Svg::default();
    for &(group, rect) in &scene.groups {
        draw_group(&mut svg, &plan.groups[group], rect, colors);
    }
    let mut bounds = Rect::new(0.0, 0.0, scene.size.width, scene.size.height);
    for (link, way) in &scene.links {
        let texts = draw_line(&mut svg, plan, &plan.links[*link], way, &scene, colors);
        bounds = texts.into_iter().flatten().fold(bounds, Rect::with);
    }
    for &(group, rect) in &scene.groups {
        draw_title(&mut svg, &plan.groups[group], rect, colors);
    }
    for (link, way) in &scene.links {
        draw_text(&mut svg, &plan.links[*link], way, colors);
    }
    for &(node, rect) in &scene.nodes {
        plan.nodes[node].draw(&mut svg, rect, colors);
    }
    Ok(svg.finish(bounds, colors))
}

fn draw_group(svg: &mut Svg, group: &Group, rect: Rect, colors: &Colors) {
    let mut base = Style::filled(colors.group, colors.group_line);
    if group.is_part {
        base = base.dashed("5 4");
    }
    let style = base.with(&group.style);
    svg.rect(rect, 4.0, &style);
}

/// A group's title, over the lines that go in through it.
fn draw_title(svg: &mut Svg, group: &Group, rect: Rect, colors: &Colors) {
    if group.title.is_empty() {
        return;
    }
    let at = Point::new(
        rect.center().x,
        rect.y + 8.0 + group.title.size.height / 2.0,
    );
    let back = Style {
        fill: group.style.fill.clone().or(Some(colors.group.to_string())),
        ..Style::default()
    };
    svg.rect(Rect::around(at, group.title.size), 0.0, &back);
    svg.label(&group.title, at, &group.style.text_color(colors));
}

/// Draws a link with the texts at its ends, and gives the room those take.
fn draw_line(
    svg: &mut Svg,
    plan: &Plan,
    link: &Link,
    way: &Way,
    scene: &Scene,
    colors: &Colors,
) -> [Option<Rect>; 2] {
    if link.line == Line::Hidden {
        return [None; 2];
    }
    let mut points = way.points.clone();
    leave(&mut points, &border(plan, scene, link.from));
    points.reverse();
    leave(&mut points, &border(plan, scene, link.to));
    points.reverse();
    if points.len() < 2 {
        return [None; 2];
    }
    let base = match link.line {
        Line::Thick => Style::line(colors.line, 3.0),
        Line::Dotted => Style::line(colors.line, 1.5).dashed("3 4"),
        _ => Style::line(colors.line, 1.5),
    };
    let style = Style {
        fill: Some("none".to_string()),
        ..base.with(&link.style)
    };
    let color = style.stroke.clone().unwrap_or_default();
    let end_text = draw_end_text(svg, &link.end_label, &points, colors);
    points.reverse();
    let start_text = draw_end_text(svg, &link.start_label, &points, colors);
    points.reverse();
    let (first, last) = (points[0], points[points.len() - 1]);
    let end_from = shortened(&mut points, link.end);
    points.reverse();
    let start_from = shortened(&mut points, link.start);
    points.reverse();
    svg.polyline(&points, &style);
    svg.head(link.start, start_from, first, &color);
    svg.head(link.end, end_from, last, &color);
    [start_text, end_text]
}

/// A text beside the end of a line, past its head. Gives the room it takes.
fn draw_end_text(svg: &mut Svg, text: &Label, points: &[Point], colors: &Colors) -> Option<Rect> {
    /// From the end of the line to the middle of the text, and from the line to the text.
    const ALONG: f32 = 20.0;
    const BESIDE: f32 = 6.0;
    if text.is_empty() {
        return None;
    }
    let mut left = ALONG;
    for step in points.windows(2).rev() {
        let (b, a) = (step[0], step[1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy).max(0.01);
        if left > length {
            left -= length;
            continue;
        }
        let (dx, dy) = (dx / length, dy / length);
        let out = BESIDE + dy.abs() * text.size.width / 2.0 + dx.abs() * text.size.height / 2.0;
        // to the right of a line that runs down, and above one that runs sideways
        let (nx, ny) = if dy.abs() > dx.abs() {
            (dy.abs(), -dx * dy.signum())
        } else {
            (dy * dx.signum(), -dx.abs())
        };
        let at = a.moved(dx * left + nx * out, dy * left + ny * out);
        svg.label(text, at, &colors.text.to_string());
        return Some(Rect::around(at, text.size));
    }
    None
}

fn draw_text(svg: &mut Svg, link: &Link, way: &Way, colors: &Colors) {
    let Some(at) = way.label.filter(|_| !link.label.is_empty()) else {
        return;
    };
    let size = Size::new(link.label.size.width + 8.0, link.label.size.height);
    let back = Style {
        fill: Some(colors.background.to_string()),
        ..Style::default()
    };
    svg.rect(Rect::around(at, size), 3.0, &back);
    let color = link.style.color.clone();
    svg.label(&link.label, at, &color.unwrap_or(colors.text.to_string()));
}

/// The corners of what a link leads to.
fn border(plan: &Plan, scene: &Scene, target: Target) -> Vec<Point> {
    let find = |boxes: &[(usize, Rect)], wanted: usize| {
        let found = boxes.iter().find(|(index, _)| *index == wanted);
        found.map_or_else(Rect::default, |&(_, rect)| rect)
    };
    match target {
        Target::Node(node) => {
            let rect = find(&scene.nodes, node);
            let size = Size::new(rect.width, rect.height);
            let corners = plan.nodes[node].border(size);
            let center = rect.center();
            corners
                .iter()
                .map(|p| p.moved(center.x, center.y))
                .collect()
        }
        Target::Group(group) => {
            let rect = find(&scene.groups, group);
            let (left, right) = (rect.x, rect.right());
            [
                (left, rect.y),
                (right, rect.y),
                (right, rect.bottom()),
                (left, rect.bottom()),
            ]
            .map(|(x, y)| Point::new(x, y))
            .to_vec()
        }
    }
}

/// Cuts off the start of a line, up to where it leaves the shape with these corners.
fn leave(points: &mut Vec<Point>, corners: &[Point]) {
    let exit = points.windows(2).enumerate().find_map(|(index, step)| {
        (is_inside(step[0], corners) && !is_inside(step[1], corners))
            .then(|| Some((index, crossing(step[0], step[1], corners)?)))
            .flatten()
    });
    if let Some((index, at)) = exit {
        points.drain(..index);
        points[0] = at;
    }
}

fn sides(corners: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let next = corners.iter().cycle().skip(1);
    corners.iter().copied().zip(next.copied())
}

fn is_inside(p: Point, corners: &[Point]) -> bool {
    let crossed = sides(corners).filter(|(a, b)| {
        (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
    });
    crossed.count() % 2 == 1
}

/// Where the step from `from` to `to` crosses a side.
fn crossing(from: Point, to: Point, corners: &[Point]) -> Option<Point> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    sides(corners).find_map(|(a, b)| {
        let (ex, ey) = (b.x - a.x, b.y - a.y);
        let across = dx * ey - dy * ex;
        if across.abs() < 1e-6 {
            return None;
        }
        let (ox, oy) = (a.x - from.x, a.y - from.y);
        let t = (ox * ey - oy * ex) / across;
        let u = (ox * dy - oy * dx) / across;
        let is_on_both = (-1e-4..=1.0001).contains(&t) && (-1e-4..=1.0001).contains(&u);
        is_on_both.then(|| from.moved(dx * t, dy * t))
    })
}

/// Cuts the end of a line back to where its head begins, and gives the place that head points
/// from.
fn shortened(points: &mut Vec<Point>, head: Head) -> Point {
    let mut left = head.room();
    while points.len() > 2 {
        let (a, b) = (points[points.len() - 2], points[points.len() - 1]);
        let length = (b.x - a.x).hypot(b.y - a.y);
        if length > left {
            break;
        }
        left -= length;
        points.pop();
    }
    let (a, b) = (points[points.len() - 2], points[points.len() - 1]);
    let length = (b.x - a.x).hypot(b.y - a.y);
    if length > left && left > 0.0 {
        let part = left / length;
        let cut = b.moved((a.x - b.x) * part, (a.y - b.y) * part);
        let last = points.len() - 1;
        points[last] = cut;
        return cut;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Point; 4] = [
        Point::new(0.0, 0.0),
        Point::new(10.0, 0.0),
        Point::new(10.0, 10.0),
        Point::new(0.0, 10.0),
    ];

    #[test]
    fn a_line_starts_where_it_leaves_its_box() {
        let mut points = vec![
            Point::new(5.0, 5.0),
            Point::new(5.0, 8.0),
            Point::new(5.0, 20.0),
        ];
        leave(&mut points, &SQUARE);
        assert_eq!(points, [Point::new(5.0, 10.0), Point::new(5.0, 20.0)]);
    }

    #[test]
    fn a_line_stops_where_its_head_begins() {
        let mut points = vec![
            Point::new(0.0, 0.0),
            Point::new(0.0, 20.0),
            Point::new(0.0, 22.0),
        ];
        let from = shortened(&mut points, Head::Arrow);
        assert_eq!(points, [Point::new(0.0, 0.0), Point::new(0.0, 15.0)]);
        assert_eq!(from, Point::new(0.0, 15.0));
    }
}
