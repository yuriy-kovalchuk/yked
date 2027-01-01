//! Reading a use case diagram's text.

use super::actor::Look;
use super::{Kind, Thing, json};
use crate::mermaid::Error;
use crate::mermaid::chart::{Builder, Chart, Figure, Frame, Grid, Line, Link, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, settings};
use crate::mermaid::svg::Head;

/// A line keeps its ends at most this many ranks apart.
const MAX_LENGTH: usize = 30;

pub fn read(source: &Source) -> Result<Chart<Box<dyn Figure>>, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        chart: Builder::new(),
        links: Vec::new(),
    };
    reader.chart.grid = Grid::read(&source.config)?;
    loop {
        reader.cursor.take_while(char::is_whitespace);
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
        reader.chart.check()?;
    }
    if reader.chart.innermost().is_some() {
        return Err(reader.cursor.error("a system boundary has no 'end'"));
    }
    for (id, mut link) in reader.links {
        link.style = reader.chart.styles.of(&id);
        reader.chart.link(link);
    }
    reader.chart.check()?;
    Ok(reader.chart.finish())
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    chart: Builder<Thing>,
    /// Each with its name, or a name nothing has.
    links: Vec<(String, Link)>,
}

/// A line as it is written.
struct Written {
    line: Line,
    start: Head,
    end: Head,
    /// Its strokes, when it is a plain one.
    strokes: usize,
}

impl Reader<'_> {
    fn statement(&mut self) -> Result<(), Error> {
        match self
            .cursor
            .keyword(&["actor", "systemBoundary", "note", "json"])
        {
            Some("actor") => {
                let actor = self.declared()?;
                let thing = self.chart.draft(actor);
                if !matches!(thing.kind, Kind::Actor(_)) {
                    thing.kind = Kind::Actor(Look::default());
                }
                self.extras(actor)?;
                return self.ended();
            }
            Some("systemBoundary") => return self.boundary(),
            Some("note") => return self.note(),
            Some(_) => return self.json(),
            None => {}
        }
        let mut ahead = self.cursor.clone();
        if ahead.take_while(|c| c.is_ascii_alphabetic()) == "end"
            && matches!(ahead.peek(), None | Some(' ' | '\t' | '\r' | '\n'))
            && self.chart.leave()
        {
            self.cursor = ahead;
            return self.ended();
        }
        if self.chart.reads_common(&mut self.cursor) {
            return Ok(());
        }
        if self.line_settings() {
            return self.ended();
        }
        let first = self.declared()?;
        self.extras(first)?;
        if matches!(self.cursor.peek(), None | Some('\n')) {
            return Ok(());
        }
        self.relation(first)
    }

    /// Moves past `line@{ animate: true }`, which a picture can't show.
    fn line_settings(&mut self) -> bool {
        let mut ahead = self.cursor.clone();
        let name = ahead.name();
        let is_line = ahead.eat("@{") && self.links.iter().any(|(id, _)| id == name);
        let is_read = is_line && ahead.until_outside_quotes('}').is_some();
        if is_read {
            self.cursor = ahead;
        }
        is_read
    }

    fn ended(&mut self) -> Result<(), Error> {
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }

    /// The name that comes next, and what it says when it is in quotes.
    fn name(&mut self) -> Result<(String, Option<Label>), Error> {
        if let Some(text) = self.cursor.quoted() {
            let is_kept = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let id = text.replace(|c| !is_kept(c), "_");
            return Ok((id, Some(Label::new(text, WRAP_WIDTH))));
        }
        let name = self.cursor.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok((name.to_string(), None))
    }

    /// The thing that is named next, with the text in brackets after its name.
    fn declared(&mut self) -> Result<usize, Error> {
        let (id, quoted) = self.name()?;
        let item = self.chart.item(&id);
        let bracketed = self.bracketed()?;
        let thing = self.chart.draft(item);
        if let (Some((_, true)), Kind::Case) = (&bracketed, &thing.kind) {
            thing.kind = Kind::BoxedCase;
        }
        if let Some(label) = bracketed.map(|(label, _)| label).or(quoted) {
            thing.label = Some(label);
        }
        Ok(item)
    }

    /// `("text")` or `[text]`, and whether the brackets are square.
    fn bracketed(&mut self) -> Result<Option<(Label, bool)>, Error> {
        let here = self.cursor.clone();
        let (close, is_square) = match self.cursor.peek() {
            Some('(') => (")", false),
            Some('[') => ("]", true),
            _ => return Ok(None),
        };
        self.cursor.take(1);
        self.cursor.skip_spaces();
        let text = match self.cursor.quoted() {
            Some(text) => {
                self.cursor.skip_spaces();
                self.cursor.eat(close).then_some(text)
            }
            None => self.cursor.until(close).filter(|text| !text.contains('\n')),
        };
        let text = text.ok_or_else(|| here.error("a bracket is not closed"))?;
        Ok(Some((Label::new(text, WRAP_WIDTH), is_square)))
    }

    /// `@{ business: true } <<Core>>:::hot,warm`
    fn extras(&mut self, item: usize) -> Result<(), Error> {
        let id = self.chart.id(item).to_string();
        loop {
            self.cursor.skip_spaces();
            let here = self.cursor.clone();
            if self.cursor.eat("@{") {
                let text = self.cursor.until_outside_quotes('}');
                let text = text.ok_or_else(|| here.error("'@{' is not closed"))?;
                self.set(item, text);
            } else if self.cursor.eat("<<") {
                let name = self.cursor.until(">>");
                let name = name.ok_or_else(|| here.error("'<<' is not closed"))?;
                self.chart.draft(item).stereotype = name.trim().to_string();
            } else if self.cursor.eat(":::") {
                let classes = self.cursor.take_while(|c| !c.is_whitespace());
                self.chart.styles.give(&id, classes);
            } else {
                return Ok(());
            }
        }
    }

    /// What `@{ ... }` says of a thing. What is about a boundary is put on its group, and what
    /// moves on a page is left out.
    fn set(&mut self, item: usize, text: &str) {
        let id = self.chart.id(item).to_string();
        for (name, value) in settings(text) {
            match (&*name, &*value) {
                ("type", "package") => {
                    if let Some(group) = self.chart.group_named(&id) {
                        self.chart.group(group).frame = Frame::Package;
                    }
                }
                ("type", "rect") => {
                    if let Some(group) = self.chart.group_named(&id) {
                        self.chart.group(group).frame = Frame::Box;
                    }
                }
                ("type", "normal") => self.chart.draft(item).kind = Kind::Actor(Look::Stick),
                ("type", "hollow") => self.chart.draft(item).kind = Kind::Actor(Look::Hollow),
                // icons are in packs from the net, which a picture does not have
                ("type", "awesome") | ("icon", _) => {
                    self.chart.draft(item).kind = Kind::Actor(Look::Solid);
                }
                ("business", value) => self.chart.draft(item).is_business = value == "true",
                _ => {}
            }
        }
    }

    /// `systemBoundary id["Title"]@{ type: package }:::hot`, up to its `end`.
    fn boundary(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        if self.chart.innermost().is_some() {
            return Err(here.error("a system boundary can't be in another"));
        }
        let item = self.declared()?;
        let id = self.chart.id(item).to_string();
        let title = self.chart.draft(item).label.clone();
        self.chart
            .enter(&id, title.unwrap_or_else(|| Label::plain(&id)));
        self.extras(item)?;
        self.ended()
    }

    /// `note for Login "Requires a session"`
    fn note(&mut self) -> Result<(), Error> {
        if self.cursor.keyword(&["for"]).is_none() {
            return Err(self.cursor.unexpected());
        }
        let (id, _) = self.name()?;
        let about = self.chart.item(&id);
        self.cursor.skip_spaces();
        let text = self
            .cursor
            .quoted()
            .ok_or_else(|| self.cursor.unexpected())?;
        let note = self.chart.nameless(Thing {
            kind: Kind::Note,
            label: Some(Label::new(text, WRAP_WIDTH)),
            ..Thing::default()
        });
        let link = Link {
            line: Line::Dotted,
            ..Link::new(Target::Node(note), Target::Node(about))
        };
        self.links.push((String::from("\0"), link));
        self.ended()
    }

    /// `json Name@{ "a": 1 }:::hot`
    fn json(&mut self) -> Result<(), Error> {
        let item = self.declared()?;
        if !self.cursor.eat("@") {
            return Err(self.cursor.unexpected());
        }
        self.chart.draft(item).kind = Kind::Json(json::rows(&mut self.cursor)?);
        self.extras(item)?;
        self.ended()
    }

    /// The rest of `A --> B`, `A name@-- "text" --> B`, `A ..> : include B` after its `A`.
    fn relation(&mut self, first: usize) -> Result<(), Error> {
        let mut id = String::from("\0");
        let mut ahead = self.cursor.clone();
        let name = ahead.name().to_string();
        if !name.is_empty() && ahead.eat("@") {
            self.cursor = ahead;
            id = name;
        }
        let here = self.cursor.clone();
        let mut written = operator(&mut self.cursor).ok_or_else(|| here.unexpected())?;
        let mut label = Label::default();
        if written.line == Line::Dotted {
            self.cursor.skip_spaces();
            if !self.cursor.eat(":") {
                return Err(self.cursor.unexpected());
            }
            self.cursor.skip_spaces();
            let word = self.cursor.keyword(&["include", "extend"]);
            let word = word.ok_or_else(|| self.cursor.unexpected())?;
            label = Label::plain(&format!("«{word}»"));
        } else if written.strokes == 2
            && written.end == Head::None
            && let Some((text, closing)) = text_on_line(&mut self.cursor)
        {
            label = Label::new(text, WRAP_WIDTH);
            written = Written {
                start: written.start,
                ..closing
            };
        }
        self.cursor.skip_spaces();
        let second = self.declared()?;
        self.extras(second)?;
        let link = Link {
            line: written.line,
            start: written.start,
            end: written.end,
            length: written.strokes.saturating_sub(1).clamp(1, MAX_LENGTH),
            label,
            ..Link::new(Target::Node(first), Target::Node(second))
        };
        self.links.push((id, link));
        self.ended()
    }
}

/// `-->`, `<--`, `--`, `--o`, `x--`, `--|>` or `..>`.
fn operator(cursor: &mut Cursor) -> Option<Written> {
    let mut ahead = cursor.clone();
    if ahead.eat("..>") {
        *cursor = ahead;
        return Some(Written {
            line: Line::Dotted,
            start: Head::None,
            end: Head::Open,
            strokes: 2,
        });
    }
    let start = [("<", Head::Arrow), ("o", Head::Circle), ("x", Head::Cross)]
        .into_iter()
        .find(|(sign, _)| ahead.eat(sign));
    let strokes = ahead.take_while(|c| c == '-').len();
    if strokes < 2 {
        return None;
    }
    // a letter that more of a word follows is no sign
    let is_sign = |rest: &str| !rest[1..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
    let end = match ahead.peek() {
        Some('>') => Head::Arrow,
        Some('|') if ahead.rest().starts_with("|>") => Head::Triangle,
        Some('o') if is_sign(ahead.rest()) => Head::Circle,
        Some('x') if is_sign(ahead.rest()) => Head::Cross,
        _ => Head::None,
    };
    ahead.take(match end {
        Head::None => 0,
        Head::Triangle => 2,
        _ => 1,
    });
    *cursor = ahead;
    Some(Written {
        line: Line::Solid,
        start: start.map_or(Head::None, |(_, head)| head),
        end,
        strokes,
    })
}

/// The text of `-- text -->` and what closes it, after its first strokes; `None` when those are
/// all of the line.
fn text_on_line<'a>(cursor: &mut Cursor<'a>) -> Option<(&'a str, Written)> {
    let mut ahead = cursor.clone();
    ahead.skip_spaces();
    let quoted = ahead.quoted();
    let line = ahead.rest().split('\n').next().unwrap_or_default();
    // without quotes the first strokes after a space close it
    let strokes = line.match_indices("--").map(|(at, _)| at);
    for at in strokes.filter(|&at| quoted.is_some() || at > 0) {
        let before = &line[..at];
        let is_apart = before.is_empty() || before.ends_with([' ', '\t']);
        if !is_apart || (quoted.is_some() && !before.trim().is_empty()) {
            continue;
        }
        let mut end = ahead.clone();
        end.take(at);
        if let Some(written) = operator(&mut end) {
            *cursor = end;
            return Some((quoted.unwrap_or(before.trim()), written));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Link {
        let source = Source::read(&format!("usecase\n{text}"));
        let mut chart = read(&source).unwrap();
        assert_eq!(chart.links.len(), 1, "{text}");
        chart.links.remove(0)
    }

    #[test]
    fn lines_are_read() {
        for (text, start, end, length) in [
            ("a --> b", Head::None, Head::Arrow, 1),
            ("a ----> b", Head::None, Head::Arrow, 3),
            ("a <-- b", Head::Arrow, Head::None, 1),
            ("a -- b", Head::None, Head::None, 1),
            ("a --o b", Head::None, Head::Circle, 1),
            ("a x-- b", Head::Cross, Head::None, 1),
            ("a -- other", Head::None, Head::None, 1),
            ("a --|> b", Head::None, Head::Triangle, 1),
            ("a ..> : include b", Head::None, Head::Open, 1),
            ("a e@-- \"x -- y\" ---> b", Head::None, Head::Arrow, 2),
            ("a -- files R&D report --> b", Head::None, Head::Arrow, 1),
        ] {
            let link = link(text);
            assert_eq!(
                (link.start, link.end, link.length),
                (start, end, length),
                "{text}"
            );
        }
        let words = link("a -- files R&D report --> b").label;
        assert_eq!(words, Label::plain("files R&D report"));
    }

    #[test]
    fn a_boundary_takes_in_what_it_declares() {
        let text = "usecase\nsystemBoundary \"Pay it\"\nactor A(\"`x\ny`\")@{ type: hollow }\nB[b (c)]\n\
                    end\nPay_it@{ type: package }\nA --> B\nnote for B \"n\"\nend_it l@--> B\nl@{ animate: true }";
        let chart = read(&Source::read(text)).unwrap();
        assert_eq!(chart.groups.len(), 1);
        assert_eq!(chart.groups[0].frame, Frame::Package);
        let groups: Vec<_> = chart.nodes.iter().map(|node| node.group()).collect();
        assert_eq!(groups, [Some(0), Some(0), None, None]);
        for wrong in [
            "a b",
            "a ..> b",
            "a --> b c",
            "systemBoundary x",
            "json x@{1}",
            "note a",
        ] {
            assert!(
                read(&Source::read(&format!("usecase\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
