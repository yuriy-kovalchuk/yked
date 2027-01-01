//! Quadrant charts: points on two axes, and a name for each quarter.

use std::collections::HashMap;

use super::geometry::{Point, Rect};
use super::label::Label;
use super::source::{Source, first_word, unquoted};
use super::svg::{Align, Colors, Style, Svg, plain_color};
use super::{Diagram, Drawing, Error};

const PADDING: f32 = 8.0;

#[derive(Debug)]
pub struct Quadrants {
    title: Option<String>,
    width: f32,
    height: f32,
    /// What each axis says at its start and at its end.
    across: [String; 2],
    up: [String; 2],
    /// From the top right one, against the clock.
    names: [String; 4],
    dots: Vec<Dot>,
    classes: HashMap<String, Look>,
}

#[derive(Debug)]
struct Dot {
    name: String,
    class: String,
    look: Look,
    /// From 0 to 1, from the left and from below.
    x: f32,
    y: f32,
}

/// How a point looks, where that is said.
#[derive(Debug, Clone, Default, PartialEq)]
struct Look {
    fill: Option<String>,
    radius: Option<f32>,
    stroke: Option<String>,
    stroke_width: Option<f32>,
}

impl Look {
    /// `color: #ff3300, radius: 10`
    fn read(text: &str) -> Self {
        let mut look = Self::default();
        let number = |value: &str| {
            let value = value.trim_end_matches("px").parse::<f32>().ok();
            let value = value.filter(|value| value.is_finite());
            value.map(|value| value.clamp(0.0, 100.0))
        };
        for part in text.split(',') {
            let (name, value) = part.split_once(':').unwrap_or((part, ""));
            let value = value.trim();
            match name.trim() {
                "color" => look.fill = plain_color(value),
                "radius" => look.radius = number(value),
                "stroke-color" => look.stroke = plain_color(value),
                "stroke-width" => look.stroke_width = number(value),
                _ => {}
            }
        }
        look
    }

    fn or(self, other: Self) -> Self {
        Self {
            fill: self.fill.or(other.fill),
            radius: self.radius.or(other.radius),
            stroke: self.stroke.or(other.stroke),
            stroke_width: self.stroke_width.or(other.stroke_width),
        }
    }
}

pub fn read(source: &Source) -> Result<Quadrants, Error> {
    let side = |name: &str| {
        let side = source.config.number(&format!("quadrantChart.{name}"));
        side.unwrap_or(500.0).clamp(200.0, 2000.0)
    };
    let mut chart = Quadrants {
        title: None,
        width: side("chartWidth"),
        height: side("chartHeight"),
        across: Default::default(),
        up: Default::default(),
        names: Default::default(),
        dots: Vec::new(),
        classes: HashMap::new(),
    };
    let mut cursor = source.cursor();
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            break;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let line = cursor.line();
        let (word, rest) = first_word(line);
        let text = || unquoted(rest).to_string();
        match word {
            "title" => chart.title = Some(rest.to_string()),
            "x-axis" => chart.across = ends(rest),
            "y-axis" => chart.up = ends(rest),
            "quadrant-1" => chart.names[0] = text(),
            "quadrant-2" => chart.names[1] = text(),
            "quadrant-3" => chart.names[2] = text(),
            "quadrant-4" => chart.names[3] = text(),
            "classDef" => {
                let (name, look) = first_word(rest);
                chart.classes.insert(name.to_string(), Look::read(look));
            }
            _ => {
                let dot = dot(line).ok_or_else(|| here.unexpected())?;
                if !(0.0..=1.0).contains(&dot.x) || !(0.0..=1.0).contains(&dot.y) {
                    return Err(here.error("a point is between 0 and 1"));
                }
                chart.dots.push(dot);
            }
        }
    }
    Ok(chart)
}

/// `Low --> High`
fn ends(text: &str) -> [String; 2] {
    let (start, end) = text.split_once("-->").unwrap_or((text, ""));
    [start, end].map(|text| unquoted(text.trim()).to_string())
}

/// `Campaign B:::class1: [0.8, 0.1] color: #ff3300`
fn dot(line: &str) -> Option<Dot> {
    let (name, rest) = line.rsplit_once('[')?;
    let name = name.trim_end().strip_suffix(':')?;
    let (place, look) = rest.split_once(']')?;
    let (x, y) = place.split_once(',')?;
    let (name, class) = name.split_once(":::").unwrap_or((name, ""));
    Some(Dot {
        name: unquoted(name.trim()).to_string(),
        class: class.trim().to_string(),
        look: Look::read(look),
        x: x.trim().parse().ok()?,
        y: y.trim().parse().ok()?,
    })
}

impl Diagram for Quadrants {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        self.draw_quarters(&mut svg, colors);
        let mut bounds = self.draw_axes(&mut svg, colors);
        // the names are over all points
        let mut names = Svg::default();
        for dot in &self.dots {
            let at = Point::new(dot.x * self.width, (1.0 - dot.y) * self.height);
            let class = self.classes.get(&dot.class).cloned().unwrap_or_default();
            let look = dot.look.clone().or(class);
            let radius = look.radius.unwrap_or(5.0);
            let style = Style {
                fill: look.fill.or(Some(colors.series[0].to_string())),
                width: look.stroke_width.map(|width| width.to_string()),
                stroke: look.stroke,
                ..Style::default()
            };
            svg.circle(at, radius, &style);
            let name = Label::new(&dot.name, 200.0);
            let below = at.moved(0.0, radius + 2.0 + name.size.height / 2.0);
            names.label(&name, below, &colors.text.to_string());
            bounds = bounds.with(Rect::around(below, name.size));
        }
        svg.add(names);
        Ok(svg.finish(bounds, colors))
    }
}

impl Quadrants {
    fn draw_quarters(&self, svg: &mut Svg, colors: &Colors) {
        let (width, height) = (self.width / 2.0, self.height / 2.0);
        let corners = [(width, 0.0), (0.0, 0.0), (0.0, height), (width, height)];
        for (index, ((x, y), name)) in corners.into_iter().zip(&self.names).enumerate() {
            let rect = Rect::new(x, y, width, height);
            let fill = Style {
                fill: Some(colors.series[index].to_string()),
                opacity: Some("0.14".to_string()),
                ..Style::default()
            };
            svg.rect(rect, 0.0, &fill);
            svg.rect(rect, 0.0, &Style::line(colors.group_line, 1.0));
            let name = Label::new(name, width - 2.0 * PADDING);
            // points need the middle
            let center = if self.dots.is_empty() {
                rect.center()
            } else {
                Point::new(rect.center().x, y + PADDING + name.size.height / 2.0)
            };
            svg.label(&name, center, &colors.text.to_string());
        }
    }

    /// Draws what the axes say, and gives the room of the chart with them.
    fn draw_axes(&self, svg: &mut Svg, colors: &Colors) -> Rect {
        let color = colors.text.to_string();
        let mut bounds = Rect::new(0.0, 0.0, self.width, self.height);
        for (sides, length, is_up) in [
            (&self.across, self.width, false),
            (&self.up, self.height, true),
        ] {
            let has_both = !sides[1].is_empty();
            for (index, text) in sides.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
                let room = if has_both { length / 2.0 } else { length };
                let label = Label::new(text, room - 2.0 * PADDING);
                let along = if has_both {
                    room * (index as f32 + 0.5)
                } else {
                    label.size.width / 2.0
                };
                let out = PADDING + label.size.height / 2.0;
                if is_up {
                    let at = Point::new(-out, self.height - along);
                    let mut turned = Svg::default();
                    turned.label(&label, at, &color);
                    svg.turned(turned, at, -90.0);
                    bounds = bounds.with(Rect::around(at, label.size.turned()));
                } else {
                    let at = Point::new(along - label.size.width / 2.0, self.height + PADDING);
                    svg.text(&label, at, Align::Start, &color);
                    let center = Point::new(along, self.height + out);
                    bounds = bounds.with(Rect::around(center, label.size));
                }
            }
        }
        bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_have_a_place_and_a_look() {
        let text = "quadrantChart\nx-axis Low --> \"High ❤\"\nA: [0.9, 0] radius: 12\n\
                    \"B [x]\":::hot: [0.1, 0.25] color: #f00\nclassDef hot radius: 7, color: blue";
        let chart = read(&Source::read(text)).unwrap();
        assert_eq!(chart.across, ["Low", "High ❤"]);
        assert_eq!((chart.dots[0].x, chart.dots[0].y), (0.9, 0.0));
        assert_eq!(chart.dots[0].look.radius, Some(12.0));
        let dot = &chart.dots[1];
        assert_eq!((&*dot.name, &*dot.class), ("B [x]", "hot"));
        let look = dot.look.clone().or(chart.classes["hot"].clone());
        assert_eq!(
            (look.radius, look.fill.as_deref()),
            (Some(7.0), Some("#f00"))
        );
        for wrong in ["A: [2, 0]", "A: [0.1]", "A", "A: [x, y]"] {
            let error = read(&Source::read(&format!("quadrantChart\n{wrong}"))).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 2, .. }), "{wrong}");
        }
    }
}
