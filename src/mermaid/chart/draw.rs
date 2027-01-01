//! Drawing an arranged chart.

use super::arrange::{Scene, arrange};
use super::{Direction, Frame, Group, Plan, Target, line};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::svg::{Colors, Style, Svg};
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
        let link = &plan.links[*link];
        let ends = [link.from, link.to].map(|end| border(plan, &scene, end));
        let points = way.points.clone();
        let texts = line::draw(&mut svg, link, points, (&ends[0], &ends[1]), colors);
        bounds = texts.into_iter().flatten().fold(bounds, Rect::with);
    }
    for &(group, rect) in &scene.groups {
        draw_title(&mut svg, &plan.groups[group], rect, plan.direction, colors);
    }
    for (link, way) in &scene.links {
        if let Some(at) = way.label {
            line::draw_text(&mut svg, &plan.links[*link], at, colors);
        }
    }
    for &(node, rect) in &scene.nodes {
        plan.nodes[node].draw(&mut svg, rect, colors);
    }
    Ok(svg.finish(bounds, colors))
}

fn draw_group(svg: &mut Svg, group: &Group, rect: Rect, colors: &Colors) {
    let mut base = Style::filled(colors.group, colors.group_line);
    if group.frame == Frame::Part {
        base = base.dashed("5 4");
    }
    let style = base.with(&group.style);
    match group.frame {
        Frame::Box | Frame::Part => svg.rect(rect, 4.0, &style),
        Frame::Lane => svg.rect(rect, 0.0, &style),
        Frame::Package => {
            let tab = tab(group, rect);
            let body = Rect::new(
                rect.x,
                tab.bottom(),
                rect.width,
                rect.bottom() - tab.bottom(),
            );
            svg.rect(body, 0.0, &style);
            svg.rect(tab, 0.0, &style);
        }
    }
}

/// Where a package's title stands.
fn tab(group: &Group, rect: Rect) -> Rect {
    let title = group.title.size;
    Rect::new(
        rect.x,
        rect.y,
        (title.width + 20.0).min(rect.width),
        title.height + 8.0,
    )
}

/// A group's title, over the lines that go in through it.
fn draw_title(svg: &mut Svg, group: &Group, rect: Rect, direction: Direction, colors: &Colors) {
    if group.title.is_empty() {
        return;
    }
    let color = group.style.text_color(colors);
    let inwards = 8.0 + group.title.size.height / 2.0;
    let at = match group.frame {
        Frame::Package => return svg.label(&group.title, tab(group, rect).center(), &color),
        Frame::Lane if direction.is_sideways() => {
            let at = Point::new(rect.x + inwards, rect.center().y);
            let mut text = Svg::default();
            text.label(&group.title, at, &color);
            return svg.turned(text, at, -90.0);
        }
        _ => Point::new(rect.center().x, rect.y + inwards),
    };
    let back = Style {
        fill: group.style.fill.clone().or(Some(colors.group.to_string())),
        ..Style::default()
    };
    svg.rect(Rect::around(at, group.title.size), 0.0, &back);
    svg.label(&group.title, at, &color);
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
