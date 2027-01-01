//! Venn diagrams: sets as circles, which overlap where they have something in common.

mod circles;
mod parse;

pub use parse::read;

use super::geometry::{Point, Rect};
use super::label::Label;
use super::palette::Palette;
use super::svg::{Colors, Style, Svg};
use super::{Diagram, Drawing, Error};
use circles::{Circle, circles, middle_of};

#[derive(Debug)]
pub struct Venn {
    title: Option<String>,
    sets: Vec<Region>,
    unions: Vec<Region>,
    palette: Palette,
}

/// A set, or what some sets have in common.
#[derive(Debug)]
struct Region {
    /// The sets it is in, in their order; of a set only itself.
    sets: Vec<usize>,
    label: String,
    /// How much is in it, next to the others.
    size: f32,
    /// What else is written in it, each with its own look.
    texts: Vec<(String, Style)>,
    style: Style,
}

impl Diagram for Venn {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let circles = circles(&self.sets, &self.unions);
        let mut svg = Svg::default();
        for (index, (set, circle)) in self.sets.iter().zip(&circles).enumerate() {
            let color = self.palette.color(index, colors);
            let base = Style {
                fill: Some(color.clone()),
                stroke: Some(color),
                width: Some("2".to_string()),
                opacity: Some("0.28".to_string()),
                ..Style::default()
            };
            svg.circle(circle.center, circle.radius, &base.with(&set.style));
        }
        let bounds = circles
            .iter()
            .map(|circle| circle.bounds())
            .reduce(Rect::with);
        let mut bounds = bounds.unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
        for region in self.sets.iter().chain(&self.unions) {
            let (middle, room) = middle_of(region, &circles);
            let wrap = (2.0 * room).max(90.0);
            let own = (Label::new(&region.label, wrap).bold(), &region.style);
            let texts = region
                .texts
                .iter()
                .map(|(text, style)| (Label::new(text, wrap), style));
            let labels: Vec<(Label, &Style)> = std::iter::once(own).chain(texts).collect();
            let height: f32 = labels.iter().map(|(label, _)| label.size.height).sum();
            let mut y = middle.y - height / 2.0;
            for (label, style) in labels {
                let center = Point::new(middle.x, y + label.size.height / 2.0);
                // the fill is too thin to be what the text is read on
                let color = style.color.clone();
                svg.label(&label, center, &color.unwrap_or(colors.text.to_string()));
                bounds = bounds.with(Rect::around(center, label.size));
                y += label.size.height;
            }
        }
        Ok(svg.finish(bounds, colors))
    }
}

impl Circle {
    fn bounds(&self) -> Rect {
        let Self { center, radius } = *self;
        Rect::new(
            center.x - radius,
            center.y - radius,
            2.0 * radius,
            2.0 * radius,
        )
    }
}
