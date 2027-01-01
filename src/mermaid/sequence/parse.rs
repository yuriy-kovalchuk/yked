//! Reading a sequence diagram's text, a statement a line.

use super::figure::Figure;
use super::{Arrow, Block, Event, Group, Message, Participant, Place, Sequence, Tip};
use crate::mermaid::Error;
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, settings};
use crate::mermaid::svg::{Style, is_named_color};

pub const MAX_EVENTS: usize = 2000;
/// Blocks in blocks; more is a mistake, not a diagram.
pub const MAX_DEPTH: usize = 40;

/// Messages are only broken when they are very long.
pub const MESSAGE_WIDTH: f32 = 480.0;

const fn arrow(is_dotted: bool, start: Tip, end: Tip) -> Arrow {
    Arrow {
        is_dotted,
        start,
        end,
    }
}

/// Every arrow there is; of those that start alike the longer first.
const ARROWS: [(&str, Arrow); 26] = [
    ("<<-->>", arrow(true, Tip::Arrow, Tip::Arrow)),
    ("<<->>", arrow(false, Tip::Arrow, Tip::Arrow)),
    ("-->>", arrow(true, Tip::None, Tip::Arrow)),
    ("->>", arrow(false, Tip::None, Tip::Arrow)),
    ("-->", arrow(true, Tip::None, Tip::None)),
    ("->", arrow(false, Tip::None, Tip::None)),
    ("--x", arrow(true, Tip::None, Tip::Cross)),
    ("-x", arrow(false, Tip::None, Tip::Cross)),
    ("--)", arrow(true, Tip::None, Tip::Open)),
    ("-)", arrow(false, Tip::None, Tip::Open)),
    ("--|\\", arrow(true, Tip::None, Tip::TopHalf)),
    ("-|\\", arrow(false, Tip::None, Tip::TopHalf)),
    ("--|/", arrow(true, Tip::None, Tip::BottomHalf)),
    ("-|/", arrow(false, Tip::None, Tip::BottomHalf)),
    ("/|--", arrow(true, Tip::TopHalf, Tip::None)),
    ("/|-", arrow(false, Tip::TopHalf, Tip::None)),
    ("\\|--", arrow(true, Tip::BottomHalf, Tip::None)),
    ("\\|-", arrow(false, Tip::BottomHalf, Tip::None)),
    ("--\\\\", arrow(true, Tip::None, Tip::TopStick)),
    ("-\\\\", arrow(false, Tip::None, Tip::TopStick)),
    ("--//", arrow(true, Tip::None, Tip::BottomStick)),
    ("-//", arrow(false, Tip::None, Tip::BottomStick)),
    ("//--", arrow(true, Tip::TopStick, Tip::None)),
    ("//-", arrow(false, Tip::TopStick, Tip::None)),
    ("\\\\--", arrow(true, Tip::BottomStick, Tip::None)),
    ("\\\\-", arrow(false, Tip::BottomStick, Tip::None)),
];

/// The blocks, and the word that starts another section of each.
const BLOCKS: [(&str, &str); 7] = [
    ("loop", ""),
    ("alt", "else"),
    ("opt", ""),
    ("par", "and"),
    ("par_over", "and"),
    ("critical", "option"),
    ("break", ""),
];

pub fn read(source: &Source) -> Result<Sequence, Error> {
    let mut parser = Parser {
        cursor: source.cursor(),
        diagram: Sequence::default(),
        count: 0,
        depth: 0,
    };
    let (events, closed_by) = parser.events("")?;
    if closed_by != Closed::AtTheEnd {
        return Err(parser.cursor.error("'end' without a block"));
    }
    parser.diagram.events = events;
    parser.diagram.has_no_feet = !source.config.is("sequence.mirrorActors", true);
    Ok(parser.diagram)
}

/// What ended a run of events.
#[derive(Debug, PartialEq)]
enum Closed {
    /// The word for another section, with the section's text.
    BySection(String),
    ByEnd,
    AtTheEnd,
}

struct Parser<'a> {
    cursor: Cursor<'a>,
    diagram: Sequence,
    count: usize,
    depth: usize,
}

impl Parser<'_> {
    /// The events up to an `end`, or up to `section`, the word that starts another section.
    fn events(&mut self, section: &str) -> Result<(Vec<Event>, Closed), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        let mut events = Vec::new();
        let closed = loop {
            self.cursor.skip_to_statement();
            if self.cursor.is_done() {
                break Closed::AtTheEnd;
            }
            let line = self.cursor.statement();
            let (word, rest) = first_word(line);
            if word == "end" && rest.is_empty() {
                break Closed::ByEnd;
            }
            if !section.is_empty() && word == section {
                break Closed::BySection(rest.to_string());
            }
            self.statement(line, &mut events)?;
            self.count += 1;
            if self.count > MAX_EVENTS {
                return Err(Error::TooLarge);
            }
        };
        self.depth -= 1;
        Ok((events, closed))
    }

    fn statement(&mut self, line: &str, events: &mut Vec<Event>) -> Result<(), Error> {
        let (word, rest) = first_word(line);
        // a participant may be called as a keyword is: `title ->> note: hi`
        if ARROWS.iter().any(|(token, _)| rest.starts_with(token)) {
            return self.message(line, events);
        }
        match word.to_ascii_lowercase().as_str() {
            "participant" | "actor" => drop(self.participant(word, rest)),
            "create" => {
                let (word, rest) = first_word(rest);
                let index = match word {
                    "participant" | "actor" => self.participant(word, rest),
                    _ => self.participant("participant", line["create".len()..].trim()),
                };
                self.diagram.participants[index].is_created = true;
            }
            "destroy" => events.push(Event::Destroy(self.named(rest))),
            "activate" => events.push(Event::Activate(self.named(rest))),
            "deactivate" => events.push(Event::Deactivate(self.named(rest))),
            "box" => self.group(rest)?,
            "note" => events.push(self.note(rest)?),
            "autonumber" => events.push(Event::Number(numbers(rest))),
            "rect" => {
                let (inner, closed) = self.events("")?;
                self.expect_end(&closed, "rect")?;
                events.push(Event::Tinted {
                    color: plain_color(rest).unwrap_or_else(|| "none".to_string()),
                    events: inner,
                });
            }
            "title" | "title:" => {
                let title = rest.trim_start_matches(':').trim();
                self.diagram.title = Some(title.to_string());
            }
            "link" | "links" | "properties" | "details" | "acctitle" | "acctitle:" => {}
            "accdescr" | "accdescr:" => {
                if rest.starts_with('{') && !rest.contains('}') {
                    self.cursor.until("}");
                }
            }
            word => {
                let Some(&(kind, section)) = BLOCKS.iter().find(|(kind, _)| *kind == word) else {
                    return self.message(line, events);
                };
                events.push(Event::Block(self.block(kind, section, rest)?));
            }
        }
        Ok(())
    }

    fn expect_end(&self, closed: &Closed, kind: &str) -> Result<(), Error> {
        if *closed == Closed::ByEnd {
            return Ok(());
        }
        Err(self.cursor.error(format!("'{kind}' has no 'end'")))
    }

    fn block(&mut self, kind: &'static str, section: &str, text: &str) -> Result<Block, Error> {
        let mut sections = Vec::new();
        let mut text = text.to_string();
        loop {
            let (events, closed) = self.events(section)?;
            sections.push((Label::new(&text, MESSAGE_WIDTH), events));
            match closed {
                Closed::BySection(next) => text = next,
                closed => {
                    self.expect_end(&closed, kind)?;
                    let kind = if kind == "par_over" { "par" } else { kind };
                    return Ok(Block { kind, sections });
                }
            }
        }
    }

    /// `box Aqua Some name`, up to its `end`.
    fn group(&mut self, text: &str) -> Result<(), Error> {
        let (color, title) = split_color(text);
        let index = self.diagram.boxes.len();
        self.diagram.boxes.push(Group {
            title: Label::new(title, WRAP_WIDTH),
            color: color.and_then(plain_color),
            members: Vec::new(),
        });
        let (_, closed) = {
            let before = self.diagram.participants.len();
            let read = self.events("")?;
            let members = before..self.diagram.participants.len();
            self.diagram.boxes[index].members = members.collect();
            read
        };
        self.expect_end(&closed, "box")
    }

    /// `A@{ "type": "database" } as Some name`
    fn participant(&mut self, word: &str, text: &str) -> usize {
        let (name, alias) = match text.split_once(" as ") {
            Some((name, alias)) => (name.trim(), Some(alias.trim().to_string())),
            None => (text, None),
        };
        let (id, options) = name.split_once("@{").unwrap_or((name, ""));
        let index = self.named(id.trim());
        let mut alias = alias;
        let mut figure = match word {
            "actor" => Figure::Person,
            _ => Figure::Box,
        };
        for (name, value) in settings(options.trim_end().trim_end_matches('}')) {
            match name.as_str() {
                "type" => figure = Figure::named(&value).unwrap_or(figure),
                "alias" => alias = alias.or(Some(value)),
                _ => {}
            }
        }
        let participant = &mut self.diagram.participants[index];
        participant.figure = figure;
        if let Some(alias) = alias {
            participant.label = Label::new(&alias, WRAP_WIDTH);
        }
        index
    }

    /// The participant called `id`, who comes in here if it is the first time.
    fn named(&mut self, id: &str) -> usize {
        let id = id.trim();
        let participants = &mut self.diagram.participants;
        if let Some(index) = participants.iter().position(|p| p.id == id) {
            return index;
        }
        participants.push(Participant {
            id: id.to_string(),
            label: Label::new(id, WRAP_WIDTH),
            figure: Figure::Box,
            is_created: false,
        });
        participants.len() - 1
    }

    /// `right of A: text`, `over A,B: text`
    fn note(&mut self, text: &str) -> Result<Event, Error> {
        let (place, text) = text.split_once(':').unwrap_or((text, ""));
        let lower = place.to_ascii_lowercase();
        let after = |words: &str| {
            lower
                .starts_with(words)
                .then(|| place[words.len()..].trim())
        };
        let place = if let Some(name) = after("right of ") {
            Place::RightOf(self.named(name))
        } else if let Some(name) = after("left of ") {
            Place::LeftOf(self.named(name))
        } else if let Some(names) = after("over ") {
            let (first, last) = names.split_once(',').unwrap_or((names, names));
            let (a, b) = (self.named(first), self.named(last));
            Place::Over(a.min(b), a.max(b))
        } else {
            let message = "a note is 'left of', 'right of' or 'over' somebody";
            return Err(self.cursor.error(message));
        };
        let text = Label::new(unwrapped(text), WRAP_WIDTH);
        Ok(Event::Note { place, text })
    }

    /// `A->>+B: text`
    fn message(&mut self, line: &str, events: &mut Vec<Event>) -> Result<(), Error> {
        let Some((at, token, arrow)) = find_arrow(line) else {
            let short: String = line.chars().take(30).collect();
            return Err(self.cursor.error(format!("can't read '{short}'")));
        };
        let from = line[..at].trim();
        let (to, text) = line[at + token.len()..]
            .split_once(':')
            .unwrap_or((&line[at + token.len()..], ""));
        let to = to.trim();
        let (starts, ends) = (to.starts_with('+'), to.starts_with('-'));
        let to = to.trim_start_matches(['+', '-']).trim();
        let dots = (from.ends_with("()"), to.starts_with("()"));
        let from = self.named(from.trim_end_matches("()"));
        let to = to.trim_start_matches("()").trim();
        if to.is_empty() {
            return Err(self.cursor.error("the message goes to nobody"));
        }
        let to = self.named(to);
        events.push(Event::Message(Message {
            from,
            to,
            text: Label::new(unwrapped(text), MESSAGE_WIDTH),
            arrow,
            dots,
        }));
        if starts {
            events.push(Event::Activate(to));
        }
        if ends {
            events.push(Event::Deactivate(from));
        }
        Ok(())
    }
}

/// A text without the `wrap:` before it: yked breaks long texts anyway.
fn unwrapped(text: &str) -> &str {
    let text = text.trim_start();
    let rest = text.strip_prefix("wrap:");
    rest.or_else(|| text.strip_prefix("nowrap:"))
        .unwrap_or(text)
}

fn first_word(line: &str) -> (&str, &str) {
    let end = line.find(char::is_whitespace).unwrap_or(line.len());
    (&line[..end], line[end..].trim())
}

/// The first arrow of a message: where it is, and which.
fn find_arrow(line: &str) -> Option<(usize, &'static str, Arrow)> {
    let names = line.split(':').next().unwrap_or(line);
    names.char_indices().skip(1).find_map(|(at, _)| {
        let found = ARROWS
            .iter()
            .find(|(token, _)| names[at..].starts_with(token));
        found.map(|&(token, arrow)| (at, token, arrow))
    })
}

/// `autonumber 10 0.25`, `autonumber off`: the first number and the step, in hundredths.
fn numbers(text: &str) -> Option<(i64, i64)> {
    if text == "off" {
        return None;
    }
    let mut numbers = text.split_whitespace().map_while(|word| {
        let number: f64 = word.parse().ok()?;
        number.is_finite().then(|| (number * 100.0).round() as i64)
    });
    let first = numbers.next().unwrap_or(100);
    Some((first, numbers.next().unwrap_or(100)))
}

fn plain_color(text: &str) -> Option<String> {
    Style::read(&format!("fill:{text}")).fill
}

/// A box's colour, if its text starts with one, and its title.
fn split_color(text: &str) -> (Option<&str>, &str) {
    if text.starts_with("rgb") || text.starts_with("hsl") {
        let end = text.find(')').map_or(text.len(), |at| at + 1);
        return (Some(&text[..end]), text[end..].trim());
    }
    let (word, rest) = first_word(text);
    if word.starts_with('#') || is_named_color(word) {
        return (Some(word), rest);
    }
    (None, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagram(text: &str) -> Sequence {
        read(&Source::read(&format!("sequenceDiagram\n{text}"))).unwrap()
    }

    fn mistake(text: &str) -> (usize, String) {
        match read(&Source::read(&format!("sequenceDiagram\n{text}"))) {
            Err(Error::Invalid { line, message }) => (line, message),
            other => panic!("expected a mistake, got {other:?}"),
        }
    }

    fn words(label: &Label) -> String {
        label
            .lines
            .iter()
            .flatten()
            .map(|run| run.text.as_str())
            .collect()
    }

    #[test]
    fn every_arrow_is_read_as_itself() {
        for (token, arrow) in ARROWS {
            let diagram = diagram(&format!("Ann{token}Bob: hi: you"));
            let Event::Message(message) = &diagram.events[0] else {
                panic!("{token} is no message")
            };
            assert_eq!(message.arrow, arrow, "{token}");
            assert_eq!(words(&message.text), "hi: you", "{token}");
            let names: Vec<&str> = diagram.participants.iter().map(|p| p.id.as_str()).collect();
            assert_eq!(names, ["Ann", "Bob"], "{token}");
        }
    }

    #[test]
    fn participants_have_names_and_figures() {
        let text = "participant A as Ann Lee\nactor B\n\
                    participant C@{ \"type\": \"database\", \"alias\": \"Store\" }\nA->>D: x";
        let diagram = diagram(text);
        let read = diagram
            .participants
            .iter()
            .map(|p| (words(&p.label), p.figure));
        let expected = [
            ("Ann Lee".to_string(), Figure::Box),
            ("B".to_string(), Figure::Person),
            ("Store".to_string(), Figure::Database),
            ("D".to_string(), Figure::Box),
        ];
        assert!(read.eq(expected));
    }

    #[test]
    fn a_plus_and_a_minus_start_and_end_an_activation() {
        let diagram = diagram("A->>+B: x\nB-->>-A: y");
        let kinds: Vec<Option<usize>> = diagram
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Activate(who) | Event::Deactivate(who) => Some(Some(*who)),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, [Some(1), Some(1)]);
    }

    #[test]
    fn blocks_hold_sections_and_other_blocks() {
        let text = "alt good\nA->>B: x\nelse bad\nloop often\nA->>B: y\nend\nend\nA->>B: z";
        let diagram = diagram(text);
        assert_eq!(diagram.events.len(), 2);
        let Event::Block(block) = &diagram.events[0] else {
            panic!("expected a block")
        };
        assert_eq!(block.kind, "alt");
        let labels: Vec<String> = block
            .sections
            .iter()
            .map(|(label, _)| words(label))
            .collect();
        assert_eq!(labels, ["good", "bad"]);
        assert!(matches!(&block.sections[1].1[0], Event::Block(inner) if inner.kind == "loop"));
    }

    #[test]
    fn a_box_holds_the_participants_named_in_it() {
        let diagram = diagram("box Aqua Us two\nparticipant A\nparticipant B\nend\nA->>C: x");
        assert_eq!(diagram.boxes[0].members, [0, 1]);
        assert_eq!(diagram.boxes[0].color.as_deref(), Some("Aqua"));
        assert_eq!(words(&diagram.boxes[0].title), "Us two");
    }

    #[test]
    fn mistakes_are_named_with_their_line() {
        assert_eq!(
            mistake("A->>B: x\nwhat is this"),
            (3, "can't read 'what is this'".into())
        );
        assert_eq!(mistake("loop x\nA->>B: y").1, "'loop' has no 'end'");
        assert_eq!(mistake("A->>B: y\nend").1, "'end' without a block");
        assert_eq!(mistake("A->>: y").1, "the message goes to nobody");
        let deep = "loop x\n".repeat(100);
        let read = read(&Source::read(&format!("sequenceDiagram\n{deep}")));
        assert_eq!(read.unwrap_err(), Error::TooLarge);
    }
}
