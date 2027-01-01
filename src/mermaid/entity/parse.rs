//! Reading an ER diagram's text.

use super::{Attribute, Entity};
use crate::mermaid::Error;
use crate::mermaid::chart::table::Table;
use crate::mermaid::chart::{Builder, Chart, Grid, Line, Link, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH, generics};
use crate::mermaid::source::{Cursor, Source, unquoted};
use crate::mermaid::svg::Head;

pub fn read(source: &Source) -> Result<Chart<Table>, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        chart: Builder::new(),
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
    if reader.chart.innermost().is_some() {
        return Err(reader.cursor.error("a subgraph is not closed"));
    }
    Ok(reader.chart.finish())
}

const KEYWORDS: [&str; 6] = [
    "subgraph",
    "direction",
    "classDef",
    "class",
    "style",
    "title",
];

/// How many there can be at an end: how it is written, whether there can be none, and whether
/// there can be more than one. What starts as another does comes before it.
const COUNTS: [(&str, bool, bool); 22] = [
    ("|o", true, false),
    ("o|", true, false),
    ("zero or one", true, false),
    ("one or zero", true, false),
    ("}o", true, true),
    ("o{", true, true),
    ("zero or more", true, true),
    ("zero or many", true, true),
    ("many(0)", true, true),
    ("many(1)", false, true),
    ("many", true, true),
    ("0+", true, true),
    ("}|", false, true),
    ("|{", false, true),
    ("one or more", false, true),
    ("one or many", false, true),
    ("1+", false, true),
    ("||", false, false),
    ("only one", false, false),
    ("one", false, false),
    ("1", false, false),
    ("u", false, false),
];

struct Reader<'a> {
    cursor: Cursor<'a>,
    chart: Builder<Entity>,
}

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        let mut ahead = self.cursor.clone();
        let is_end = ahead.name() == "end";
        ahead.skip_spaces();
        if is_end && matches!(ahead.peek(), None | Some('\n' | ';')) {
            self.cursor = ahead;
            return if self.chart.leave() {
                Ok(())
            } else {
                Err(self.cursor.error("no subgraph is open here"))
            };
        }
        if self.cursor.skips_description() {
            return Ok(());
        }
        match self.cursor.keyword(&KEYWORDS) {
            Some("subgraph") => return self.subgraph(),
            Some("direction") => {
                let name = self.cursor.directive();
                self.chart.turn(name);
            }
            Some("classDef") => self.chart.styles.define(self.cursor.directive()),
            Some("class") => self.chart.styles.classify(self.cursor.directive()),
            Some("style") => self.chart.styles.style(self.cursor.directive()),
            Some(_) => {
                self.cursor.line();
            }
            None => return self.relation(),
        }
        Ok(())
    }

    /// `subgraph id [A title]`
    fn subgraph(&mut self) -> Result<(), Error> {
        let id = self.name()?;
        self.cursor.skip_spaces();
        let title = self.alias()?.unwrap_or_else(|| Label::plain(id));
        self.chart.enter(id, title);
        self.ended()
    }

    /// The name that comes next.
    fn name(&mut self) -> Result<&'a str, Error> {
        if let Some(name) = self.cursor.quoted().filter(|name| !name.trim().is_empty()) {
            return Ok(name);
        }
        let name = self.cursor.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok(name)
    }

    /// `[What it is called]`
    fn alias(&mut self) -> Result<Option<Label>, Error> {
        if !self.cursor.eat("[") {
            return Ok(None);
        }
        let text = self.cursor.until_outside_quotes(']');
        let text = text.ok_or_else(|| self.cursor.error("'[' is not closed"))?;
        Ok(Some(Label::new(unquoted(text.trim()), WRAP_WIDTH)))
    }

    /// The entity that is named next, with its alias and its class.
    fn entity(&mut self) -> Result<usize, Error> {
        let is_quoted = self.cursor.peek() == Some('"');
        let id = self.name()?;
        let entity = self.chart.item(id);
        self.chart.draft(entity).is_quoted |= is_quoted;

        if let Some(alias) = self.alias()? {
            self.chart.draft(entity).alias = Some(alias);
        }
        if self.cursor.eat(":::") {
            loop {
                let class = self.cursor.name();
                self.chart.styles.give(id, class);
                if !self.cursor.eat(",") {
                    break;
                }
            }
        }
        self.cursor.skip_spaces();
        Ok(entity)
    }

    /// `CUSTOMER ||--o{ ORDER : places`, `CUSTOMER { ... }`, or only a name.
    fn relation(&mut self) -> Result<(), Error> {
        let from = self.entity()?;
        if self.cursor.eat("{") {
            return self.attributes(from);
        }
        if matches!(self.cursor.peek(), None | Some('\n' | ';')) {
            return Ok(());
        }
        let start = self.count()?;
        let signs = [
            ("--", Line::Solid),
            ("..", Line::Dotted),
            (".-", Line::Dotted),
            ("-.", Line::Dotted),
            ("to", Line::Solid),
            ("optionally to", Line::Dotted),
        ];
        let line = signs.iter().find(|(sign, _)| self.cursor.eat(sign));
        let &(_, line) = line.ok_or_else(|| self.cursor.unexpected())?;
        self.cursor.skip_spaces();
        let end = self.count()?;
        let to = self.entity()?;
        let label = if self.cursor.eat(":") {
            Label::new(unquoted(self.cursor.statement()), WRAP_WIDTH)
        } else {
            self.ended()?;
            Label::default()
        };
        self.chart.link(Link {
            line,
            start,
            end,
            label,
            ..Link::new(Target::Node(from), Target::Node(to))
        });
        Ok(())
    }

    /// How many of an entity there can be: `o{` or `zero or more`.
    fn count(&mut self) -> Result<Head, Error> {
        let found = COUNTS.iter().find(|(sign, ..)| self.cursor.eat(sign));
        let &(_, is_optional, is_many) = found.ok_or_else(|| self.cursor.unexpected())?;
        self.cursor.skip_spaces();
        Ok(Head::Count {
            is_optional,
            is_many,
        })
    }

    /// `string name PK, FK "what it is"`, up to the brace that closes the entity.
    fn attributes(&mut self, entity: usize) -> Result<(), Error> {
        let open = self.cursor.clone();
        loop {
            self.cursor.take_while(char::is_whitespace);
            if self.cursor.eat("}") {
                return Ok(());
            }
            if self.cursor.is_done() {
                return Err(open.error("an entity is not closed"));
            }
            let kind = generics(self.word());
            self.cursor.skip_spaces();
            let name = self.word().to_string();
            if kind.is_empty() || name.is_empty() {
                return Err(self.cursor.error("an attribute needs a type and a name"));
            }
            self.cursor.skip_spaces();
            let keys = self
                .cursor
                .take_while(|c| !matches!(c, '"' | '\n' | '}'))
                .trim()
                .to_string();
            let is_known = |key: &str| matches!(key.trim(), "PK" | "FK" | "UK");
            if !keys.is_empty() && !keys.split(',').all(is_known) {
                return Err(self.cursor.error(format!("'{keys}' is no key")));
            }
            let comment = self.cursor.quoted().unwrap_or_default().to_string();
            self.chart.draft(entity).attributes.push(Attribute {
                kind,
                name,
                keys,
                comment,
            });
        }
    }

    fn word(&mut self) -> &'a str {
        self.cursor
            .take_while(|c| !c.is_whitespace() && !matches!(c, '}' | '"'))
    }

    /// An error unless the statement ends here.
    fn ended(&mut self) -> Result<(), Error> {
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }
}
