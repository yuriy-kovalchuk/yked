//! The grid layout: boxes in rows and columns, where the text says or in their order, with lines
//! that go around them.

mod cells;
mod route;

use std::collections::{HashMap, VecDeque};

use super::arrange::Scene;
use super::{Plan, Target};
use crate::mermaid::Error;
use crate::mermaid::config::Config;
use crate::mermaid::source::settings;

/// The settings of the layout, and what is said of the place of each box.
#[derive(Debug, Clone)]
pub struct Grid {
    columns: usize,
    row_gap: f32,
    column_gap: f32,
    /// Between boxes that share a cell.
    cell_gap: f32,
    /// Between a group's edge and what is in it.
    padding: f32,
    title_gap: f32,
    /// How round the corners of lines are.
    corner: f32,
    base: Place,
    /// By name; one that is there more than once has more than one place.
    named: HashMap<String, VecDeque<Place>>,
    places: HashMap<Target, Place>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Place {
    row: Option<i32>,
    column: Option<i32>,
    across: Option<Side>,
    down: Option<Side>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Start,
    Center,
    End,
}

impl Side {
    /// How much of the free room is before something on this side.
    fn share(self) -> f32 {
        match self {
            Self::Start => 0.0,
            Self::Center => 0.5,
            Self::End => 1.0,
        }
    }
}

const KEYS: [&str; 4] = ["row", "column", "horizontalAlign", "verticalAlign"];

impl Place {
    /// Takes in `name: value`, if it is about a place.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let wrong = || format!("'{value}' is no {name}");
        match name {
            "row" | "column" => {
                let number = value.parse().ok();
                let is_whole = |n: &f64| n.fract() == 0.0 && n.abs() < 1e9;
                let number = number.filter(is_whole).ok_or_else(wrong)? as i32;
                let at = if name == "row" {
                    &mut self.row
                } else {
                    &mut self.column
                };
                *at = Some(number);
            }
            "horizontalAlign" | "verticalAlign" => {
                let side = match value {
                    "left" | "top" => Side::Start,
                    "center" => Side::Center,
                    "right" | "bottom" => Side::End,
                    _ => return Err(wrong()),
                };
                let at = if name == "verticalAlign" {
                    &mut self.down
                } else {
                    &mut self.across
                };
                *at = Some(side);
            }
            _ => {}
        }
        Ok(())
    }

    /// `{ row: 1, column: 2 }`
    fn read(text: &str) -> Result<Self, String> {
        let mut place = Self::default();
        let text = text.trim().trim_start_matches('{').trim_end_matches('}');
        for (name, value) in settings(text) {
            place.set(&name, &value)?;
        }
        Ok(place)
    }

    /// This one, and where it says nothing, `other`.
    fn or(self, other: Self) -> Self {
        Self {
            row: self.row.or(other.row),
            column: self.column.or(other.column),
            across: self.across.or(other.across),
            down: self.down.or(other.down),
        }
    }
}

impl Grid {
    /// The layout `config` asks for, if it asks for this one.
    pub fn read(config: &Config) -> Result<Option<Self>, Error> {
        if config.get("layout") != Some("grid") {
            return Ok(None);
        }
        let error = |message| Error::Invalid { line: 1, message };
        let number = |name: &str, default: f32| {
            let number = config.number(&format!("grid.{name}"));
            number.unwrap_or(default).clamp(0.0, 1000.0)
        };
        let mut base = Place::default();
        for name in ["horizontalAlign", "verticalAlign"] {
            if let Some(value) = config.get(&format!("grid.{name}")) {
                base.set(name, value).map_err(error)?;
            }
        }
        let mut named: HashMap<String, VecDeque<Place>> = HashMap::new();
        for (name, value) in config.under("grid.placements.") {
            // `A: { row: 1 }`, or `row: 1` on a line under `A:`
            let own = name.rsplit_once('.').filter(|(_, key)| KEYS.contains(key));
            if let (Some((name, key)), false) = (own, value.contains('{')) {
                let places = named.entry(name.to_string()).or_default();
                if places.is_empty() {
                    places.push_back(Place::default());
                }
                places[0].set(key, value).map_err(error)?;
                continue;
            }
            let places = value.lines().filter(|line| !line.trim().is_empty());
            let places = places.map(Place::read).collect::<Result<_, _>>();
            named.insert(name.to_string(), places.map_err(error)?);
        }
        let is_rounded = config
            .get("grid.curve")
            .is_none_or(|curve| curve != "linear");
        Ok(Some(Self {
            columns: number("columns", 0.0) as usize,
            row_gap: number("rowGap", 50.0),
            column_gap: number("columnGap", 50.0),
            cell_gap: number("cellGap", 20.0),
            padding: number("containerPadding", 20.0),
            title_gap: number("titleGap", 8.0),
            corner: if is_rounded {
                number("edgeCornerRadius", 5.0)
            } else {
                0.0
            },
            base,
            named,
            places: HashMap::new(),
        }))
    }

    /// Keeps the place of `target`, which is called `id`: what is said beside it, and then what
    /// the settings say.
    pub fn place(&mut self, target: Target, id: &str, own: Place) {
        let named = self.named.get_mut(id).and_then(VecDeque::pop_front);
        self.places
            .insert(target, own.or(named.unwrap_or_default()));
    }

    fn of(&self, target: Target) -> Place {
        let place = self.places.get(&target).copied().unwrap_or_default();
        place.or(self.base)
    }

    pub(super) fn arrange(&self, plan: &Plan) -> Scene {
        let placed = cells::place(plan, self);
        route::join(plan, self, placed)
    }
}
