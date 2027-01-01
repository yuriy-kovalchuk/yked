//! Pie charts: slices clockwise from the top, and a legend that names them.

use std::f32::consts::{PI, TAU};

use super::geometry::{Point, Rect, Size};
use super::label::{LINE_HEIGHT, Label, text_width};
use super::source::{Source, unquoted};
use super::svg::{Align, Colors, Style, Svg};
use super::{Diagram, Drawing, Error};

const RADIUS: f32 = 150.0;
/// How far the highlighted slice stands out.
const OUT: f32 = 12.0;
/// The side of a colour's square in the legend, and the room between the legend and the pie.
const SQUARE: f32 = 16.0;
const GAP: f32 = 30.0;

#[derive(Debug)]
pub struct Pie {
    title: Option<String>,
    slices: Vec<Slice>,
    shows_values: bool,
    /// Where the shares are written, and where the hole ends, as parts of the radius.
    text_at: f32,
    hole: f32,
    legend: Legend,
    highlighted: Option<String>,
}

#[derive(Debug)]
struct Slice {
    name: String,
    value: f64,
}

/// Where the legend is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Legend {
    Top,
    Bottom,
    Left,
    Right,
    Center,
}

pub fn read(source: &Source) -> Result<Pie, Error> {
    let config = &source.config;
    let mut pie = Pie {
        title: None,
        slices: Vec::new(),
        shows_values: false,
        text_at: config
            .number("pie.textPosition")
            .unwrap_or(0.75)
            .clamp(0.0, 1.0),
        hole: config
            .number("pie.donutHole")
            .unwrap_or(0.0)
            .clamp(0.0, 0.9),
        legend: match config.get("pie.legendPosition") {
            Some("top") => Legend::Top,
            Some("bottom") => Legend::Bottom,
            Some("left") => Legend::Left,
            Some("center") => Legend::Center,
            _ => Legend::Right,
        },
        highlighted: config.get("pie.highlightSlice").map(str::to_string),
    };
    let mut cursor = source.cursor();
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            break;
        }
        if cursor.keyword(&["showData"]).is_some() {
            pie.shows_values = true;
            continue;
        }
        if cursor.keyword(&["title"]).is_some() {
            pie.title = Some(cursor.line().to_string());
            continue;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let line = cursor.line();
        if line == "showData" {
            pie.shows_values = true;
        } else {
            let (name, value) = line.rsplit_once(':').ok_or_else(|| here.unexpected())?;
            let value: f64 = value.trim().parse().map_err(|_| here.unexpected())?;
            if !value.is_finite() || value < 0.0 {
                return Err(here.error("a slice is a number from 0 up"));
            }
            pie.slices.push(Slice {
                name: unquoted(name.trim()).to_string(),
                value,
            });
        }
    }
    Ok(pie)
}

impl Diagram for Pie {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let outer = RADIUS + OUT;
        let whole = Rect::new(-outer, -outer, 2.0 * outer, 2.0 * outer);
        self.draw_slices(&mut svg, colors);
        let bounds = self.draw_legend(&mut svg, whole, colors);
        Ok(svg.finish(bounds, colors))
    }
}

impl Pie {
    fn draw_slices(&self, svg: &mut Svg, colors: &Colors) {
        // as parts of the largest, which adds up for any numbers
        let largest = self.slices.iter().map(|s| s.value).fold(0.0, f64::max);
        let total: f64 = self.slices.iter().map(|s| s.value / largest).sum();
        let hole = RADIUS * self.hole;
        let mut shares = Vec::new();
        let mut start = 0.0;
        for (index, slice) in self.slices.iter().enumerate() {
            let part = (slice.value / largest / total) as f32;
            let angle = part * TAU;
            if angle.is_nan() || angle <= 0.0 {
                continue;
            }
            let middle = start + angle / 2.0;
            let is_out = self.highlighted.as_ref() == Some(&slice.name);
            let at = on_circle(middle, if is_out { OUT } else { 0.0 });
            let fill = color_of(index, colors);
            let style = Style::filled(fill, colors.background);
            svg.path(&outline(start, angle, hole), at, &style);
            let share = format!("{:.0}%", part * 100.0);
            // where the text would stand over its neighbours, the legend has to do
            let nearest = if hole > 0.0 {
                (RADIUS + hole) / 2.0
            } else {
                0.0
            };
            let away = (RADIUS * self.text_at).max(nearest);
            if angle * away > text_width(&share, false) + 4.0 || angle > PI {
                let place = on_circle(middle, away);
                shares.push((Label::plain(&share), place.moved(at.x, at.y), style));
            }
            start += angle;
        }
        for (label, at, style) in shares {
            svg.label(&label, at, &style.text_color(colors));
        }
    }

    /// Draws the legend beside `pie`, and gives the room both take.
    fn draw_legend(&self, svg: &mut Svg, pie: Rect, colors: &Colors) -> Rect {
        let labels: Vec<Label> = self
            .slices
            .iter()
            .map(|slice| {
                let value = if self.shows_values {
                    format!(" [{}]", slice.value)
                } else {
                    String::new()
                };
                Label::new(&format!("{}{value}", slice.name), 400.0)
            })
            .collect();
        let row = |label: &Label| label.size.height.max(LINE_HEIGHT) + 4.0;
        let width = labels.iter().map(|l| l.size.width).fold(0.0, f32::max);
        let size = Size::new(width + SQUARE + 8.0, labels.iter().map(row).sum());
        if labels.is_empty() {
            return pie;
        }
        let beside = GAP + size.width / 2.0 + pie.width / 2.0;
        let under = GAP + size.height / 2.0 + pie.height / 2.0;
        let center = match self.legend {
            Legend::Right => Point::new(beside, 0.0),
            Legend::Left => Point::new(-beside, 0.0),
            Legend::Top => Point::new(0.0, -under),
            Legend::Bottom => Point::new(0.0, under),
            Legend::Center => Point::default(),
        };
        let place = Rect::around(center, size);
        let mut y = place.y;
        for (index, label) in labels.iter().enumerate() {
            let fill = color_of(index, colors);
            let square = Rect::new(place.x, y + (LINE_HEIGHT - SQUARE) / 2.0, SQUARE, SQUARE);
            svg.rect(square, 2.0, &Style::filled(fill, colors.background));
            let at = Point::new(square.right() + 8.0, y);
            svg.text(label, at, Align::Start, &colors.text.to_string());
            y += row(label);
        }
        pie.with(place)
    }
}

fn color_of(index: usize, colors: &Colors) -> super::Rgb {
    colors.series[index % colors.series.len()]
}

/// A place `away` from the middle, at an angle from the top.
fn on_circle(angle: f32, away: f32) -> Point {
    Point::new(angle.sin() * away, -angle.cos() * away)
}

/// A slice around 0, 0. Its arcs are in halves, as an arc all around has no end.
fn outline(start: f32, angle: f32, hole: f32) -> String {
    let at = |part: f32, away: f32| {
        let p = on_circle(start + angle * part, away);
        format!("{:.2} {:.2}", p.x, p.y)
    };
    let arc = |away: f32, turn: u8, to: f32| {
        let (half, end) = (at(0.5, away), at(to, away));
        format!("A{away} {away} 0 0 {turn} {half}A{away} {away} 0 0 {turn} {end}")
    };
    let outer = format!("M{}{}", at(0.0, RADIUS), arc(RADIUS, 1, 1.0));
    if hole > 0.0 {
        format!("{outer}L{}{}Z", at(1.0, hole), arc(hole, 0, 0.0))
    } else if angle > TAU - 1e-3 {
        format!("{outer}Z")
    } else {
        format!("{outer}L0 0Z")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pie_reads_its_slices_title_and_settings() {
        let text = "---\nconfig:\n  pie:\n    donutHole: 2\n    legendPosition: left\n---\n\
                    pie showData title Pets: all\n\"Dogs: big\" : 3.5\n\"Cats\":1";
        let pie = read(&Source::read(text)).unwrap();
        assert_eq!(pie.title.as_deref(), Some("Pets: all"));
        assert!(pie.shows_values);
        assert_eq!((pie.hole, pie.legend), (0.9, Legend::Left));
        let slices: Vec<_> = pie.slices.iter().map(|s| (&*s.name, s.value)).collect();
        assert_eq!(slices, [("Dogs: big", 3.5), ("Cats", 1.0)]);
    }

    #[test]
    fn a_slice_below_zero_is_an_error_on_its_line() {
        let error = read(&Source::read("pie\n\"a\" : 1\n\"b\" : -1")).unwrap_err();
        assert!(matches!(error, Error::Invalid { line: 3, .. }), "{error:?}");
    }
}
