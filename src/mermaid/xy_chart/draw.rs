//! Drawing an XY chart. Everything is worked out along the categories and along the values, and
//! [`Frame`] turns that into places, whichever way the chart runs.

use super::scale::Scale;
use super::{Kind, Plot, ValuesAt, XyChart};
use crate::mermaid::geometry::{Point, Rect};
use crate::mermaid::label::Label;
use crate::mermaid::legend::Legend;
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

/// Between an axis and what is written beside it.
const BESIDE: f32 = 8.0;
/// How much of a category's room its bars take.
const FULL: f32 = 0.8;

/// The plot's own area, from 0, 0 on.
struct Frame {
    is_sideways: bool,
    width: f32,
    height: f32,
    scale: Scale,
    /// The categories, and the room of each.
    count: usize,
    slot: f32,
}

impl Frame {
    /// The place `along` the categories, in pixels, and `part` of the way up the values.
    fn point(&self, along: f32, part: f32) -> Point {
        if self.is_sideways {
            Point::new(part * self.width, along)
        } else {
            Point::new(along, (1.0 - part) * self.height)
        }
    }

    fn middle(&self, category: usize) -> f32 {
        (category as f32 + 0.5) * self.slot
    }

    fn room(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width, self.height)
    }

    /// How long the values' side is.
    fn length(&self) -> f32 {
        if self.is_sideways {
            self.width
        } else {
            self.height
        }
    }

    /// The size of `text` along the values.
    fn along(&self, text: &Label) -> f32 {
        if self.is_sideways {
            text.size.width
        } else {
            text.size.height
        }
    }

    /// Whether a bar over `part` of the values has its own in it, which is `along` long: one that
    /// is too short has it outside.
    fn holds(&self, values_at: ValuesAt, along: f32, part: f32) -> bool {
        values_at == ValuesAt::Inside && along + 4.0 <= part * self.length()
    }
}

impl Diagram for XyChart {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let frame = self.frame();
        let mut svg = Svg::default();
        let values = self.draw_values_axis(&mut svg, &frame, colors);
        let categories = self.draw_categories_axis(&mut svg, &frame, colors);
        let mut bounds = frame.room().with(values).with(categories);
        let bars: Vec<(usize, &Plot)> = self.plots_of(Kind::Bar).collect();
        for (place, &(index, plot)) in bars.iter().enumerate() {
            let style = Style::in_color(&self.palette.color(index, colors), colors);
            let side = (place, bars.len());
            bounds = bounds.with(self.draw_bars(&mut svg, plot, side, &style, &frame, colors));
        }
        for (index, plot) in self.plots_of(Kind::Line) {
            let color = self.palette.color(index, colors);
            bounds = bounds.with(draw_line(&mut svg, plot, &color, &frame, colors));
        }
        let named = self.plots.iter().enumerate();
        let named = named.filter(|(_, plot)| self.shows_legend && !plot.name.is_empty());
        let rows = named.map(|(index, plot)| {
            (
                Label::new(&plot.name, 200.0),
                self.palette.color(index, colors),
            )
        });
        let legend = Legend::new(rows.collect());
        if !legend.is_empty() {
            let at = Point::new(bounds.right() + 20.0, 0.0);
            bounds = bounds.with(legend.draw(&mut svg, at, colors));
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl XyChart {
    /// The plots of one kind, each with its place among all.
    fn plots_of(&self, kind: Kind) -> impl Iterator<Item = (usize, &Plot)> {
        let plots = self.plots.iter().enumerate();
        plots.filter(move |(_, plot)| plot.kind == kind)
    }

    fn frame(&self) -> Frame {
        // the axes and the title are around it
        let (width, height) = (self.width * 0.88, self.height * 0.78);
        let longest = self.plots.iter().map(|plot| plot.values.len()).max();
        let count = self.categories.names.len().max(longest.unwrap_or(0)).max(1);
        let scale = self.values.range.unwrap_or_else(|| {
            let values = || self.plots.iter().flat_map(|plot| &plot.values);
            // bars stand on 0
            let base = self.plots_of(Kind::Bar).next().map(|_| 0.0);
            let all = || values().map(|(value, _)| *value).chain(base);
            let min = all().reduce(f64::min).unwrap_or(0.0);
            (min, all().reduce(f64::max).unwrap_or(1.0))
        });
        let length = if self.is_sideways { height } else { width };
        Frame {
            is_sideways: self.is_sideways,
            width,
            height,
            scale: Scale::new(scale.0, scale.1),
            count,
            slot: length / count as f32,
        }
    }

    /// The numbers, a faint line across at each, and the title.
    fn draw_values_axis(&self, svg: &mut Svg, frame: &Frame, colors: &Colors) -> Rect {
        let mut room = frame.room();
        let end = frame.count as f32 * frame.slot;
        for (value, text) in frame.scale.ticks(8) {
            let part = frame.scale.part(value);
            let (from, to) = (frame.point(0.0, part), frame.point(end, part));
            svg.line(from, to, &Style::line(colors.group_line, 1.0));
            let label = Label::plain(&text);
            room = room.with(draw_beside(svg, &label, from, !frame.is_sideways, colors));
        }
        draw_title(
            svg,
            &self.values.title,
            room,
            !frame.is_sideways,
            frame,
            colors,
        )
    }

    /// How far the values under bars go past the plot, where the categories' names are.
    fn overhang(&self, frame: &Frame) -> f32 {
        let Some(values_at) = self.values_on_bars else {
            return 0.0;
        };
        let base = frame.scale.part(0.0);
        let values = self.plots_of(Kind::Bar).flat_map(|(_, plot)| &plot.values);
        let past = values.map(|(value, _)| {
            let end = frame.scale.part(*value);
            let along = frame.along(&Label::plain(&value.to_string()));
            if end >= base || frame.holds(values_at, along, base - end) {
                return 0.0;
            }
            along + 4.0 - end * frame.length()
        });
        past.fold(0.0, f32::max)
    }

    /// The categories' names, or the numbers they stand for, with the line under them.
    fn draw_categories_axis(&self, svg: &mut Svg, frame: &Frame, colors: &Colors) -> Rect {
        let mut room = frame.room();
        let end = frame.count as f32 * frame.slot;
        let line = Style::line(colors.line, 1.5);
        svg.line(frame.point(0.0, 0.0), frame.point(end, 0.0), &line);
        let names: Vec<(f32, Label)> = match self.categories.range {
            Some((start, stop)) => {
                let scale = Scale::new(start, stop);
                let ticks = scale.ticks(10).into_iter();
                // the first value is in the middle of its room, as the last is
                let before = if frame.count > 1 {
                    frame.slot / 2.0
                } else {
                    0.0
                };
                let length = end - 2.0 * before;
                let place = |value| before + scale.part(value) * length;
                ticks
                    .map(|(value, text)| (place(value), Label::plain(&text)))
                    .collect()
            }
            None => {
                let names = self.categories.names.iter().enumerate();
                names
                    .map(|(index, name)| (frame.middle(index), Label::new(name, 200.0)))
                    .collect()
            }
        };
        let widest = names
            .iter()
            .map(|(_, name)| name.size.width)
            .fold(0.0, f32::max);
        // names that would meet are turned
        let is_turned = !frame.is_sideways && widest > frame.slot - 6.0 && names.len() > 1;
        let past = self.overhang(frame);
        for (along, name) in &names {
            let at = match frame.is_sideways {
                true => Point::new(-past, *along),
                false => Point::new(*along, frame.height + past),
            };
            room = room.with(if is_turned {
                draw_turned(svg, name, at, colors)
            } else {
                draw_beside(svg, name, at, frame.is_sideways, colors)
            });
        }
        draw_title(
            svg,
            &self.categories.title,
            room,
            frame.is_sideways,
            frame,
            colors,
        )
    }

    /// Draws the bars of one plot, which is the first of `side` among so many.
    fn draw_bars(
        &self,
        svg: &mut Svg,
        plot: &Plot,
        side: (usize, usize),
        style: &Style,
        frame: &Frame,
        colors: &Colors,
    ) -> Rect {
        let mut room = frame.room();
        let base = frame.scale.part(0.0);
        let width = frame.slot * FULL / side.1 as f32;
        for (category, (value, _)) in plot.values.iter().enumerate() {
            let start = frame.middle(category) - frame.slot * FULL / 2.0 + side.0 as f32 * width;
            let end = frame.scale.part(*value);
            let bar = Rect::between(frame.point(start, base), frame.point(start + width, end));
            svg.rect(bar, 0.0, style);
            // a text beside the value is only for lines
            let Some(values_at) = self.values_on_bars else {
                continue;
            };
            let text = Label::plain(&value.to_string());
            let along = frame.along(&text);
            let is_inside = frame.holds(values_at, along, (end - base).abs());
            let is_below = end < base;
            let away = (along / 2.0 + 4.0) * if is_inside == is_below { 1.0 } else { -1.0 };
            let top = frame.point(start + width / 2.0, end);
            let at = match frame.is_sideways {
                true => top.moved(away, 0.0),
                false => top.moved(0.0, -away),
            };
            let color = match is_inside {
                true => style.text_color(colors),
                false => colors.text.to_string(),
            };
            svg.label(&text, at, &color);
            room = room.with(Rect::around(at, text.size));
        }
        room
    }
}

fn draw_line(svg: &mut Svg, plot: &Plot, color: &str, frame: &Frame, colors: &Colors) -> Rect {
    let mut room = frame.room();
    let points: Vec<Point> = plot
        .values
        .iter()
        .enumerate()
        .map(|(index, (value, _))| frame.point(frame.middle(index), frame.scale.part(*value)))
        .collect();
    let style = Style {
        stroke: Some(color.to_string()),
        ..Style::line(colors.line, 2.0)
    };
    svg.polyline(&points, &style);
    for (point, (_, label)) in points.iter().zip(&plot.values) {
        if label.is_empty() && points.len() > 1 {
            continue;
        }
        svg.circle(*point, 4.0, &Style::in_color(color, colors));
        let label = Label::new(label, 200.0);
        let at = match frame.is_sideways {
            true => point.moved(8.0 + label.size.width / 2.0, 0.0),
            false => point.moved(0.0, -8.0 - label.size.height / 2.0),
        };
        svg.label(&label, at, color);
        room = room.with(Rect::around(at, label.size));
    }
    room
}

/// Writes `label` at the place `at` of an axis: to its left, or under it.
fn draw_beside(svg: &mut Svg, label: &Label, at: Point, is_left: bool, colors: &Colors) -> Rect {
    let center = if is_left {
        Point::new(at.x - BESIDE - label.size.width / 2.0, at.y)
    } else {
        Point::new(at.x, at.y + BESIDE + label.size.height / 2.0)
    };
    svg.label(label, center, &colors.text.to_string());
    Rect::around(center, label.size)
}

/// Writes `label` so that it goes up to `at`.
fn draw_turned(svg: &mut Svg, label: &Label, at: Point, colors: &Colors) -> Rect {
    let end = at.moved(6.0, BESIDE);
    let mut text = Svg::default();
    let start = end.moved(-label.size.width, 0.0);
    text.text(label, start, Align::Start, &colors.text.to_string());
    svg.turned(text, end, -45.0);
    let side = (label.size.width + label.size.height) * 0.71;
    Rect::new(end.x - side, end.y, side + label.size.height * 0.71, side)
}

/// An axis' title, outside of `room`, which the axis takes already.
fn draw_title(
    svg: &mut Svg,
    title: &str,
    room: Rect,
    is_left: bool,
    frame: &Frame,
    colors: &Colors,
) -> Rect {
    if title.is_empty() {
        return room;
    }
    let label = Label::new(title, if is_left { frame.height } else { frame.width });
    let out = BESIDE + label.size.height / 2.0;
    let color = colors.text.to_string();
    if !is_left {
        let at = Point::new(frame.width / 2.0, room.bottom() + out);
        svg.label(&label, at, &color);
        return room.with(Rect::around(at, label.size));
    }
    let at = Point::new(room.x - out, frame.height / 2.0);
    let mut text = Svg::default();
    text.label(&label, at, &color);
    svg.turned(text, at, -90.0);
    room.with(Rect::around(at, label.size.turned()))
}
