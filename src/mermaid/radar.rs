//! Radar charts: values on axes that go out from one middle.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fmt::Write;

use super::geometry::{Point, Rect, Size};
use super::label::Label;
use super::legend::Legend;
use super::palette::Palette;
use super::source::{Cursor, Source};
use super::svg::{Colors, Style, Svg};
use super::{Diagram, Drawing, Error};

const RADIUS: f32 = 200.0;
/// From the end of an axis to its name.
const BESIDE: f32 = 8.0;

#[derive(Debug)]
pub struct Radar {
    title: Option<String>,
    axes: Vec<String>,
    curves: Vec<Curve>,
    min: f32,
    max: f32,
    rings: usize,
    has_corners: bool,
    shows_legend: bool,
    tension: f32,
    opacity: f32,
    palette: Palette,
}

#[derive(Debug)]
struct Curve {
    name: String,
    /// One for each axis.
    values: Vec<f32>,
}

/// What a curve says before all axes are known.
struct Draft<'a> {
    name: String,
    entries: &'a str,
    here: Cursor<'a>,
}

pub fn read(source: &Source) -> Result<Radar, Error> {
    let number = |path: &str, default: f32| source.config.number(path).unwrap_or(default);
    let mut radar = Radar {
        title: None,
        axes: Vec::new(),
        curves: Vec::new(),
        min: 0.0,
        max: 0.0,
        rings: 5,
        has_corners: false,
        shows_legend: true,
        tension: number("radar.curveTension", 0.17).clamp(0.0, 1.0),
        opacity: number("themeVariables.radar.curveOpacity", 0.3).clamp(0.0, 1.0),
        palette: Palette::read(&source.config),
    };
    let mut ids: HashMap<&str, usize> = HashMap::new();
    let mut max = None;
    let mut drafts: Vec<Draft> = Vec::new();
    let mut cursor = source.cursor();
    loop {
        cursor.take_while(|c| c.is_whitespace() || matches!(c, ';' | ','));
        if cursor.is_done() {
            break;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let word = cursor.take_while(|c| c.is_ascii_alphabetic());
        cursor.skip_spaces();
        match word {
            "title" => radar.title = Some(cursor.line().to_string()),
            "axis" => list(&mut cursor, |cursor| {
                let (id, name) = named(cursor)?;
                ids.insert(id, radar.axes.len());
                radar.axes.push(name);
                Ok(())
            })?,
            "curve" => list(&mut cursor, |cursor| {
                let (_, name) = named(cursor)?;
                cursor.skip_spaces();
                let mut here = cursor.clone();
                here.eat("{");
                let entries = cursor.eat("{").then(|| cursor.until("}")).flatten();
                let entries =
                    entries.ok_or_else(|| here.error("the values stand in '{' and '}'"))?;
                drafts.push(Draft {
                    name,
                    entries,
                    here,
                });
                Ok(())
            })?,
            "max" | "min" | "ticks" => {
                let text = cursor.take_while(|c| !c.is_whitespace() && c != ',');
                let value: Option<f32> = text.parse().ok().filter(|n: &f32| n.is_finite());
                let value = value.ok_or_else(|| here.error(format!("{word} is a number")))?;
                match word {
                    "max" => max = Some(value),
                    "min" => radar.min = value,
                    _ => radar.rings = value.clamp(1.0, 50.0) as usize,
                }
            }
            "graticule" => {
                let shape = cursor.take_while(|c| c.is_ascii_alphabetic());
                radar.has_corners = shape == "polygon";
            }
            "showLegend" => {
                let is_shown = cursor.take_while(|c| c.is_ascii_alphabetic());
                radar.shows_legend = is_shown != "false";
            }
            _ => return Err(here.unexpected()),
        }
    }
    for draft in drafts {
        radar.curves.push(curve(draft, &ids, radar.axes.len())?);
    }
    let values = radar.curves.iter().flat_map(|curve| &curve.values);
    radar.max = max.unwrap_or_else(|| values.copied().fold(radar.min, f32::max));
    Ok(radar)
}

/// Reads things with commas between them.
fn list<'a>(
    cursor: &mut Cursor<'a>,
    mut item: impl FnMut(&mut Cursor<'a>) -> Result<(), Error>,
) -> Result<(), Error> {
    loop {
        cursor.take_while(char::is_whitespace);
        item(cursor)?;
        cursor.skip_spaces();
        if !cursor.eat(",") {
            return Ok(());
        }
    }
}

/// `id["What it is called"]`, or only the id, which is its name then.
fn named<'a>(cursor: &mut Cursor<'a>) -> Result<(&'a str, String), Error> {
    let id = cursor.name();
    if id.is_empty() {
        return Err(cursor.unexpected());
    }
    if !cursor.eat("[") {
        return Ok((id, id.to_string()));
    }
    let name = cursor.quoted().filter(|_| cursor.eat("]"));
    let name = name.ok_or_else(|| cursor.error("a name stands in '[\"' and '\"]'"))?;
    Ok((id, name.to_string()))
}

/// The values of a curve: in the order of the axes, or each after the name of its own.
fn curve(draft: Draft, ids: &HashMap<&str, usize>, count: usize) -> Result<Curve, Error> {
    let Draft {
        name,
        entries,
        here: mut next,
    } = draft;
    let start = next.clone();
    let mut values = vec![None; count];
    for (index, entry) in entries.split(',').enumerate() {
        next.take_while(char::is_whitespace);
        let here = next.clone();
        next.until(",");
        let entry = entry.trim();
        let (axis, value) = match entry.split_once(':') {
            Some((id, value)) => (ids.get(id.trim()).copied(), value),
            None => (Some(index), entry),
        };
        let value: Option<f32> = value.trim().parse().ok().filter(|n: &f32| n.is_finite());
        let value = value.ok_or_else(|| here.error(format!("'{entry}' is no value")))?;
        let slot = axis.and_then(|axis| values.get_mut(axis));
        *slot.ok_or_else(|| here.error(format!("there is no axis for '{entry}'")))? = Some(value);
    }
    let values: Option<Vec<f32>> = values.into_iter().collect();
    let values = values.ok_or_else(|| start.error("a curve has a value for every axis"))?;
    Ok(Curve { name, values })
}

impl Diagram for Radar {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let mut bounds = self.draw_web(&mut svg, colors);
        for (index, curve) in self.curves.iter().enumerate() {
            let color = self.palette.color(index, colors);
            let points: Vec<Point> = curve
                .values
                .iter()
                .enumerate()
                .map(|(axis, &value)| self.place(axis, self.part(value)))
                .collect();
            let outline = self.outline(&points);
            let fill = Style {
                fill: Some(color.clone()),
                opacity: Some(self.opacity.to_string()),
                ..Style::default()
            };
            svg.path(&outline, Point::default(), &fill);
            let line = Style {
                stroke: Some(color),
                ..Style::line(colors.line, 2.0)
            };
            svg.path(&outline, Point::default(), &line);
        }
        let curves = self.curves.iter().enumerate();
        let rows = curves.map(|(index, curve)| {
            (
                Label::new(&curve.name, 240.0),
                self.palette.color(index, colors),
            )
        });
        let legend = Legend::new(rows.filter(|_| self.shows_legend).collect());
        if !legend.is_empty() {
            let at = Point::new(bounds.right() + 30.0, -RADIUS);
            bounds = bounds.with(legend.draw(&mut svg, at, colors));
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Radar {
    /// How far out `value` is, from 0 to 1.
    fn part(&self, value: f32) -> f32 {
        let part = (value - self.min) / (self.max - self.min);
        if part.is_nan() {
            0.0
        } else {
            part.clamp(0.0, 1.0)
        }
    }

    /// The place `part` of the way out on an axis; the first goes up.
    fn place(&self, axis: usize, part: f32) -> Point {
        let angle = axis as f32 / self.axes.len().max(1) as f32 * TAU;
        Point::new(angle.sin() * part * RADIUS, -angle.cos() * part * RADIUS)
    }

    /// The rings, and the axes with their names.
    fn draw_web(&self, svg: &mut Svg, colors: &Colors) -> Rect {
        let ring = Style::line(colors.group_line, 1.0);
        for index in 1..=self.rings {
            let part = index as f32 / self.rings as f32;
            if self.has_corners {
                let corners = (0..=self.axes.len()).map(|axis| self.place(axis, part));
                svg.polyline(&corners.collect::<Vec<_>>(), &ring);
            } else {
                svg.circle(Point::default(), part * RADIUS, &ring);
            }
        }
        let mut bounds = Rect::around(Point::default(), Size::new(2.0 * RADIUS, 2.0 * RADIUS));
        for (index, name) in self.axes.iter().enumerate() {
            let end = self.place(index, 1.0);
            svg.line(Point::default(), end, &Style::line(colors.line, 1.0));
            let label = Label::new(name, 160.0);
            let (dx, dy) = (end.x / RADIUS, end.y / RADIUS);
            let at = end.moved(
                dx * (BESIDE + label.size.width / 2.0),
                dy * (BESIDE + label.size.height / 2.0),
            );
            svg.label(&label, at, &colors.text.to_string());
            bounds = bounds.with(Rect::around(at, label.size));
        }
        bounds
    }

    /// A line through all points and back to the first; round, unless the web has corners.
    fn outline(&self, points: &[Point]) -> String {
        let count = points.len();
        let mut path = String::new();
        let Some(first) = points.first() else {
            return path;
        };
        let _ = write!(path, "M{:.1} {:.1}", first.x, first.y);
        for index in 0..count {
            let at = |step: usize| points[(index + count + step - 1) % count];
            let (before, from, to, after) = (at(0), at(1), at(2), at(3));
            if self.has_corners {
                let _ = write!(path, "L{:.1} {:.1}", to.x, to.y);
                continue;
            }
            let bend = |from: Point, to: Point| {
                (
                    (to.x - from.x) * self.tension,
                    (to.y - from.y) * self.tension,
                )
            };
            let (out, back) = (bend(before, to), bend(from, after));
            let (a, b) = (from.moved(out.0, out.1), to.moved(-back.0, -back.1));
            let _ = write!(
                path,
                "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
                a.x, a.y, b.x, b.y, to.x, to.y
            );
        }
        path + "Z"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_have_a_value_for_every_axis() {
        let text = "radar\naxis a[\"An A\"], b\naxis c\ncurve x{1, 2, 3}, y[\"Why\"]{ c: 1,\n\
                    a: 3, b: 2 }\nmax 4\nticks 3\ngraticule polygon\nshowLegend false";
        let radar = read(&Source::read(text)).unwrap();
        assert_eq!(radar.axes, ["An A", "b", "c"]);
        let curves: Vec<_> = radar
            .curves
            .iter()
            .map(|c| (&*c.name, &*c.values))
            .collect();
        assert_eq!(
            curves,
            [("x", &[1.0, 2.0, 3.0][..]), ("Why", &[3.0, 2.0, 1.0])]
        );
        assert_eq!((radar.max, radar.rings), (4.0, 3));
        assert!(radar.has_corners && !radar.shows_legend);
        for wrong in ["{1}", "{1, 2, 3}", "{1, x: 2}", "{1, two}", "1, 2"] {
            let text = format!("radar\naxis a, b\ncurve c{wrong}");
            let error = read(&Source::read(&text)).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 3, .. }), "{wrong}");
        }
    }
}
