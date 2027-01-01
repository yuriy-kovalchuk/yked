//! Reading a class diagram's text.

use super::Class;
use super::member::Member;
use crate::mermaid::Error;
use crate::mermaid::chart::{Builder, Chart, Figure, Grid, Line, Link, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH, generics, generics_end};
use crate::mermaid::source::{Cursor, Source, unquoted};
use crate::mermaid::svg::Head;

pub fn read(source: &Source) -> Result<Chart<Box<dyn Figure>>, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        chart: Builder::new(),
        namespaces: Vec::new(),
        is_nested: source.config.is("class.hierarchicalNamespaces", true),
    };
    reader.chart.grid = Grid::read(&source.config)?;
    let hides_empty = source.config.is("class.hideEmptyMembersBox", false);
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
        reader.chart.check()?;
    }
    if !reader.namespaces.is_empty() {
        return Err(reader.cursor.error("a namespace is not closed"));
    }
    for (class, _) in reader.chart.drafts() {
        class.hides_empty = hides_empty;
    }
    Ok(reader.chart.finish())
}

const KEYWORDS: [&str; 10] = [
    "class",
    "namespace",
    "note",
    "direction",
    "classDef",
    "cssClass",
    "style",
    "click",
    "link",
    "callback",
];

struct Reader<'a> {
    cursor: Cursor<'a>,
    chart: Builder<Class>,
    /// The namespaces the text is in: the path of each, and how many groups it opened.
    namespaces: Vec<(String, usize)>,
    /// Whether `A.B` is a namespace in another.
    is_nested: bool,
}

impl Reader<'_> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.eat("}") {
            let (_, opened) = self
                .namespaces
                .pop()
                .ok_or_else(|| self.cursor.error("no namespace is open here"))?;
            (0..opened).for_each(|_| {
                self.chart.leave();
            });
            return Ok(());
        }
        if self.cursor.eat("<<") {
            let name = self.annotation()?;
            self.cursor.skip_spaces();
            let class = self.class()?;
            self.chart.draft(class).annotations.push(name);
            return Ok(());
        }
        match self.cursor.keyword(&KEYWORDS) {
            Some("class") => self.class_statement(),
            Some("namespace") => self.namespace(),
            Some("note") => self.note(),
            Some("direction") => {
                let name = self.cursor.directive();
                self.chart.turn(name);
                Ok(())
            }
            Some("classDef") => {
                self.chart.styles.define(self.cursor.directive());
                Ok(())
            }
            Some("cssClass") => {
                self.css_class();
                Ok(())
            }
            Some("style") => {
                self.chart.styles.style(self.cursor.directive());
                Ok(())
            }
            Some("click" | "link" | "callback") => {
                // a picture can't be clicked
                self.cursor.line();
                Ok(())
            }
            _ => {
                if self.cursor.skips_description() {
                    return Ok(());
                }
                self.relation()
            }
        }
    }

    /// `cssClass "A,B" hot`
    fn css_class(&mut self) {
        let text = self.cursor.directive();
        if let Some((ids, class)) = text.rsplit_once([' ', '\t']) {
            for id in unquoted(ids.trim()).split(',') {
                self.chart.styles.give(id.trim(), class);
            }
        }
    }

    /// The name that comes next, and what it is generic over.
    fn name(&mut self) -> Result<(String, String), Error> {
        let name = if self.cursor.eat("`") {
            let name = self.cursor.until("`");
            name.ok_or_else(|| self.cursor.error("a name is not closed"))?
        } else {
            self.cursor.name()
        };
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        let generic = generics_end(self.cursor.rest()).unwrap_or(0);
        let generic = generics(self.cursor.take(generic));
        Ok((name.to_string(), generic))
    }

    /// The class that is named next, with the style class after it.
    fn class(&mut self) -> Result<usize, Error> {
        let (name, generic) = self.name()?;
        let class = self.chart.item(&name);
        if !generic.is_empty() {
            self.chart.draft(class).generic = generic;
        }
        if self.cursor.eat(":::") {
            let style = self.cursor.name();
            self.chart.styles.give(&name, style);
        }
        Ok(class)
    }

    /// The rest of `<<interface>>`.
    fn annotation(&mut self) -> Result<String, Error> {
        let name = self.cursor.until(">>");
        let name = name.ok_or_else(|| self.cursor.error("'<<' is not closed"))?;
        Ok(name.trim().to_string())
    }

    /// `class Duck["A duck"]:::hot <<interface>> { ... }`
    fn class_statement(&mut self) -> Result<(), Error> {
        let class = self.class()?;
        self.chart.draft(class).is_class = true;
        loop {
            self.cursor.skip_spaces();
            if self.cursor.eat("[") {
                let label = self.cursor.until_outside_quotes(']');
                let label = label.ok_or_else(|| self.cursor.error("'[' is not closed"))?;
                let label = Label::new(unquoted(label.trim()), WRAP_WIDTH);
                self.chart.draft(class).label = Some(label);
                if self.cursor.eat(":::") {
                    let style = self.cursor.name();
                    let id = self.chart.id(class).to_string();
                    self.chart.styles.give(&id, style);
                }
            } else if self.cursor.eat("<<") {
                let name = self.annotation()?;
                self.chart.draft(class).annotations.push(name);
            } else if self.cursor.eat("{") {
                return self.members(class);
            } else {
                return self.ended();
            }
        }
    }

    /// The members of a class, up to the brace that closes it.
    fn members(&mut self, class: usize) -> Result<(), Error> {
        let open = self.cursor.clone();
        loop {
            let line = self.cursor.take_while(|c| !matches!(c, '\n' | '}')).trim();
            let class = self.chart.draft(class);
            let annotation = line
                .strip_prefix("<<")
                .and_then(|rest| rest.strip_suffix(">>"));
            match annotation {
                Some(name) => class.annotations.push(name.trim().to_string()),
                None if line.is_empty() => {}
                None => class.members.push(Member::read(line)),
            }
            if self.cursor.eat("}") {
                return Ok(());
            }
            if !self.cursor.eat("\n") {
                return Err(open.error("a class is not closed"));
            }
        }
    }

    /// `namespace Company.Backend["The back end"] {`
    fn namespace(&mut self) -> Result<(), Error> {
        let (name, _) = self.name()?;
        self.cursor.skip_spaces();
        let mut label = None;
        if self.cursor.eat("[") {
            let text = self.cursor.until_outside_quotes(']');
            let text = text.ok_or_else(|| self.cursor.error("'[' is not closed"))?;
            label = Some(Label::new(unquoted(text.trim()), WRAP_WIDTH));
        }
        self.cursor.take_while(char::is_whitespace);
        if !self.cursor.eat("{") {
            return Err(self.cursor.unexpected());
        }
        let around = self.namespaces.last();
        let mut path = around.map_or(String::new(), |(path, _)| path.clone());
        let names: Vec<&str> = if self.is_nested {
            name.split('.').collect()
        } else {
            vec![&name]
        };
        let mut innermost = 0;
        for name in &names {
            path = format!("{path}.{name}");
            let title = if self.is_nested { name } else { &path[1..] };
            innermost = self.chart.enter(&path, Label::plain(title));
            if !self.is_nested {
                self.chart.group(innermost).parent = None;
            }
            self.chart.check()?;
        }
        if let Some(label) = label {
            self.chart.group(innermost).title = label;
        }
        self.namespaces.push((path, names.len()));
        Ok(())
    }

    /// `note "text"` or `note for Duck "text"`
    fn note(&mut self) -> Result<(), Error> {
        let about = if self.cursor.rest().starts_with("for") {
            self.cursor.eat("for");
            self.cursor.skip_spaces();
            Some(self.class()?)
        } else {
            None
        };
        self.cursor.skip_spaces();
        let text = self.cursor.quoted();
        let text = text.ok_or_else(|| self.cursor.unexpected())?;
        let note = self.chart.nameless(Class {
            label: Some(Label::new(text, WRAP_WIDTH)),
            is_note: true,
            ..Class::default()
        });
        if let Some(class) = about {
            self.chart.link(Link {
                line: Line::Dotted,
                ..Link::new(Target::Node(note), Target::Node(class))
            });
        }
        self.ended()
    }

    /// `Duck : +swim()`, `Duck "1" --> "*" Egg : lays`, or only a name.
    fn relation(&mut self) -> Result<(), Error> {
        let from = self.class()?;
        self.cursor.skip_spaces();
        if self.cursor.eat(":") {
            let text = self.cursor.line();
            match text.strip_prefix("<<").and_then(|t| t.strip_suffix(">>")) {
                Some(name) => {
                    let class = self.chart.draft(from);
                    class.annotations.push(name.trim().to_string());
                }
                None => self.chart.draft(from).members.push(Member::read(text)),
            }
            return Ok(());
        }
        if matches!(self.cursor.peek(), None | Some('\n' | ';')) {
            return Ok(());
        }
        let start_label = self.end_label();
        let start = self.head(&["<|", "<", "*", "o", "()", "|>", ">"]);
        let line = if self.cursor.eat("--") {
            Line::Solid
        } else if self.cursor.eat("..") {
            Line::Dotted
        } else {
            return Err(self.cursor.unexpected());
        };
        let end = self.head(&["|>", ">", "*", "o", "()", "<|", "<"]);
        self.cursor.skip_spaces();
        let end_label = self.end_label();
        let to = self.class()?;
        self.cursor.skip_spaces();
        let label = if self.cursor.eat(":") {
            Label::new(self.cursor.line(), WRAP_WIDTH)
        } else {
            self.ended()?;
            Label::default()
        };
        for (class, head) in [(from, start), (to, end)] {
            let class = self.chart.draft(class);
            if head == Head::Ring {
                class.has_ring = true;
            } else {
                class.is_class = true;
            }
        }
        self.chart.link(Link {
            line,
            start,
            end,
            label,
            start_label,
            end_label,
            ..Link::new(Target::Node(from), Target::Node(to))
        });
        Ok(())
    }

    /// How many there are at an end: text in quotes.
    fn end_label(&mut self) -> Label {
        let text = self.cursor.quoted().unwrap_or_default();
        self.cursor.skip_spaces();
        Label::new(text, WRAP_WIDTH)
    }

    /// What a line ends in, if one of `signs` comes next.
    fn head(&mut self, signs: &[&str]) -> Head {
        let sign = signs.iter().find(|sign| self.cursor.eat(sign));
        match sign.copied() {
            Some("<|" | "|>") => Head::Triangle,
            Some("<" | ">") => Head::Open,
            Some("*") => Head::Diamond(true),
            Some("o") => Head::Diamond(false),
            Some(_) => Head::Ring,
            None => Head::None,
        }
    }

    /// An error unless the statement ends here.
    fn ended(&mut self) -> Result<(), Error> {
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';' | '}') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }
}
