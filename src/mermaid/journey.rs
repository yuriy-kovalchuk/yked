//! User journeys: what somebody does, step by step, and how each step feels.

use std::collections::HashMap;

use super::geometry::{Point, Rect};
use super::label::Label;
use super::legend::Legend;
use super::palette::Palette;
use super::source::{Source, first_word};
use super::svg::{Colors, Head, Style, Svg};
use super::{Diagram, Drawing, Error};

const WIDTH: f32 = 150.0;
const GAP: f32 = 12.0;
const PADDING: f32 = 10.0;
/// A face, and the room between two scores.
const FACE: f32 = 15.0;
const STEP: f32 = 32.0;
const BEST: f32 = 5.0;

#[derive(Debug)]
pub struct Journey {
    title: Option<String>,
    sections: Vec<Label>,
    tasks: Vec<Task>,
    actors: Vec<String>,
    palette: Palette,
}

#[derive(Debug)]
struct Task {
    name: Label,
    score: f32,
    /// Who takes part, as places in the journey's actors.
    actors: Vec<usize>,
    section: Option<usize>,
}

pub fn read(source: &Source) -> Result<Journey, Error> {
    let mut journey = Journey {
        title: None,
        sections: Vec::new(),
        tasks: Vec::new(),
        actors: Vec::new(),
        palette: Palette::read(&source.config),
    };
    let label = |text: &str| Label::new(text, WIDTH - 2.0 * PADDING);
    let mut actor_named: HashMap<&str, usize> = HashMap::new();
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
        match first_word(line) {
            ("title", title) => journey.title = Some(title.to_string()),
            ("section", name) => journey.sections.push(label(name)),
            _ => {
                let mut parts = line.split(':').map(str::trim);
                let name = parts.next().unwrap_or_default();
                let score = parts.next().ok_or_else(|| here.unexpected())?;
                let score: f32 = score
                    .parse()
                    .ok()
                    .filter(|score| (0.0..=BEST).contains(score))
                    .ok_or_else(|| here.error("a score is a number from 1 to 5"))?;
                let names = parts.next().unwrap_or_default().split(',').map(str::trim);
                let actors = names.filter(|name| !name.is_empty()).map(|name| {
                    *actor_named.entry(name).or_insert_with(|| {
                        journey.actors.push(name.to_string());
                        journey.actors.len() - 1
                    })
                });
                let actors = actors.collect();
                journey.tasks.push(Task {
                    name: label(name),
                    score,
                    actors,
                    section: journey.sections.len().checked_sub(1),
                });
            }
        }
    }
    Ok(journey)
}

impl Diagram for Journey {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let heights = |labels: &mut dyn Iterator<Item = &Label>| {
            let tallest = labels.map(|label| label.size.height).fold(0.0, f32::max);
            tallest + 2.0 * PADDING
        };
        let names = match self.sections.is_empty() {
            true => 0.0,
            false => heights(&mut self.sections.iter()),
        };
        let top = if names > 0.0 { names + GAP } else { 0.0 };
        // who takes part is shown along the lower edge of a task
        let bottom = top + heights(&mut self.tasks.iter().map(|task| &task.name)) + 10.0;
        let base = bottom + 30.0 + STEP * BEST + FACE;
        let left = |task: usize| task as f32 * (WIDTH + GAP);
        let end = left(self.tasks.len().max(1)) + GAP;

        let mut svg = Svg::default();
        let line = Style::line(colors.line, 1.5);
        let (from, to) = (Point::new(0.0, base), Point::new(end, base));
        svg.line(from, to, &line);
        svg.head(Head::Arrow, from, to, &colors.line.to_string());
        let mut first = 0;
        for tasks in self.tasks.chunk_by(|a, b| a.section == b.section) {
            if let Some(section) = tasks[0].section {
                let width = tasks.len() as f32 * (WIDTH + GAP) - GAP;
                let rect = Rect::new(left(first), 0.0, width, names);
                let style = self.style(Some(section), colors);
                svg.block(&self.sections[section], rect, &style, colors);
            }
            first += tasks.len();
        }
        for (index, task) in self.tasks.iter().enumerate() {
            let rect = Rect::new(left(index), top, WIDTH, bottom - top);
            let x = rect.center().x;
            let dashed = Style::line(colors.group_line, 1.0).dashed("3 4");
            svg.line(Point::new(x, bottom), Point::new(x, base), &dashed);
            svg.block(&task.name, rect, &self.style(task.section, colors), colors);
            // many of them stand closer
            let gaps = task.actors.len().saturating_sub(1).max(1) as f32;
            let beside = ((WIDTH - 24.0) / gaps).min(12.0);
            for (place, &actor) in task.actors.iter().enumerate() {
                let at = Point::new(rect.x + 12.0 + place as f32 * beside, bottom);
                let style = Style::in_color(&self.actor_color(actor, colors), colors);
                svg.circle(at, 6.0, &style);
            }
            let y = bottom + 30.0 + (BEST - task.score) * STEP;
            draw_face(&mut svg, Point::new(x, y), task.score, colors);
        }
        let mut bounds = Rect::new(0.0, 0.0, end, base + 8.0);
        let actors = self.actors.iter().enumerate();
        let rows =
            actors.map(|(index, name)| (Label::new(name, 200.0), self.actor_color(index, colors)));
        let legend = Legend::new(rows.collect());
        if !legend.is_empty() {
            let at = Point::new(-legend.size().width - 2.0 * GAP, top);
            bounds = bounds.with(legend.draw(&mut svg, at, colors));
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Journey {
    fn style(&self, section: Option<usize>, colors: &Colors) -> Style {
        Style::in_color(&self.palette.color(section.unwrap_or(0), colors), colors)
    }

    /// Actors take their colours from the other end, to be unlike the first sections.
    fn actor_color(&self, actor: usize, colors: &Colors) -> String {
        let count = colors.series.len();
        colors.series[count - 1 - actor % count].to_string()
    }
}

/// A face as glad as the score is high.
fn draw_face(svg: &mut Svg, center: Point, score: f32, colors: &Colors) {
    svg.circle(center, FACE, &Style::filled(colors.note, colors.note_line));
    let ink = Style::filled(colors.text, colors.text);
    for side in [-5.0, 5.0] {
        svg.circle(center.moved(side, -4.0), 1.5, &ink);
    }
    let mouth = match score {
        score if score > 3.0 => "M-7 3Q0 12 7 3",
        score if score < 3.0 => "M-7 8Q0 0 7 8",
        _ => "M-6 6L6 6",
    };
    svg.path(mouth, center, &Style::line(colors.text, 1.5));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_know_their_section_and_who_takes_part() {
        let text = "journey\ntitle T\na: 5: Me\nsection S\nb: 1.5: Cat, Me\nc: 3";
        let journey = read(&Source::read(text)).unwrap();
        let tasks: Vec<_> = journey
            .tasks
            .iter()
            .map(|t| (t.score, t.section, t.actors.clone()))
            .collect();
        let expected = [
            (5.0, None, vec![0]),
            (1.5, Some(0), vec![1, 0]),
            (3.0, Some(0), vec![]),
        ];
        assert_eq!(tasks, expected);
        for wrong in ["a", "a: many: Me", "a: 9: Me"] {
            let error = read(&Source::read(&format!("journey\n{wrong}"))).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 2, .. }), "{wrong}");
        }
    }
}
