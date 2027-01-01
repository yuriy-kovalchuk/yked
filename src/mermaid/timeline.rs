//! Timelines: periods one after another, with what happened in each.

use super::geometry::{Point, Rect};
use super::label::Label;
use super::palette::Palette;
use super::source::{Source, first_word};
use super::svg::{Colors, Head, Style, Svg};
use super::{Diagram, Drawing, Error};

/// How wide every box is, and the room between two and inside one.
const WIDTH: f32 = 170.0;
const GAP: f32 = 12.0;
const PADDING: f32 = 10.0;
/// The room the line of time has beside it.
const AXIS: f32 = 44.0;

#[derive(Debug)]
pub struct Timeline {
    title: Option<String>,
    sections: Vec<Label>,
    periods: Vec<Period>,
    runs_down: bool,
    has_one_color: bool,
    palette: Palette,
}

#[derive(Debug)]
struct Period {
    name: Label,
    events: Vec<Label>,
    section: Option<usize>,
}

pub fn read(source: &Source) -> Result<Timeline, Error> {
    let mut timeline = Timeline {
        title: None,
        sections: Vec::new(),
        periods: Vec::new(),
        runs_down: false,
        has_one_color: source.config.is("timeline.disableMulticolor", false),
        palette: Palette::read(&source.config),
    };
    let mut cursor = source.cursor();
    cursor.skip_spaces();
    for (name, runs_down) in [("LR", false), ("TD", true), ("TB", true)] {
        if cursor.eat(name) {
            timeline.runs_down = runs_down;
        }
    }
    let label = |text: &str| Label::new(text, WIDTH - 2.0 * PADDING);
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
        match first_word(line) {
            ("title", title) => timeline.title = Some(title.to_string()),
            ("section", name) => timeline.sections.push(label(name)),
            _ => {
                let mut parts = parts(line).into_iter();
                let name = parts.next().unwrap_or_default();
                if !name.is_empty() {
                    timeline.periods.push(Period {
                        name: label(name),
                        events: Vec::new(),
                        section: timeline.sections.len().checked_sub(1),
                    });
                }
                let period = timeline.periods.last_mut();
                let period = period.ok_or_else(|| here.error("an event needs a period"))?;
                let events = parts.filter(|text| !text.is_empty());
                period.events.extend(events.map(label));
            }
        }
    }
    Ok(timeline)
}

/// `line` cut at its colons, but not at those in `10:30`.
fn parts(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, _) in line.match_indices(':') {
        if line[at + 1..].starts_with([' ', '\t']) || at + 1 == line.len() {
            parts.push(line[start..at].trim());
            start = at + 1;
        }
    }
    parts.push(line[start..].trim());
    parts
}

impl Diagram for Timeline {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let bounds = if self.runs_down {
            self.draw_down(&mut svg, colors)
        } else {
            self.draw_across(&mut svg, colors)
        };
        Ok(svg.finish(bounds, colors))
    }
}

impl Timeline {
    /// What a period is painted in: the colour of its section, or its own.
    fn style(&self, period: usize, colors: &Colors) -> Style {
        let index = match self.periods[period].section {
            Some(section) => section,
            None if self.has_one_color => 0,
            None => period,
        };
        Style::in_color(&self.palette.color(index, colors), colors)
    }

    fn draw_across(&self, svg: &mut Svg, colors: &Colors) -> Rect {
        let left = |period: usize| period as f32 * (WIDTH + GAP);
        let names = self.sections.iter().map(height_of).fold(0.0, f32::max);
        let top = if names > 0.0 { names + GAP } else { 0.0 };
        let height = self.periods.iter().map(|p| height_of(&p.name));
        let axis = top + height.fold(0.0, f32::max) + AXIS / 2.0;
        let end = left(self.periods.len().max(1)) + GAP;
        let mut bounds = Rect::new(0.0, 0.0, end, axis + 8.0);
        // the lines are under the boxes
        let line = Style::line(colors.line, 1.5);
        let mut boxes = Svg::default();
        for (index, period) in self.periods.iter().enumerate() {
            let style = self.style(index, colors);
            let rect = Rect::new(left(index), top, WIDTH, axis - AXIS / 2.0 - top);
            boxes.block(&period.name, rect, &style, colors);
            let mut y = axis + AXIS / 2.0;
            for event in &period.events {
                let rect = Rect::new(rect.x, y, WIDTH, height_of(event));
                draw_event(&mut boxes, event, rect, &style, colors);
                y = rect.bottom() + GAP;
                bounds = bounds.with(rect);
            }
            if !period.events.is_empty() {
                let (from, to) = (rect.bottom(), axis + AXIS / 2.0);
                let x = rect.center().x;
                let dashed = Style::line(colors.line, 1.5).dashed("3 4");
                svg.line(Point::new(x, from), Point::new(x, to), &dashed);
            }
        }
        let mut first = 0;
        for periods in self.periods.chunk_by(|a, b| a.section == b.section) {
            if let Some(section) = periods[0].section {
                let width = periods.len() as f32 * (WIDTH + GAP) - GAP;
                let rect = Rect::new(left(first), 0.0, width, names);
                let style = self.style(first, colors);
                boxes.block(&self.sections[section], rect, &style, colors);
            }
            first += periods.len();
        }
        draw_axis(svg, Point::new(0.0, axis), Point::new(end, axis), &line);
        svg.add(boxes);
        bounds
    }

    fn draw_down(&self, svg: &mut Svg, colors: &Colors) -> Rect {
        let events_at = WIDTH + AXIS;
        let width = events_at + WIDTH;
        let axis = WIDTH + AXIS / 2.0;
        let mut boxes = Svg::default();
        let mut y = 0.0;
        let mut last = None;
        for (index, period) in self.periods.iter().enumerate() {
            let style = self.style(index, colors);
            if let Some(section) = period.section.filter(|_| period.section != last) {
                let name = &self.sections[section];
                let rect = Rect::new(0.0, y, width, height_of(name));
                boxes.block(name, rect, &style, colors);
                y = rect.bottom() + GAP;
                last = period.section;
            }
            let rect = Rect::new(0.0, y, WIDTH, height_of(&period.name));
            boxes.block(&period.name, rect, &style, colors);
            let middle = rect.center().y;
            for event in &period.events {
                let rect = Rect::new(events_at, y, WIDTH, height_of(event));
                draw_event(&mut boxes, event, rect, &style, colors);
                y = rect.bottom() + GAP;
            }
            if !period.events.is_empty() {
                let dashed = Style::line(colors.line, 1.5).dashed("3 4");
                let (from, to) = (Point::new(WIDTH, middle), Point::new(events_at, middle));
                svg.line(from, to, &dashed);
            }
            y = y.max(rect.bottom() + GAP) + GAP;
        }
        let line = Style::line(colors.line, 1.5);
        draw_axis(svg, Point::new(axis, 0.0), Point::new(axis, y + GAP), &line);
        svg.add(boxes);
        Rect::new(0.0, 0.0, width, y + GAP)
    }
}

fn draw_axis(svg: &mut Svg, from: Point, to: Point, style: &Style) {
    svg.line(from, to, style);
    let color = style.stroke.clone().unwrap_or_default();
    svg.head(Head::Arrow, from, to, &color);
}

/// Something that happened: in a soft tint of its period's colour.
fn draw_event(svg: &mut Svg, event: &Label, rect: Rect, period: &Style, colors: &Colors) {
    let tint = Style {
        opacity: Some("0.25".to_string()),
        ..period.clone()
    };
    svg.rect(rect, 4.0, &tint);
    svg.label(event, rect.center(), &colors.text.to_string());
}

fn height_of(label: &Label) -> f32 {
    label.size.height + 2.0 * PADDING
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_belong_to_the_period_before_them() {
        let text = "timeline TD\ntitle T\n2000 : a\nsection S\n10:30 start : b : c\n : d";
        let timeline = read(&Source::read(text)).unwrap();
        assert!(timeline.runs_down);
        let counts: Vec<_> = timeline
            .periods
            .iter()
            .map(|p| (p.events.len(), p.section))
            .collect();
        assert_eq!(counts, [(1, None), (3, Some(0))]);
    }

    #[test]
    fn an_event_without_a_period_is_an_error() {
        let error = read(&Source::read("timeline\n: a")).unwrap_err();
        assert!(matches!(error, Error::Invalid { line: 2, .. }), "{error:?}");
    }
}
