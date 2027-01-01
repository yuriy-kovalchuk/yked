//! Reading a state diagram's text.

use super::{Kind, State};
use crate::mermaid::Error;
use crate::mermaid::chart::embedded;
use crate::mermaid::chart::{Builder, Chart, Frame, Grid, Line, Link, Shaped, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source};
use crate::mermaid::svg::Head;

pub fn read(source: &Source) -> Result<Chart<Shaped>, Error> {
    let mut reader = Reader {
        source,
        cursor: source.cursor(),
        chart: Builder::new(),
        open: Vec::new(),
    };
    reader.chart.grid = Grid::read(&source.config)?;
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
        reader.chart.check()?;
    }
    if !reader.open.is_empty() {
        return Err(reader.cursor.error("a state is not closed"));
    }
    for (state, direction) in reader.chart.drafts() {
        if let Kind::Bar { is_upright } = &mut state.kind {
            *is_upright = direction.is_sideways();
        }
    }
    Ok(reader.chart.finish())
}

const KEYWORDS: [&str; 9] = [
    "state",
    "note",
    "direction",
    "classDef",
    "class",
    "style",
    "click",
    "hide",
    "scale",
];

/// A state the text is in.
struct Open {
    id: String,
    /// The number of the part the text is in, when `--` divides it into parts that go on side by
    /// side.
    part: Option<usize>,
}

struct Reader<'a> {
    source: &'a Source,
    cursor: Cursor<'a>,
    chart: Builder<State>,
    open: Vec<Open>,
}

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.eat("}") {
            return self.close();
        }
        if self.cursor.rest().starts_with("--") {
            return self.next_part();
        }
        if let Some(written) = embedded::read(&mut self.cursor, self.source)? {
            let state = self.chart.item(written.id);
            let state = self.chart.draft(state);
            state.label = Some(Label::new(&written.title, WRAP_WIDTH));
            state.embedded = Some(written.embedded);
            return Ok(());
        }
        match self.cursor.keyword(&KEYWORDS) {
            Some("state") => self.state_statement(),
            Some("note") => self.note(),
            Some("direction") => {
                let name = without_comment(self.cursor.directive());
                self.chart.turn(name);
                Ok(())
            }
            Some("classDef") => {
                self.chart.styles.define(self.cursor.directive());
                Ok(())
            }
            Some("class") => {
                self.chart.styles.classify(self.cursor.directive());
                Ok(())
            }
            Some("style") => {
                self.chart.styles.style(self.cursor.directive());
                Ok(())
            }
            Some(_) => {
                self.cursor.line();
                Ok(())
            }
            None => {
                if self.cursor.skips_description() {
                    return Ok(());
                }
                self.transition()
            }
        }
    }

    fn close(&mut self) -> Result<(), Error> {
        let Some(open) = self.open.pop() else {
            return Err(self.cursor.error("no state is open here"));
        };
        if open.part.is_some() {
            self.chart.leave();
        }
        self.chart.leave();
        Ok(())
    }

    /// `--`, between the parts of a state.
    fn next_part(&mut self) -> Result<(), Error> {
        self.cursor.take_while(|c| c == '-');
        self.ended()?;
        if let Some(open) = self.open.last_mut()
            && let Some(part) = &mut open.part
        {
            *part += 1;
            let name = part_name(&open.id, *part);
            self.chart.leave();
            self.enter_part(&name);
        }
        Ok(())
    }

    fn enter_part(&mut self, name: &str) {
        let group = self.chart.enter(name, Label::default());
        self.chart.group(group).frame = Frame::Part;
    }

    /// `state "What it does" as s1`, `state s1 <<choice>>`, `state s1 { ... }`
    fn state_statement(&mut self) -> Result<(), Error> {
        let description = self.cursor.quoted();
        if description.is_some() {
            self.cursor.skip_spaces();
            if !self.cursor.eat("as") {
                return Err(self.cursor.unexpected());
            }
            self.cursor.skip_spaces();
        }
        let state = self.state(Kind::Start)?;
        if let Some(text) = description {
            self.chart.draft(state).label = Some(Label::new(text, WRAP_WIDTH));
        }
        self.cursor.skip_spaces();
        for (open, close) in [("<<", ">>"), ("[[", "]]")] {
            if self.cursor.eat(open) {
                let kind = self.cursor.until(close);
                let kind = kind.ok_or_else(|| self.cursor.error("the kind is not closed"))?;
                self.chart.draft(state).kind = match kind.trim() {
                    "choice" => Kind::Choice,
                    "fork" | "join" => Kind::Bar { is_upright: false },
                    "start" => Kind::Start,
                    "end" => Kind::End,
                    _ => return Err(self.cursor.error("there is no such kind of state")),
                };
                return self.ended();
            }
        }
        if self.cursor.eat(":") {
            self.describe(state);
            return Ok(());
        }
        let mut ahead = self.cursor.clone();
        ahead.take_while(char::is_whitespace);
        if ahead.eat("{") {
            self.cursor = ahead;
            self.enter(state);
            return Ok(());
        }
        self.ended()
    }

    /// Goes into a state that holds others.
    fn enter(&mut self, state: usize) {
        let id = self.chart.id(state).to_string();
        self.chart.enter(&id, Label::plain(&id));
        let has_parts = has_parts(self.cursor.rest());
        if has_parts {
            self.enter_part(&part_name(&id, 0));
        }
        self.open.push(Open {
            id,
            part: has_parts.then_some(0),
        });
    }

    /// The state that is named next; `[*]` is where the one around it starts or ends, by `kind`.
    fn state(&mut self, kind: Kind) -> Result<usize, Error> {
        let (id, kind) = if self.cursor.eat("[*]") {
            let around = self.chart.innermost();
            (format!("[*]{kind:?}{around:?}"), kind)
        } else {
            (self.cursor.name().to_string(), Kind::State)
        };
        if id.is_empty() {
            return Err(self.cursor.unexpected());
        }
        let state = self.chart.item(&id);
        if kind != Kind::State {
            self.chart.draft(state).kind = kind;
        }
        if self.cursor.eat(":::") {
            let class = self.cursor.name();
            self.chart.styles.give(&id, class);
        }
        Ok(state)
    }

    /// What follows the colon after a state; one more goes under those before it.
    fn describe(&mut self, state: usize) {
        let text = Label::new(without_comment(self.cursor.line()), WRAP_WIDTH);
        let state = self.chart.draft(state);
        state.label = Some(match state.label.take() {
            Some(label) => label.over(text),
            None => text,
        });
    }

    /// `s1 --> s2 : why`, `s1 : what it is`, or only a name.
    fn transition(&mut self) -> Result<(), Error> {
        let from = self.state(Kind::Start)?;
        self.cursor.skip_spaces();
        if self.cursor.eat(":") {
            self.describe(from);
            return Ok(());
        }
        if !self.cursor.eat("-->") {
            return self.ended();
        }
        self.cursor.skip_spaces();
        let to = self.state(Kind::End)?;
        self.cursor.skip_spaces();
        let label = if self.cursor.eat(":") {
            Label::new(without_comment(self.cursor.line()), WRAP_WIDTH)
        } else {
            self.ended()?;
            Label::default()
        };
        self.chart.link(Link {
            end: Head::Arrow,
            label,
            ..Link::new(Target::Node(from), Target::Node(to))
        });
        Ok(())
    }

    /// `note right of s1 : text`, or the text on lines of its own up to `end note`.
    fn note(&mut self) -> Result<(), Error> {
        let is_left = match self.cursor.keyword(&["left", "right"]) {
            Some(side) => side == "left",
            None => return Err(self.cursor.unexpected()),
        };
        if self.cursor.keyword(&["of"]).is_none() {
            return Err(self.cursor.unexpected());
        }
        let about = self.state(Kind::Start)?;
        self.cursor.skip_spaces();
        let text = if self.cursor.eat(":") {
            self.cursor.line()
        } else {
            let text = self.note_lines();
            text.ok_or_else(|| self.cursor.error("a note is not closed"))?
        };
        // it is beside what it is about, in the same state
        let note = self.chart.nameless(State {
            label: Some(Label::new(text, WRAP_WIDTH)),
            kind: Kind::Note,
            ..State::default()
        });
        let (from, to) = if is_left {
            (note, about)
        } else {
            (about, note)
        };
        self.chart.link(Link {
            line: Line::Dotted,
            ..Link::new(Target::Node(from), Target::Node(to))
        });
        Ok(())
    }

    /// The text before the line that says `end note`, moving past that.
    fn note_lines(&mut self) -> Option<&'a str> {
        let mut length = 0;
        for line in self.cursor.rest().split_inclusive('\n') {
            let after = line.trim_start().strip_prefix("end note");
            if after.is_some_and(|after| matches!(without_comment(after), "" | ";")) {
                let text = self.cursor.take(length);
                self.cursor.until("end note");
                return Some(text);
            }
            length += line.len();
        }
        None
    }

    /// An error unless nothing but a comment follows on this line.
    fn ended(&mut self) -> Result<(), Error> {
        self.cursor.skip_spaces();
        if self.cursor.rest().starts_with("%%") {
            self.cursor.line();
        }
        match self.cursor.peek() {
            None | Some('\n' | ';' | '}') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }
}

fn part_name(state: &str, part: usize) -> String {
    format!("{state}\0{part}")
}

fn without_comment(line: &str) -> &str {
    line.split("%%").next().unwrap_or_default().trim()
}

/// Whether a state is divided into parts, given the text after its `{`.
fn has_parts(text: &str) -> bool {
    let mut depth = 0;
    for line in text.lines().map(without_comment) {
        match line {
            "}" if depth == 0 => return false,
            "}" => depth -= 1,
            _ if line.ends_with('{') => depth += 1,
            _ if depth == 0 && line.len() > 1 && line.bytes().all(|b| b == b'-') => return true,
            _ => {}
        }
    }
    false
}
