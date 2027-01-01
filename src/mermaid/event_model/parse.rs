//! Reading an event model's text.

use std::collections::HashMap;
use std::rc::Rc;

use super::{EventModel, Frame, Kind, Lane};
use crate::mermaid::Error;
use crate::mermaid::chart::{MAX_LINKS, MAX_NODES};
use crate::mermaid::label::Label;
use crate::mermaid::source::{Cursor, Source, unquoted};

const WIDTH: f32 = 260.0;

const KINDS: [(&str, Kind); 9] = [
    ("ui", Kind::Screen),
    ("pcr", Kind::Processor),
    ("processor", Kind::Processor),
    ("cmd", Kind::Command),
    ("command", Kind::Command),
    ("rmo", Kind::ReadModel),
    ("readmodel", Kind::ReadModel),
    ("evt", Kind::Event),
    ("event", Kind::Event),
];

pub fn read(source: &Source) -> Result<EventModel, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        title: None,
        steps: Vec::new(),
        step_numbered: HashMap::new(),
        blocks: HashMap::new(),
    };
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            return reader.finish();
        }
        reader.statement()?;
        if reader.steps.len() > MAX_NODES {
            return Err(Error::TooLarge);
        }
    }
}

/// A frame as it is written.
struct Step<'a> {
    kind: Kind,
    namespace: &'a str,
    name: &'a str,
    data: Data<'a>,
    /// Whether it comes from nothing unless that is said.
    is_reset: bool,
    sources: Vec<(&'a str, Cursor<'a>)>,
}

enum Data<'a> {
    None,
    Inline(&'a str),
    /// The name of a block.
    Block(&'a str, Cursor<'a>),
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    title: Option<String>,
    steps: Vec<Step<'a>>,
    step_numbered: HashMap<&'a str, usize>,
    blocks: HashMap<&'a str, &'a str>,
}

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.skips_description() {
            return Ok(());
        }
        let here = self.cursor.clone();
        let words = ["title", "tf", "timeframe", "rf", "resetframe", "data"];
        match self.cursor.keyword(&words) {
            Some("title") => self.title = Some(unquoted(self.cursor.line()).to_string()),
            Some("data") => {
                let name = self.name()?;
                let data = self.data()?.ok_or_else(|| self.cursor.unexpected())?;
                self.blocks.insert(name, data);
            }
            Some(word) => self.step(matches!(word, "rf" | "resetframe"))?,
            None => return Err(here.unexpected()),
        }
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }

    fn name(&mut self) -> Result<&'a str, Error> {
        let name = self.cursor.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok(name)
    }

    /// `01 evt Cart.ItemAdded { a: b } ->> 02`
    fn step(&mut self, is_reset: bool) -> Result<(), Error> {
        let here = self.cursor.clone();
        let number = self.name()?;
        self.cursor.skip_spaces();
        let word = self.name()?;
        let kind = KINDS.iter().find(|(other, _)| *other == word);
        let (_, kind) = kind.ok_or_else(|| here.error(format!("there is no kind '{word}'")))?;
        self.cursor.skip_spaces();
        let name = match self.cursor.quoted() {
            Some(name) => name,
            None => self.name()?,
        };
        let (namespace, name) = name.split_once('.').unwrap_or(("", name));
        let mut step = Step {
            kind: *kind,
            namespace,
            name,
            data: Data::None,
            is_reset,
            sources: Vec::new(),
        };
        loop {
            self.cursor.skip_spaces();
            let here = self.cursor.clone();
            if self.cursor.eat("->>") {
                self.cursor.skip_spaces();
                let here = self.cursor.clone();
                step.sources.push((self.name()?, here));
                if step.sources.len() > MAX_LINKS {
                    return Err(Error::TooLarge);
                }
            } else if self.cursor.eat("[[") {
                let name = self.cursor.until("]]");
                let name = name.ok_or_else(|| here.error("'[[' is not closed"))?;
                step.data = Data::Block(name.trim(), here);
            } else if let Some(data) = self.data()? {
                step.data = Data::Inline(data);
            } else {
                break;
            }
        }
        if self
            .step_numbered
            .insert(number, self.steps.len())
            .is_some()
        {
            return Err(here.error(format!("there is already a frame {number}")));
        }
        self.steps.push(step);
        Ok(())
    }

    /// `{ ... }`, over any number of lines, with the type of what it is before it.
    fn data(&mut self) -> Result<Option<&'a str>, Error> {
        self.cursor.skip_spaces();
        let here = self.cursor.clone();
        if self.cursor.eat("`") {
            self.cursor.until("`");
            self.cursor.skip_spaces();
        }
        if !self.cursor.eat("{") {
            self.cursor = here;
            return Ok(None);
        }
        let end = closing(self.cursor.rest());
        let end = end.ok_or_else(|| here.error("'{' is not closed"))?;
        let text = self.cursor.take(end);
        self.cursor.eat("}");
        Ok(Some(text))
    }

    fn finish(self) -> Result<EventModel, Error> {
        let mut lanes: Vec<Lane> = Vec::new();
        for step in &self.steps {
            let lane = lane_of(step);
            if !lanes.contains(&lane) {
                lanes.push(lane);
            }
        }
        // those of one row stay in the order of the text
        lanes.sort_by_key(|lane| lane.row);
        let (mut frames, mut links) = (Vec::new(), Vec::new());
        let mut texts = HashMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            let data = match &step.data {
                Data::None => Rc::default(),
                Data::Inline(data) => Rc::new(lines(data)),
                Data::Block(name, here) => {
                    let block = self.blocks.get(name);
                    let block =
                        block.ok_or_else(|| here.error(format!("there is no data '{name}'")))?;
                    // many frames can have the same one
                    let data = texts.entry(name).or_insert_with(|| Rc::new(lines(block)));
                    data.clone()
                }
            };
            for (number, here) in &step.sources {
                let source = self.step_numbered.get(number);
                let source =
                    source.ok_or_else(|| here.error(format!("there is no frame {number}")))?;
                links.push((*source, index));
            }
            if !step.is_reset && step.sources.is_empty() {
                links.extend(self.source_of(index).map(|source| (source, index)));
            }
            let lane = lane_of(step);
            frames.push(Frame {
                kind: step.kind,
                name: Label::new(step.name, WIDTH).bold(),
                data,
                lane: lanes
                    .iter()
                    .position(|other| *other == lane)
                    .unwrap_or_default(),
            });
        }
        if links.len() > MAX_LINKS {
            return Err(Error::TooLarge);
        }
        Ok(EventModel {
            title: self.title,
            frames,
            lanes,
            links,
        })
    }

    /// What a frame comes from when that is not said: the one before it. Several of a kind in a
    /// row come from the same one.
    fn source_of(&self, index: usize) -> Option<usize> {
        let kind = self.steps[index].kind;
        for before in (0..index).rev() {
            if self.steps[before].kind != kind {
                return Some(before);
            }
            if self.steps[before].is_reset {
                return None;
            }
        }
        None
    }
}

/// Where the `}` is that closes what is open before `text`. Those in quotes are text.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 1;
    let mut chars = text.char_indices();
    let mut before = ' ';
    while let Some((at, c)) = chars.next() {
        // as in 5"
        let is_inch = c == '"' && before.is_ascii_digit();
        before = c;
        match c {
            _ if is_inch => {}
            '{' => depth += 1,
            '}' if depth == 1 => return Some(at),
            '}' => depth -= 1,
            '"' => {
                // a quote alone on its line is a char as others are
                let mut ahead = chars.clone();
                while let Some((_, c)) = ahead.next().filter(|&(_, c)| c != '\n') {
                    match c {
                        '\\' => drop(ahead.next()),
                        '"' => {
                            chars = ahead;
                            break;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn lane_of(step: &Step) -> Lane {
    Lane {
        row: step.kind.row(),
        namespace: step.namespace.to_string(),
    }
}

/// The lines of an example as they are, without the indentation they share.
fn lines(data: &str) -> Label {
    let lines = data.lines().filter(|line| !line.trim().is_empty());
    let indent = |line: &str| line.len() - line.trim_start().len();
    let least = lines.clone().map(indent).min().unwrap_or(0);
    let labels = lines.map(|line| {
        let deeper = "\u{a0}".repeat((indent(line) - least).min(40));
        Label::plain(&format!("{deeper}{}", line.trim())).shortened(WIDTH)
    });
    labels.reduce(Label::over).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_from_the_one_before_unless_they_say_so() {
        let text = "eventmodeling\ntf 01 ui A\ntf 02 cmd B { x: 1 }\ntf 03 evt C [[D]]\ntf 04 evt Shop.E\n\
                    rf 05 evt F\ntf 06 rmo G ->> 03 ->> 05\ndata D {\n  a: {\n    b: 1\n  }\n}";
        let model = read(&Source::read(text)).unwrap();
        assert_eq!(model.links, [(0, 1), (1, 2), (1, 3), (2, 5), (4, 5)]);
        let lanes: Vec<_> = model
            .lanes
            .iter()
            .map(|lane| (lane.row, &*lane.namespace))
            .collect();
        let events = super::super::Row::Events;
        assert_eq!(lanes[2..], [(events, ""), (events, "Shop")]);
        assert_eq!(model.frames[2].data.lines.len(), 3);
        for wrong in [
            "tf 01 x A",
            "tf 01 ui A\ntf 01 ui B",
            "tf 01 ui A ->> 9",
            "tf 01 ui A [[x]]",
            "x",
        ] {
            let text = format!("eventmodeling\n{wrong}");
            assert!(read(&Source::read(&text)).is_err(), "{wrong}");
        }
    }
}
