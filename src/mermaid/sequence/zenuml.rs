//! Reading ZenUML: a sequence diagram written as calls, `A.method() { B.other() }`.

use super::figure::Figure;
use super::parse::{MAX_DEPTH, MAX_EVENTS, MESSAGE_WIDTH};
use super::{Arrow, Block, Event, Group, Message, Participant, Place, Sequence, Tip};
use crate::mermaid::Error;
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, unquoted};

const CALL: Arrow = arrow(false, Tip::Arrow);
const ASYNC: Arrow = arrow(false, Tip::Open);
const REPLY: Arrow = arrow(true, Tip::Open);

const fn arrow(is_dotted: bool, end: Tip) -> Arrow {
    Arrow {
        is_dotted,
        start: Tip::None,
        end,
    }
}

/// How many a group can bring in, with those there are.
const MAX_PARTICIPANTS: usize = 600;
/// Who calls when nobody is named.
const STARTER: &str = "\0starter";

pub fn read(source: &Source) -> Result<Sequence, Error> {
    let first = Reader::new(source).read()?;
    if !first.calls_from_outside {
        return Ok(first.diagram);
    }
    // whoever starts it stands before all others
    let mut reader = Reader::new(source);
    let starter = reader.named(STARTER);
    reader.diagram.participants[starter].figure = Figure::Person;
    reader.diagram.participants[starter].label = Label::default();
    Ok(reader.read()?.diagram)
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    diagram: Sequence,
    /// Those whose methods the text is in, the innermost last.
    /// Each after who called it.
    callers: Vec<(usize, usize)>,
    /// Whether somebody who is not named calls.
    calls_from_outside: bool,
    /// The comment over what comes next.
    comment: Vec<&'a str>,
    /// Whether the next message is an answer.
    is_reply: bool,
    count: usize,
    depth: usize,
}

impl<'a> Reader<'a> {
    fn new(source: &'a Source) -> Self {
        Self {
            cursor: source.cursor(),
            diagram: Sequence::default(),
            callers: Vec::new(),
            calls_from_outside: false,
            comment: Vec::new(),
            is_reply: false,
            count: 0,
            depth: 0,
        }
    }

    fn read(mut self) -> Result<Self, Error> {
        self.diagram.events = self.events()?;
        if !self.cursor.is_done() {
            return Err(self.cursor.error("'}' without a '{'"));
        }
        Ok(self)
    }

    /// What happens up to a `}` or the end.
    fn events(&mut self) -> Result<Vec<Event>, Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        let mut events = Vec::new();
        loop {
            self.cursor.skip_to_statement();
            if self.cursor.is_done() || self.cursor.peek() == Some('}') {
                break;
            }
            self.statement(&mut events)?;
            self.count += 1;
            if self.count > MAX_EVENTS {
                return Err(Error::TooLarge);
            }
        }
        self.depth -= 1;
        Ok(events)
    }

    /// `{ ... }`, when it comes next.
    fn body(&mut self) -> Result<Option<Vec<Event>>, Error> {
        let mut ahead = self.cursor.clone();
        ahead.take_while(char::is_whitespace);
        let here = ahead.clone();
        if !ahead.eat("{") {
            return Ok(None);
        }
        self.cursor = ahead;
        let events = self.events()?;
        if !self.cursor.eat("}") {
            return Err(here.error("'{' is not closed"));
        }
        Ok(Some(events))
    }

    fn named(&mut self, id: &str) -> usize {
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

    /// Whose turn it is to call.
    fn caller(&mut self) -> usize {
        match self.callers.last() {
            Some(&(_, caller)) => caller,
            None => {
                self.calls_from_outside = true;
                self.named(STARTER)
            }
        }
    }

    fn statement(&mut self, events: &mut Vec<Event>) -> Result<(), Error> {
        if self.cursor.eat("//") {
            self.comment.push(self.cursor.line());
            return Ok(());
        }
        if self.cursor.eat("@") {
            self.annotation();
            return Ok(());
        }
        let word = self.cursor.clone().take_while(|c| c.is_ascii_alphabetic());
        let mut after = self.cursor.clone();
        after.take(word.len());
        let is_word = !after
            .peek()
            .is_some_and(|c| c.is_alphanumeric() || "_.".contains(c));
        after.skip_spaces();
        // all of these can also be the name of somebody
        let is_called = after.rest().starts_with("->") || after.peek() == Some('=');
        if is_word && !is_called {
            match word {
                "title" => {
                    self.cursor = after;
                    self.diagram.title = Some(self.cursor.line().to_string());
                    return Ok(());
                }
                "group" => {
                    self.cursor = after;
                    return self.group();
                }
                "return" => {
                    self.cursor = after;
                    let text = self.cursor.line().trim_end_matches(';');
                    self.answer(text, events);
                    return Ok(());
                }
                "new" => {
                    self.cursor = after;
                    return self.create("", events);
                }
                _ => {}
            }
            if let Some(kind) = kind_of(word) {
                self.cursor = after;
                return self.fragment(kind, events);
            }
        }
        self.message(events)
    }

    /// `@Database Bob as "The store"`, `@return` or `@Starter(Bob)`, after its `@`.
    fn annotation(&mut self) {
        let word = self.cursor.take_while(char::is_alphanumeric);
        if matches!(word, "return" | "reply") {
            self.is_reply = true;
            return;
        }
        let line = self.cursor.line();
        let line = line.split("//").next().unwrap_or_default().trim();
        // `<<service>>` is what it is in other drawings
        let line = line.rsplit(">>").next().unwrap_or_default().trim();
        if line.is_empty() {
            return;
        }
        let index = self.participant(line.trim_matches(['(', ')']));
        self.diagram.participants[index].figure = match &*word.to_ascii_lowercase() {
            "actor" => Figure::Person,
            "boundary" => Figure::Boundary,
            "control" => Figure::Control,
            "entity" => Figure::Entity,
            "database" | "dynamodb" | "rds" | "s3" => Figure::Database,
            "queue" | "sqs" | "sns" => Figure::Queue,
            _ => Figure::Box,
        };
    }

    /// `A as "Some name" #red`
    fn participant(&mut self, text: &str) -> usize {
        let text = text.split(" #").next().unwrap_or_default().trim();
        let (id, alias) = text.split_once(" as ").unwrap_or((text, ""));
        let index = self.named(unquoted(id.trim()));
        if !alias.is_empty() {
            let label = Label::new(unquoted(alias.trim()), WRAP_WIDTH);
            self.diagram.participants[index].label = label;
        }
        index
    }

    /// `Name { A B }`, after its `group`.
    fn group(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let title = self.cursor.until("{").ok_or_else(|| here.unexpected())?;
        let members = self
            .cursor
            .until("}")
            .ok_or_else(|| here.error("'{' is not closed"))?;
        let members = members.split(['\n', ';', ' ', '\t']).map(str::trim);
        let members: Vec<usize> = members
            .filter(|name| !name.is_empty())
            .take(MAX_PARTICIPANTS + 1)
            .map(|name| self.named(name))
            .collect();
        if self.diagram.participants.len() > MAX_PARTICIPANTS {
            return Err(Error::TooLarge);
        }
        self.diagram.boxes.push(Group {
            title: Label::new(unquoted(title.trim()), WRAP_WIDTH),
            color: None,
            members,
        });
        Ok(())
    }

    /// `while(x) { ... }`, `if(a) { ... } else { ... }`, after its first word.
    fn fragment(&mut self, kind: &'static str, events: &mut Vec<Event>) -> Result<(), Error> {
        let over = self.callers.last().map_or(0, |&(_, caller)| caller);
        self.note(over, over, events);
        let mut sections = vec![self.section("")?];
        let nexts: &[&'static str] = match kind {
            "alt" => &["else"],
            "try" => &["catch", "finally"],
            _ => &[],
        };
        loop {
            let mut ahead = self.cursor.clone();
            ahead.take_while(char::is_whitespace);
            let word = ahead.take_while(|c| c.is_ascii_alphabetic());
            if !nexts.contains(&word) {
                break;
            }
            self.cursor = ahead;
            let mut name = word;
            if word == "else" {
                self.cursor.skip_spaces();
                let mut ahead = self.cursor.clone();
                if ahead.take_while(|c| c.is_ascii_alphabetic()) == "if" {
                    self.cursor = ahead;
                    name = "";
                }
            }
            sections.push(self.section(name)?);
        }
        events.push(Event::Block(Block { kind, sections }));
        Ok(())
    }

    /// `(condition) { ... }`; without a condition it is called `name`.
    fn section(&mut self, name: &str) -> Result<(Label, Vec<Event>), Error> {
        self.cursor.skip_spaces();
        let here = self.cursor.clone();
        let mut text = name.to_string();
        if self.cursor.eat("(") {
            let inner =
                in_brackets(&mut self.cursor).ok_or_else(|| here.error("'(' is not closed"))?;
            text = [name, inner.trim()].join(" ").trim().to_string();
        }
        let events = self.body()?.ok_or_else(|| self.cursor.unexpected())?;
        Ok((Label::new(&text, MESSAGE_WIDTH), events))
    }

    /// The comment that was read, over what comes next.
    fn note(&mut self, from: usize, to: usize, events: &mut Vec<Event>) {
        let comment = std::mem::take(&mut self.comment);
        if comment.is_empty() || self.diagram.participants.is_empty() {
            return;
        }
        // Markdown is what backquotes make of a text
        let text = Label::new(
            &format!("`{}`", comment.join("\n").replace('`', "")),
            WRAP_WIDTH,
        );
        let place = Place::Over(from.min(to), from.max(to));
        events.push(Event::Note { place, text });
    }

    fn answer(&mut self, text: &str, events: &mut Vec<Event>) {
        let from = self.caller();
        let to = match self.callers.last() {
            Some(&(caller, _)) => caller,
            None => from,
        };
        self.send(from, to, text.trim(), REPLY, events);
    }

    fn send(&mut self, from: usize, to: usize, text: &str, arrow: Arrow, events: &mut Vec<Event>) {
        self.note(from, to, events);
        events.push(Event::Message(Message {
            from,
            to,
            text: Label::new(text, MESSAGE_WIDTH),
            arrow,
            dots: (false, false),
        }));
    }

    /// `A(with, parameters) { ... }`, after its `new`.
    fn create(&mut self, result: &str, events: &mut Vec<Event>) -> Result<(), Error> {
        let from = self.caller();
        let name = self.cursor.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        let here = self.cursor.clone();
        let mut text = "«create»".to_string();
        if self.cursor.eat("(") {
            let inner =
                in_brackets(&mut self.cursor).ok_or_else(|| here.error("'(' is not closed"))?;
            if !inner.trim().is_empty() {
                text = format!("«{}»", inner.trim());
            }
        }
        let is_known = self.diagram.participants.iter().any(|p| p.id == name);
        let to = self.named(name);
        // one who was there before is only called
        self.diagram.participants[to].is_created |= !is_known;
        self.send(from, to, &text, CALL, events);
        self.inside(from, to, result, events)
    }

    /// What `to` does before it answers `from`.
    fn inside(
        &mut self,
        from: usize,
        to: usize,
        result: &str,
        events: &mut Vec<Event>,
    ) -> Result<(), Error> {
        events.push(Event::Activate(to));
        self.callers.push((from, to));
        let body = self.body()?;
        self.callers.pop();
        events.extend(body.into_iter().flatten());
        if !result.is_empty() {
            self.send(to, from, result, REPLY, events);
        }
        events.push(Event::Deactivate(to));
        Ok(())
    }

    /// `A->B: text`, `A->B.method()`, `x = A.method() { ... }`, or the name of somebody.
    fn message(&mut self, events: &mut Vec<Event>) -> Result<(), Error> {
        let here = self.cursor.clone();
        let result = self.result();
        if let Some(result) = result
            && self.cursor.clone().take_while(|c| c.is_ascii_alphabetic()) == "new"
        {
            self.cursor.take("new".len());
            self.cursor.skip_spaces();
            return self.create(result, events);
        }
        let first = self.somebody();
        self.cursor.skip_spaces();
        let mut from = None;
        let mut to = first;
        if self.cursor.eat("->") || self.cursor.eat("→") {
            self.cursor.skip_spaces();
            let (Some(sender), Some(receiver)) = (first, self.somebody()) else {
                return Err(here.unexpected());
            };
            let sender = self.named(sender);
            from = Some(sender);
            to = Some(receiver);
            self.cursor.skip_spaces();
            if !self.cursor.rest().starts_with(['.', '(']) {
                let receiver = self.named(receiver);
                let text = if self.cursor.eat(":") {
                    self.cursor.line()
                } else {
                    ""
                };
                let is_reply = std::mem::take(&mut self.is_reply);
                let arrow = if is_reply { REPLY } else { ASYNC };
                self.send(sender, receiver, text, arrow, events);
                return Ok(());
            }
        }
        if let (Some(name), None, false) = (first, from, self.cursor.rest().starts_with(['.', '(']))
        {
            // somebody is only named; what is said of them is not drawn
            let line = self.cursor.line();
            if !(line.is_empty() || line.starts_with("as ") || line.starts_with(['#', '/'])) {
                return Err(here.unexpected());
            }
            self.participant(&format!("{name} {line}"));
            self.comment.clear();
            return Ok(());
        }
        // `method()` is the caller's own
        let (to, text) = if self.cursor.eat(".") {
            (to, self.method(&here)?)
        } else {
            let text = self.method(&here)?;
            (None, format!("{}{text}", first.unwrap_or_default()))
        };
        let from = match from {
            Some(from) => from,
            None => self.caller(),
        };
        let to = to.map_or(from, |to| self.named(to));
        self.is_reply = false;
        self.send(from, to, &text, CALL, events);
        self.inside(from, to, result.unwrap_or_default(), events)
    }

    /// `Type a = `: what the answer is kept in.
    fn result(&mut self) -> Option<&'a str> {
        let line = self.cursor.rest().split('\n').next().unwrap_or_default();
        let (before, after) = line.split_once('=')?;
        let is_name = |c: char| c.is_alphanumeric() || "_ \t<>[],$".contains(c);
        if before.trim().is_empty() || !before.chars().all(is_name) || after.starts_with('=') {
            return None;
        }
        self.cursor.take(before.len() + 1);
        self.cursor.skip_spaces();
        Some(before.split_whitespace().last().unwrap_or_default())
    }

    fn somebody(&mut self) -> Option<&'a str> {
        if let Some(name) = self.cursor.quoted() {
            return Some(name);
        }
        let name = self
            .cursor
            .take_while(|c| c.is_alphanumeric() || c == '_' || !c.is_ascii() && c != '→');
        (!name.is_empty()).then_some(name)
    }

    /// `method(with, parameters)`, and the calls on what it gives.
    fn method(&mut self, here: &Cursor) -> Result<String, Error> {
        let mut text = String::new();
        loop {
            text += self.cursor.take_while(|c| !"({}\n;".contains(c));
            if !self.cursor.eat("(") {
                break;
            }
            let inner = in_brackets(&mut self.cursor);
            text += &format!(
                "({})",
                inner.ok_or_else(|| here.error("'(' is not closed"))?
            );
        }
        Ok(text.trim().to_string())
    }
}

/// The frame a word opens.
fn kind_of(word: &str) -> Option<&'static str> {
    Some(match word {
        "while" | "for" | "forEach" | "foreach" | "loop" => "loop",
        "if" => "alt",
        "opt" => "opt",
        "par" => "par",
        "try" => "try",
        "critical" => "critical",
        "section" | "frame" => "section",
        _ => return None,
    })
}

/// The text up to the `)` that closes a bracket, moving past it.
fn in_brackets<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    let (mut depth, mut is_quoted) = (1, false);
    let text = cursor.take_while(|c| {
        is_quoted ^= c == '"';
        match c {
            '(' if !is_quoted => depth += 1,
            ')' if !is_quoted => depth -= 1,
            _ => {}
        }
        depth > 0
    });
    cursor.eat(")").then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagram(text: &str) -> Sequence {
        read(&Source::read(&format!("zenuml\n{text}"))).unwrap()
    }

    /// Who says what to whom, and the blocks around it.
    fn written(diagram: &Sequence, events: &[Event]) -> String {
        let words = |label: &Label| -> String {
            label.lines.iter().flatten().map(|run| &*run.text).collect()
        };
        let who = |index: usize| diagram.participants[index].id.trim_start_matches('\0');
        let each = events.iter().filter_map(|event| match event {
            Event::Message(message) => {
                let sign = match message.arrow {
                    CALL => "->",
                    ASYNC => "~>",
                    _ => "..>",
                };
                let (from, to) = (who(message.from), who(message.to));
                Some(format!("{from}{sign}{to}:{}", words(&message.text)))
            }
            Event::Block(block) => {
                let sections = block.sections.iter().map(|(label, events)| {
                    format!("[{}]{}", words(label), written(diagram, events))
                });
                Some(format!(
                    "{}{{{}}}",
                    block.kind,
                    sections.collect::<String>()
                ))
            }
            Event::Note { text, .. } => Some(format!("note:{}", words(text))),
            _ => None,
        });
        each.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn calls_in_calls_come_from_who_is_called() {
        for (text, expected) in [
            ("A->B: hi {x}", "A~>B:hi {x}"),
            ("A.a(1) {\nB.b()\n}", "starter->A:a(1) A->B:b()"),
            ("A->B.b() {\nc()\nreturn x\n}", "A->B:b() B->B:c() B..>A:x"),
            ("T r = A.a().b()", "starter->A:a().b() A..>starter:r"),
            ("A.a { B.b {\nreturn y\n} }", "starter->A:a A->B:b B..>A:y"),
            ("new A(1, 2)", "starter->A:«1, 2»"),
            ("@return\nA->B: x", "A..>B:x"),
            ("// why\nA->B: x\n// no", "note:why A~>B:x"),
        ] {
            let read = diagram(text);
            assert_eq!(written(&read, &read.events), expected, "{text}");
        }
    }

    #[test]
    fn blocks_have_their_sections() {
        let text = "A->B: x\nif(a == b) {\nA->B: y\n} else if (c) {\n} else {\nB->A: z\n}\n\
                    try {\nA->B: 1\n} catch(e) {\n} finally {\nA->B: 2\n}\nwhile(true) {\nA->A: 3\n}";
        let read = diagram(text);
        let expected = "A~>B:x alt{[a == b]A~>B:y[c][else]B~>A:z} \
                        try{[]A~>B:1[catch e][finally]A~>B:2} loop{[true]A~>A:3}";
        assert_eq!(written(&read, &read.events), expected);
    }

    #[test]
    fn participants_are_declared_or_named() {
        let text = "title T\n@Actor Ann\n@Database Bob as \"The store\"\nC as Carl\ngroup G { D E }\nAnn->C: x";
        let read = diagram(text);
        let names: Vec<&str> = read.participants.iter().map(|p| &*p.id).collect();
        assert_eq!(names, ["Ann", "Bob", "C", "D", "E"]);
        assert_eq!(read.participants[0].figure, Figure::Person);
        assert_eq!(read.participants[1].label, Label::plain("The store"));
        assert_eq!(read.boxes[0].members, [3, 4]);
        for wrong in ["A.a() {", "}", "A.a(", "if(x)", "A B c", "-> B"] {
            assert!(
                super::read(&Source::read(&format!("zenuml\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
