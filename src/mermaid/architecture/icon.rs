//! The signs on services. Mermaid has five of its own; all others are in packs from the net, so
//! a word of their name stands for them.

use crate::mermaid::geometry::{Point, Rect, Size};
use crate::mermaid::label::Label;
use crate::mermaid::svg::{Style, Svg};

use super::place::TILE;

/// What each is drawn with, around 0, 0.
const SIGNS: [(&str, &str); 5] = [
    (
        "cloud",
        "M-13 13H13A9 9 0 0 0 15 -5A13 13 0 0 0 -10 -8A10.5 10.5 0 0 0 -13 13Z",
    ),
    (
        "database",
        "M-16 -15A16 6 0 0 1 16 -15V15A16 6 0 0 1 -16 15ZM-16 -15A16 6 0 0 0 16 -15\
         M-16 -5A16 6 0 0 0 16 -5M-16 5A16 6 0 0 0 16 5",
    ),
    (
        "disk",
        "M-16 -21H16V21H-16ZM-11 -6A11 11 0 1 0 11 -6A11 11 0 1 0 -11 -6\
         M-2.5 -6A2.5 2.5 0 1 0 2.5 -6A2.5 2.5 0 1 0 -2.5 -6M-10 14L-2 -3",
    ),
    (
        "internet",
        "M-20 0A20 20 0 1 0 20 0A20 20 0 1 0 -20 0M-9 0A9 20 0 1 0 9 0A9 20 0 1 0 -9 0\
         M-20 0H20M-17 -10H17M-17 10H17",
    ),
    (
        "server",
        "M-17 -21H17V-8H-17ZM-17 -6.5H17V6.5H-17ZM-17 8H17V21H-17Z\
         M-12 -14.5H-8M-12 0H-8M-12 14.5H-8M2 -14.5H12M2 0H12M2 14.5H12",
    ),
];

/// A tile with its sign, `size` wide, with its middle at `center`.
pub fn draw(svg: &mut Svg, icon: &str, center: Point, size: f32, tile: &Style, color: &str) {
    let mut drawn = Svg::default();
    drawn.rect(
        Rect::around(Point::default(), Size::new(TILE, TILE)),
        4.0,
        tile,
    );
    if let Some((_, sign)) = SIGNS.iter().find(|(name, _)| *name == icon) {
        let stroke = Style {
            fill: Some("none".to_string()),
            stroke: Some(color.to_string()),
            width: Some("2".to_string()),
            ..Style::default()
        };
        drawn.path(sign, Point::default(), &stroke);
    } else {
        let word = icon.rsplit([':', '-']).next().unwrap_or_default();
        let word = Label::plain(word).shortened(TILE - 6.0);
        drawn.label(&word, Point::default(), color);
    }
    svg.scaled(drawn, center, size / TILE);
}
