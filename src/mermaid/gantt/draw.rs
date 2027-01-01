//! Drawing a Gantt chart: a row for each task, the sections' names on the left, dates below.

use super::date::{DAY, Moment, written};
use super::ticks::Step;
use super::{Gantt, Kind, Section, Task};
use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::{LINE_HEIGHT, Label};
use crate::mermaid::svg::{Align, Colors, Style, Svg};
use crate::mermaid::{Diagram, Drawing, Error};

/// The width of the time shown, without the names beside it.
const WIDTH: f32 = 860.0;
const ROW: f32 = 30.0;
const BAR: f32 = 23.0;
/// Around a name beside its bar.
const GAP: f32 = 6.0;

/// The time shown, and the place of each moment in it.
#[derive(Clone, Copy)]
struct Scale {
    start: Moment,
    end: Moment,
}

impl Scale {
    fn of(chart: &Gantt) -> Self {
        let tasks = || chart.sections.iter().flat_map(|section| &section.tasks);
        let start = tasks().map(|task| task.start).min().unwrap_or(0);
        let end = tasks().map(|task| task.end).max().unwrap_or(0);
        let end = if end == start { start + DAY } else { end };
        Self { start, end }
    }

    fn x(self, at: Moment) -> f32 {
        ((at - self.start) as f64 / (self.end - self.start) as f64 * f64::from(WIDTH)) as f32
    }

    fn has(self, at: Moment) -> bool {
        (self.start..=self.end).contains(&at)
    }
}

/// A name beside or on its bar, drawn over all bars.
struct Name {
    label: Label,
    at: Point,
    color: String,
}

impl Diagram for Gantt {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let scale = Scale::of(self);
        let mut svg = Svg::default();
        let mut bars = Svg::default();
        let mut names = Vec::new();
        let mut bounds = Rect::new(0.0, 0.0, WIDTH, ROW);
        let mut y = 0.0;
        for (index, section) in self.sections.iter().enumerate() {
            let rows = self.rows(section);
            let title = Label::new(&section.name, 160.0).bold();
            let count = rows.iter().max().map_or(0, |last| last + 1);
            let height = (count as f32 * ROW).max(title.size.height + 8.0);
            let band = Rect::new(0.0, y, WIDTH, height);
            if index % 2 == 0 {
                let style = Style::filled(colors.group, colors.group);
                svg.rect(band, 0.0, &style);
            }
            let at = Point::new(
                -title.size.width - 14.0,
                y + (height - title.size.height) / 2.0,
            );
            svg.text(&title, at, Align::Start, &colors.text.to_string());
            bounds = bounds.with(Rect::new(at.x, y, 1.0, height));
            let bars_shown = section
                .tasks
                .iter()
                .filter(|task| task.look.kind != Kind::Line);
            for (task, row) in bars_shown.zip(rows) {
                let middle = y + row as f32 * ROW + ROW / 2.0;
                let name = draw_task(&mut bars, task, middle, scale, colors);
                let left = Point::new(name.at.x, middle - LINE_HEIGHT / 2.0);
                bounds = bounds.with(Rect::new(left.x, left.y, name.label.size.width, 1.0));
                names.push(name);
            }
            y += height;
        }
        let y = y.max(ROW);
        self.draw_free_days(&mut svg, scale, y, colors);
        bounds = bounds.with(self.draw_axis(&mut svg, scale, y, colors));
        svg.add(bars);
        bounds = bounds.with(self.draw_lines(&mut svg, scale, bounds.bottom().max(y), colors));
        for name in names {
            svg.text(&name.label, name.at, Align::Start, &name.color);
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Gantt {
    /// The row of each task that has one. Compact charts put a task in the first that is free.
    fn rows(&self, section: &Section) -> Vec<usize> {
        let tasks = section.tasks.iter();
        let tasks = tasks.filter(|task| task.look.kind != Kind::Line);
        if !self.is_compact {
            return tasks.enumerate().map(|(row, _)| row).collect();
        }
        let mut free_from: Vec<Moment> = Vec::new();
        tasks
            .map(|task| {
                let free = free_from.iter().position(|&end| end <= task.start);
                let row = free.unwrap_or(free_from.len());
                // a milestone takes no time, but its row is not free for another
                let end = task.end.max(task.start + 1);
                match free_from.get_mut(row) {
                    Some(free) => *free = end,
                    None => free_from.push(end),
                }
                row
            })
            .collect()
    }

    fn draw_free_days(&self, svg: &mut Svg, scale: Scale, height: f32, colors: &Colors) {
        let style = Style {
            fill: Some(colors.group_line.to_string()),
            opacity: Some("0.35".to_string()),
            ..Style::default()
        };
        // days in a row are one
        for days in self.free_days.chunk_by(|a, b| b - a == DAY) {
            let start = days[0].max(scale.start);
            let end = (days[days.len() - 1] + DAY).min(scale.end);
            if start < end {
                let (left, right) = (scale.x(start), scale.x(end));
                svg.rect(Rect::new(left, 0.0, right - left, height), 0.0, &style);
            }
        }
    }

    /// The dates with a line up from each, and the room they take.
    fn draw_axis(&self, svg: &mut Svg, scale: Scale, height: f32, colors: &Colors) -> Rect {
        let width = Label::plain(&written(scale.start, &self.axis_format))
            .size
            .width;
        let most = (WIDTH / (width + 24.0)).clamp(2.0, 12.0) as Moment;
        let length = scale.end - scale.start;
        let ticks = |step: Step| step.ticks(scale.start, scale.end, self.week_start);
        let ticks = self
            .step
            .and_then(ticks)
            .or_else(|| ticks(Step::for_length(length, most)));
        let line = Style::line(colors.group_line, 1.0);
        let mut room = Rect::new(0.0, 0.0, WIDTH, height);
        let mut free_from = f32::MIN;
        let mut last = String::new();
        for at in ticks.unwrap_or_default() {
            let x = scale.x(at);
            svg.line(Point::new(x, 0.0), Point::new(x, height + 5.0), &line);
            let date = written(at, &self.axis_format);
            let label = Label::plain(&date);
            if date == last || x - label.size.width / 2.0 < free_from {
                continue;
            }
            last = date;
            free_from = x + label.size.width / 2.0 + 8.0;
            let mut places = vec![height + 7.0 + LINE_HEIGHT / 2.0];
            if self.has_top_axis {
                places.push(-4.0 - LINE_HEIGHT / 2.0);
            }
            for y in places {
                let center = Point::new(x, y);
                svg.label(&label, center, &colors.text.to_string());
                room = room.with(Rect::around(center, label.size));
            }
        }
        svg.line(Point::new(0.0, height), Point::new(WIDTH, height), &line);
        room
    }

    /// The lines down the whole chart: those the text asks for, and the one of today.
    fn draw_lines(&self, svg: &mut Svg, scale: Scale, bottom: f32, colors: &Colors) -> Rect {
        let mut room = Rect::new(0.0, 0.0, WIDTH, bottom);
        if let Some((now, style)) = self.today.as_ref().filter(|(now, _)| scale.has(*now)) {
            let x = scale.x(*now);
            let style = Style::line(colors.series[6], 2.0).with(style);
            svg.line(
                Point::new(x, 0.0),
                Point::new(x, bottom - LINE_HEIGHT - 7.0),
                &style,
            );
        }
        let tasks = self.sections.iter().flat_map(|section| &section.tasks);
        let mut row = 0.0;
        let mut free_from = f32::MIN;
        for task in tasks.filter(|task| task.look.kind == Kind::Line) {
            let x = scale.x(task.start + (task.end - task.start) / 2);
            let label = Label::new(&task.name, 200.0);
            let left = x - label.size.width / 2.0;
            // names that would meet go under each other
            row = if left < free_from {
                row + LINE_HEIGHT
            } else {
                0.0
            };
            free_from = free_from.max(left + label.size.width + GAP);
            let y = bottom + row + label.size.height / 2.0;
            let style = Style::line(colors.series[2], 2.0);
            svg.line(Point::new(x, 0.0), Point::new(x, bottom + row), &style);
            svg.label(&label, Point::new(x, y), &colors.text.to_string());
            room = room.with(Rect::around(Point::new(x, y), label.size));
        }
        room
    }
}

/// Draws a task's bar or milestone, and gives its name with the place for it.
fn draw_task(svg: &mut Svg, task: &Task, middle: f32, scale: Scale, colors: &Colors) -> Name {
    let style = style_of(task, colors);
    let (left, right) = (scale.x(task.start), scale.x(task.end));
    let is_milestone = task.look.kind == Kind::Milestone;
    let shape = if is_milestone {
        let center = Point::new((left + right) / 2.0, middle);
        let half = BAR / 2.0;
        let diamond = format!("M0 -{half}L{half} 0L0 {half}L-{half} 0Z");
        svg.path(&diamond, center, &style);
        Rect::around(center, Size::new(BAR, BAR))
    } else {
        let bar = Rect::new(left, middle - BAR / 2.0, (right - left).max(2.0), BAR);
        svg.rect(bar, 3.0, &style);
        bar
    };
    let label = Label::plain(&task.name);
    let y = middle - LINE_HEIGHT / 2.0;
    let width = label.size.width;
    let fits = !is_milestone && width + 2.0 * GAP <= shape.width;
    let (x, color) = if fits {
        (shape.center().x - width / 2.0, style.text_color(colors))
    } else if shape.right() + GAP + width > WIDTH && shape.x - GAP - width > 0.0 {
        (shape.x - GAP - width, colors.text.to_string())
    } else {
        (shape.right() + GAP, colors.text.to_string())
    };
    Name {
        label,
        at: Point::new(x, y),
        color,
    }
}

fn style_of(task: &Task, colors: &Colors) -> Style {
    let look = task.look;
    let (fill, line) = if look.is_done {
        (colors.group_line, colors.line)
    } else if look.is_active {
        (colors.series[0], colors.node_line)
    } else {
        (colors.node, colors.node_line)
    };
    let style = Style::filled(fill, line);
    if look.is_critical {
        return Style {
            stroke: Some(colors.series[6].to_string()),
            width: Some("2".to_string()),
            ..style
        };
    }
    style
}
