//! Reading a Wardley map's text, line by line. Names have spaces in them, without quotes.

use std::collections::HashMap;

use super::{Annotation, Component, Force, Kind, Link, Pipeline, Sourcing, Stage, Wardley};
use crate::mermaid::Error;
use crate::mermaid::chart::{MAX_LINKS, MAX_NODES};
use crate::mermaid::geometry::{Point, Size};
use crate::mermaid::label::Label;
use crate::mermaid::source::{Cursor, Source, first_word, unquoted};

const NAME_WIDTH: f32 = 170.0;

pub fn read(source: &Source) -> Result<Wardley, Error> {
    let stages = ["Genesis", "Custom Built", "Product", "Commodity"];
    let mut reader = Reader {
        cursor: source.cursor(),
        here: source.cursor(),
        component_named: HashMap::new(),
        map: Wardley {
            title: None,
            size: Size::new(1100.0, 600.0),
            stages: (1..)
                .zip(stages)
                .map(|(end, name)| Stage {
                    name: Label::plain(name),
                    end: end as f32 / 4.0,
                })
                .collect(),
            components: Vec::new(),
            links: Vec::new(),
            pipelines: Vec::new(),
            notes: Vec::new(),
            forces: Vec::new(),
            annotations: Vec::new(),
            list: None,
        },
    };
    while reader.next()? {}
    Ok(reader.map)
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    /// The start of the statement that is read.
    here: Cursor<'a>,
    map: Wardley,
    component_named: HashMap<String, usize>,
}

impl<'a> Reader<'a> {
    /// The next line without its comment; `None` at the end.
    fn line(&mut self) -> Option<&'a str> {
        loop {
            self.cursor.take_while(char::is_whitespace);
            self.here = self.cursor.clone();
            if self.cursor.is_done() {
                return None;
            }
            let line = self.cursor.line();
            let line = line.split("%%").next().unwrap_or_default().trim();
            if !line.is_empty() {
                return Some(line);
            }
        }
    }

    /// Reads a statement; whether there was one.
    fn next(&mut self) -> Result<bool, Error> {
        self.cursor.take_while(char::is_whitespace);
        if self.cursor.skips_description() {
            return Ok(true);
        }
        let Some(line) = self.line() else {
            return Ok(false);
        };
        let (word, rest) = first_word(line);
        // a component can be called as a statement is
        if let Some((from, to, link)) = split_link(line) {
            self.link(from, to, link)?;
            return Ok(true);
        }
        match word {
            "title" => self.map.title = Some(unquoted(rest).to_string()),
            "size" => {
                let (x, y) = pair(rest).ok_or_else(|| self.here.unexpected())?;
                self.map.size = Size::new(x.clamp(300.0, 3000.0), y.clamp(200.0, 3000.0));
            }
            "evolution" => self.stages(rest)?,
            "component" => self.component(rest, Kind::Component)?,
            "anchor" => self.component(rest, Kind::Anchor)?,
            "evolve" => {
                let (name, place) = rest.rsplit_once([' ', '\t']).unwrap_or((rest, ""));
                let place = place.parse().ok().and_then(share);
                let place = place.ok_or_else(|| self.here.error("it evolves to a number"))?;
                let index = self.known(name)?;
                let component = &mut self.map.components[index];
                component.later = Some(Point::new(place, component.at.y));
            }
            "pipeline" => self.pipeline(rest)?,
            "note" => {
                let (text, at, _) = self.placed(rest)?;
                self.map.notes.push((Label::new(text, 260.0), at));
            }
            "accelerator" | "deaccelerator" => {
                let (text, at, _) = self.placed(rest)?;
                self.map.forces.push(Force {
                    label: Label::new(text, NAME_WIDTH),
                    at,
                    is_forward: word == "accelerator",
                });
            }
            "annotations" => self.map.list = Some(self.placed(rest)?.1),
            "annotation" => self.annotation(rest)?,
            // how it looks elsewhere
            "style" => {}
            _ => return Err(self.here.unexpected()),
        }
        let Wardley {
            components,
            links,
            notes,
            forces,
            annotations,
            ..
        } = &self.map;
        let others = notes.len() + forces.len() + annotations.len();
        if components.len() + others > MAX_NODES || links.len() > MAX_LINKS {
            return Err(Error::TooLarge);
        }
        Ok(true)
    }

    /// `Some name [0.8, 0.3] more`: the name, the place and the rest. The first number of a
    /// place is how far up it is.
    fn placed(&self, text: &'a str) -> Result<(&'a str, Point, &'a str), Error> {
        let wrong = || {
            self.here
                .error("a place is two numbers from 0 to 1: [0.5, 0.5]")
        };
        let open = find_outside_quotes(text, '[').ok_or_else(wrong)?;
        let close = open + text[open..].find(']').ok_or_else(wrong)?;
        let at = pair(&text[open..=close])
            .and_then(place)
            .ok_or_else(wrong)?;
        Ok((unquoted(text[..open].trim()), at, text[close + 1..].trim()))
    }

    /// `Name [0.5, 0.7] label [-10, 4] (buy) (inertia)`
    fn component(&mut self, text: &'a str, kind: Kind) -> Result<(), Error> {
        let (name, at, mut rest) = self.placed(text)?;
        let index = self.add(name, at, kind)?;
        while !rest.is_empty() {
            let component = &mut self.map.components[index];
            let end = rest
                .find([')', ']'])
                .ok_or_else(|| self.here.unexpected())?
                + 1;
            let (part, after) = rest.split_at(end);
            if let Some(offset) = part.strip_prefix("label") {
                let (x, y) = pair(offset).ok_or_else(|| self.here.unexpected())?;
                let within = |offset: f32| offset.clamp(-1000.0, 1000.0);
                component.offset = Some(Point::new(within(x), within(y)));
            } else {
                match part {
                    "(inertia)" => component.has_inertia = true,
                    "(build)" => component.source = Some(Sourcing::Build),
                    "(buy)" => component.source = Some(Sourcing::Buy),
                    "(outsource)" => component.source = Some(Sourcing::Outsource),
                    "(market)" => component.source = Some(Sourcing::Market),
                    _ => return Err(self.here.error(format!("can't read '{part}'"))),
                }
            }
            rest = after.trim_start();
        }
        Ok(())
    }

    fn add(&mut self, name: &str, at: Point, kind: Kind) -> Result<usize, Error> {
        if name.is_empty() {
            return Err(self.here.error("a name is missing"));
        }
        let index = self.map.components.len();
        self.component_named.insert(name.to_string(), index);
        let label = Label::new(name, NAME_WIDTH);
        self.map.components.push(Component {
            label: if kind == Kind::Anchor {
                label.bold()
            } else {
                label
            },
            at,
            kind,
            offset: None,
            has_inertia: false,
            source: None,
            later: None,
        });
        Ok(index)
    }

    fn known(&self, name: &str) -> Result<usize, Error> {
        let name = unquoted(name.trim());
        let found = self.component_named.get(name).copied();
        found.ok_or_else(|| self.here.error(format!("there is no component '{name}'")))
    }

    fn link(&mut self, from: &str, to: &str, sign: Sign) -> Result<(), Error> {
        let from = self.known(from)?;
        // `Name -.- (0.7, 0.4)` says where it will be, from the left first
        if sign.is_trend {
            let wrong = || self.here.error("a trend goes to a place: (0.7, 0.5)");
            let (x, y) = pair(to).ok_or_else(wrong)?;
            self.map.components[from].later = Some(place((y, x)).ok_or_else(wrong)?);
            return Ok(());
        }
        let (to, note) = to.split_once(';').unwrap_or((to, ""));
        let text = if note.is_empty() {
            sign.text
        } else {
            unquoted(note.trim())
        };
        let link = Link {
            from,
            to: self.known(to)?,
            label: Label::new(text, NAME_WIDTH),
            flows: sign.flows,
            is_flow: sign.is_flow,
        };
        self.map.links.push(link);
        Ok(())
    }

    /// `Genesis / Concept@0.2 -> Custom@0.4`
    fn stages(&mut self, text: &str) -> Result<(), Error> {
        let parts: Vec<&str> = text.split("->").map(str::trim).collect();
        let count = parts.len() as f32;
        let mut stages = Vec::new();
        let mut last = 0.0;
        for (index, part) in parts.into_iter().enumerate() {
            let (name, end) = part.rsplit_once('@').unwrap_or((part, ""));
            let end = match end {
                "" => Some((index as f32 + 1.0) / count),
                end => end.trim().parse().ok().and_then(share),
            };
            let end = end.filter(|&end| end > last);
            let end = end.ok_or_else(|| self.here.error("each stage ends after the one before"))?;
            last = end;
            let lines = name.split('/').map(|line| Label::plain(line.trim()));
            let name = lines.reduce(Label::over).unwrap_or_default();
            stages.push(Stage { name, end });
        }
        self.map.stages = stages;
        Ok(())
    }

    /// `Name {`, and lines of `component "x" [0.3]` up to `}`.
    fn pipeline(&mut self, text: &str) -> Result<(), Error> {
        let name = text
            .strip_suffix('{')
            .ok_or_else(|| self.here.unexpected())?;
        let component = self.known(name)?;
        let y = self.map.components[component].at.y;
        let mut choices = Vec::new();
        loop {
            let line = self
                .line()
                .ok_or_else(|| self.here.error("a pipeline has no '}'"))?;
            if line == "}" {
                break;
            }
            let (word, rest) = first_word(line);
            let choice = rest.split_once('[').filter(|_| word == "component");
            let choice = choice.and_then(|(name, place)| {
                let place = place
                    .split(']')
                    .next()?
                    .trim()
                    .parse()
                    .ok()
                    .and_then(share)?;
                Some((name.trim(), place))
            });
            let (name, x) = choice.ok_or_else(|| self.here.unexpected())?;
            choices.push(self.add(unquoted(name), Point::new(x, y), Kind::Choice)?);
            if choices.len() > MAX_NODES {
                return Err(Error::TooLarge);
            }
        }
        self.map.pipelines.push(Pipeline { component, choices });
        Ok(())
    }

    /// `1,[0.5, 0.4] "Text"`, or `1,[[0.5, 0.4],[0.1, 0.2]] "Text"`
    fn annotation(&mut self, text: &str) -> Result<(), Error> {
        let (number, rest) = text.split_once(',').ok_or_else(|| self.here.unexpected())?;
        let end = rest.rfind(']').ok_or_else(|| self.here.unexpected())? + 1;
        let (places, text) = rest.split_at(end);
        let places: Option<Vec<Point>> = places
            .split(']')
            .map(|part| part.trim_matches(|c: char| c == ',' || c == '[' || c.is_whitespace()))
            .filter(|part| !part.is_empty())
            .map(|part| pair(part).and_then(place))
            .collect();
        let places = places.ok_or_else(|| self.here.unexpected())?;
        self.map.annotations.push(Annotation {
            number: number.trim().to_string(),
            places,
            text: Label::new(unquoted(text.trim()), 260.0),
        });
        Ok(())
    }
}

/// What stands between two names.
struct Sign<'a> {
    text: &'a str,
    flows: (bool, bool),
    is_flow: bool,
    is_trend: bool,
}

/// `A -> B`, `A +> B`, `A +'text'<> B` or `A -.- (0.5, 0.5)`, cut at its sign.
fn split_link(line: &str) -> Option<(&str, &str, Sign<'_>)> {
    // stages are divided by the same sign
    if line.starts_with("evolution ") {
        return None;
    }
    let mut is_quoted = false;
    for (at, c) in line.char_indices() {
        is_quoted ^= c == '"';
        if is_quoted || at == 0 || !matches!(c, '-' | '+') {
            continue;
        }
        let rest = &line[at..];
        let plain = |is_trend| Sign {
            text: "",
            flows: (false, false),
            is_flow: false,
            is_trend,
        };
        for (token, is_trend) in [
            ("->", false),
            ("-->", false),
            ("-.->", false),
            ("-.-", true),
        ] {
            if let Some(to) = rest.strip_prefix(token) {
                return Some((&line[..at], to, plain(is_trend)));
            }
        }
        let Some(mut flow) = rest.strip_prefix('+') else {
            continue;
        };
        let mut text = "";
        if let Some(quoted) = flow.strip_prefix('\'') {
            let Some((inner, after)) = quoted.split_once('\'') else {
                continue;
            };
            (text, flow) = (inner, after);
        }
        for (token, flows) in [
            ("<>", (true, true)),
            (">", (false, true)),
            ("<", (true, false)),
        ] {
            if let Some(to) = flow.strip_prefix(token) {
                return Some((
                    &line[..at],
                    to,
                    Sign {
                        text,
                        flows,
                        is_flow: true,
                        is_trend: false,
                    },
                ));
            }
        }
    }
    None
}

fn find_outside_quotes(text: &str, wanted: char) -> Option<usize> {
    let mut is_quoted = false;
    text.find(|c| {
        is_quoted ^= c == '"';
        c == wanted && !is_quoted
    })
}

/// `[1, 2]`, with or without what is around it.
fn pair(text: &str) -> Option<(f32, f32)> {
    let text = text.trim().trim_matches(['[', ']', '(', ')']);
    let (a, b) = text.split_once(',')?;
    let number = |text: &str| {
        text.trim()
            .parse()
            .ok()
            .filter(|number: &f32| number.is_finite())
    };
    Some((number(a)?, number(b)?))
}

/// A part of a whole, from 0 to 1 or in percent.
fn share(number: f32) -> Option<f32> {
    let number = if number > 1.0 { number / 100.0 } else { number };
    (0.0..=1.0).contains(&number).then_some(number)
}

/// The place that is `up` and `across`.
fn place((up, across): (f32, f32)) -> Option<Point> {
    Some(Point::new(share(across)?, 1.0 - share(up)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_have_dashes_and_spaces_and_links_have_kinds() {
        let text = "wardley\nsize [800, 500]\nanchor end-user [0.9, 0.5]\n\
                    component \"A -> b\" [60, 0.7] label [-5, 3] (buy) (inertia) %% why\n\
                    component Hot Water [0.5, 0.5]\nend-user -> Hot Water; now\n\
                    Hot Water +'x'<> \"A -> b\"\n\"A -> b\" -> end-user\nevolve Hot Water 0.8\nend-user -.- (0.6, 0.9)\n\
                    pipeline Hot Water {\n component \"k\" [0.2]\n}\n\
                    annotation 1,[[0.1, 0.2],[0.3, 0.4]] \"t\"\nevolution A / B@0.3 -> C";
        let map = read(&Source::read(text)).unwrap();
        assert_eq!(map.components.len(), 4);
        let second = &map.components[1];
        assert!(second.has_inertia && second.source == Some(Sourcing::Buy));
        assert!((second.at.y - 0.4).abs() < 0.001 && second.offset == Some(Point::new(-5.0, 3.0)));
        assert_eq!(map.components[0].later.map(|later| later.x), Some(0.6));
        let [plain, flow, back] = &map.links[..] else {
            panic!()
        };
        assert_eq!((plain.from, plain.to, plain.is_flow), (0, 2, false));
        assert_eq!((flow.from, flow.to, flow.flows), (2, 1, (true, true)));
        assert_eq!((back.from, back.to), (1, 0));
        assert_eq!(map.annotations[0].places.len(), 2);
        assert_eq!(map.stages.len(), 2);
        for wrong in [
            "component a",
            "component a [2, 300]",
            "a -> b",
            "component a [0, 0] (x)",
            "component a [0, 0]\npipeline a {",
            "evolution a@0.5 -> b@0.2",
            "hello",
        ] {
            assert!(
                read(&Source::read(&format!("wardley\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
