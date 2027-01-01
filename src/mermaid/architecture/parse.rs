//! Reading an architecture diagram's text, line by line.

use std::collections::HashMap;

use super::{Aligned, Architecture, Edge, End, Item, Kind, Side};
use crate::mermaid::Error;
use crate::mermaid::chart::{MAX_DEPTH, MAX_LINKS, MAX_NODES};
use crate::mermaid::label::Label;
use crate::mermaid::source::{Cursor, Source, unquoted};
use crate::mermaid::svg::Head;

/// Wider names are broken.
const WIDTH: f32 = 130.0;

pub fn read(source: &Source) -> Result<Architecture, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        item_named: HashMap::new(),
        parents: Vec::new(),
        chart: Architecture {
            title: None,
            items: Vec::new(),
            edges: Vec::new(),
            aligned: Vec::new(),
        },
    };
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
        if reader.chart.items.len() > MAX_NODES || reader.chart.edges.len() > MAX_LINKS {
            return Err(Error::TooLarge);
        }
    }
    reader.finish()
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    chart: Architecture,
    item_named: HashMap<&'a str, usize>,
    /// The name of the group each item is in, and where it is named.
    parents: Vec<Option<(&'a str, Cursor<'a>)>>,
}

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.skips_description() {
            return Ok(());
        }
        let words = ["title", "group", "service", "junction", "align"];
        match self.cursor.keyword(&words) {
            Some("title") => {
                self.chart.title = Some(self.cursor.line().to_string());
                return Ok(());
            }
            Some("align") => self.align()?,
            Some(word) => self.item(word)?,
            None => self.edge()?,
        }
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }

    /// `db(database)["My data"] in api`
    fn item(&mut self, word: &str) -> Result<(), Error> {
        let here = self.cursor.clone();
        let id = self.name()?;
        let icon = self.between("(", ')')?;
        let text = self.between("[", ']')?;
        let label = Label::new(text.unwrap_or_default(), WIDTH);
        let icon = icon.unwrap_or_default().to_string();
        let kind = match word {
            "group" => Kind::Group { icon, label },
            "service" => Kind::Service { icon, label },
            _ => Kind::Junction,
        };
        self.cursor.skip_spaces();
        let parent = match self.cursor.keyword(&["in"]) {
            Some(_) => {
                let here = self.cursor.clone();
                Some((self.name()?, here))
            }
            None => None,
        };
        if self.item_named.insert(id, self.chart.items.len()).is_some() {
            return Err(here.error(format!("there is already a '{id}'")));
        }
        self.parents.push(parent);
        self.chart.items.push(Item { kind, parent: None });
        Ok(())
    }

    fn name(&mut self) -> Result<&'a str, Error> {
        let name = self.cursor.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok(name)
    }

    /// The text in brackets, if they come next.
    fn between(&mut self, open: &str, close: char) -> Result<Option<&'a str>, Error> {
        let here = self.cursor.clone();
        if !self.cursor.eat(open) {
            return Ok(None);
        }
        let text = self.cursor.until_outside_quotes(close);
        let text = text.ok_or_else(|| here.error(format!("'{open}' is not closed")))?;
        Ok(Some(unquoted(text.trim())))
    }

    /// A service or a junction there is.
    fn known(&mut self) -> Result<usize, Error> {
        let here = self.cursor.clone();
        let name = self.name()?;
        let item = self.item_named.get(name).copied();
        let item = item.filter(|&item| !matches!(self.chart.items[item].kind, Kind::Group { .. }));
        item.ok_or_else(|| here.error(format!("there is no service '{name}'")))
    }

    /// `align row a b c`
    fn align(&mut self) -> Result<(), Error> {
        let here = self.cursor.clone();
        let is_row = match self.cursor.keyword(&["row", "column"]) {
            Some(word) => word == "row",
            None => return Err(here.unexpected()),
        };
        let mut items = Vec::new();
        loop {
            self.cursor.skip_spaces();
            if matches!(self.cursor.peek(), None | Some('\n' | ';')) {
                break;
            }
            items.push(self.known()?);
        }
        self.chart.aligned.push(Aligned { is_row, items });
        Ok(())
    }

    /// `a{group}:R <-[label]-> L:b`
    fn edge(&mut self) -> Result<(), Error> {
        let item = self.known()?;
        let is_group = self.cursor.eat("{group}");
        if !self.cursor.eat(":") {
            return Err(self.cursor.unexpected());
        }
        let mut start = End {
            item,
            side: self.side()?,
            is_group,
            head: Head::None,
        };
        self.cursor.skip_spaces();
        if self.cursor.eat("<") {
            start.head = Head::Arrow;
        }
        let mut label = Label::default();
        if !self.cursor.eat("-") {
            return Err(self.cursor.unexpected());
        }
        if let Some(text) = self.between("[", ']')? {
            label = Label::new(text, WIDTH);
        }
        if !self.cursor.eat("-") {
            return Err(self.cursor.unexpected());
        }
        let head = if self.cursor.eat(">") {
            Head::Arrow
        } else {
            Head::None
        };
        self.cursor.skip_spaces();
        let side = self.side()?;
        if !self.cursor.eat(":") {
            return Err(self.cursor.unexpected());
        }
        let item = self.known()?;
        let is_group = self.cursor.eat("{group}");
        let end = End {
            item,
            side,
            is_group,
            head,
        };
        self.chart.edges.push(Edge {
            ends: [start, end],
            label,
        });
        Ok(())
    }

    fn side(&mut self) -> Result<Side, Error> {
        let sides = [
            ("L", Side::Left),
            ("R", Side::Right),
            ("T", Side::Top),
            ("B", Side::Bottom),
        ];
        let found = sides
            .into_iter()
            .find(|(letter, _)| self.cursor.eat(letter));
        found
            .map(|(_, side)| side)
            .ok_or_else(|| self.cursor.error("a side is L, R, T or B"))
    }

    /// Puts every item in its group, which can come after it in the text.
    fn finish(mut self) -> Result<Architecture, Error> {
        for (index, parent) in self.parents.iter().enumerate() {
            let Some((name, here)) = parent else { continue };
            let group = self.item_named.get(name).copied();
            let group =
                group.filter(|&group| matches!(self.chart.items[group].kind, Kind::Group { .. }));
            let group = group.ok_or_else(|| here.error(format!("there is no group '{name}'")))?;
            self.chart.items[index].parent = Some(group);
        }
        for (index, parent) in self.parents.iter().enumerate() {
            if self.chart.around(index).nth(MAX_DEPTH).is_some() {
                let here = parent.as_ref().map_or(&self.cursor, |(_, here)| here);
                return Err(here.error("groups are too deep in each other"));
            }
        }
        Ok(self.chart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_name_the_sides_they_are_at() {
        let text = "architecture\ngroup g(cloud)[G]\nservice a(disk)[\"A (b)\"] in g\njunction j in g\n\
                    service b\na{group}:R <-[why]-> T:b\nj:L -- B:a\nalign row a j";
        let chart = read(&Source::read(text)).unwrap();
        let [first, second] = &chart.edges[..] else {
            panic!()
        };
        let [a, b] = first.ends;
        assert_eq!(
            (a.item, a.side, a.is_group, a.head),
            (1, Side::Right, true, Head::Arrow)
        );
        assert_eq!(
            (b.item, b.side, b.is_group, b.head),
            (3, Side::Top, false, Head::Arrow)
        );
        assert_eq!(first.label, Label::plain("why"));
        assert_eq!(second.ends.map(|end| end.head), [Head::None; 2]);
        assert_eq!(
            (chart.items[1].parent, chart.items[3].parent),
            (Some(0), None)
        );
        for wrong in [
            "service a in b",
            "group a in b\ngroup b in a",
            "service a\nservice a",
            "service a\na:R -- L:b",
            "service a\na:R - L:a",
            "service a\na:X -- L:a",
            "group a\nalign row a",
        ] {
            let text = format!("architecture\n{wrong}");
            assert!(read(&Source::read(&text)).is_err(), "{wrong}");
        }
    }
}
