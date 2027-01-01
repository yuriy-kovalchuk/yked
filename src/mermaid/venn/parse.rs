//! Reading a Venn diagram's text.

use super::{Region, Venn};
use crate::mermaid::Error;
use crate::mermaid::palette::Palette;
use crate::mermaid::source::{Cursor, Source, unquoted};
use crate::mermaid::svg::Style;

/// More circles than this can't be told apart.
const MAX_SETS: usize = 24;
const MAX_UNIONS: usize = 100;
const MAX_TEXTS: usize = 400;

pub fn read(source: &Source) -> Result<Venn, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        names: Vec::new(),
        texts: Vec::new(),
        last: None,
        venn: Venn {
            title: None,
            sets: Vec::new(),
            unions: Vec::new(),
            palette: Palette::read(&source.config),
        },
    };
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            return Ok(reader.venn);
        }
        reader.statement()?;
        let Venn { sets, unions, .. } = &reader.venn;
        let is_large = sets.len() > MAX_SETS || unions.len() > MAX_UNIONS;
        if is_large || reader.texts.len() > MAX_TEXTS {
            return Err(Error::TooLarge);
        }
    }
}

/// A region by its place in the sets or in the unions.
#[derive(Debug, Clone, Copy)]
enum Place {
    Set(usize),
    Union(usize),
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    venn: Venn,
    /// The name of each set.
    names: Vec<&'a str>,
    /// The name of each text, where it is, and its place there.
    texts: Vec<(&'a str, Place, usize)>,
    /// The region the texts that come next are in.
    last: Option<Place>,
}

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.skips_description() {
            return Ok(());
        }
        let here = self.cursor.clone();
        match self
            .cursor
            .keyword(&["title", "set", "union", "text", "style"])
        {
            Some("title") => {
                let title = unquoted(self.cursor.line()).to_string();
                self.venn.title = Some(title);
                return Ok(());
            }
            Some("set") => {
                let name = self.name()?;
                if self.names.contains(&name) {
                    return Err(here.error(format!("there is already a set '{name}'")));
                }
                self.names.push(name);
                let index = self.venn.sets.len();
                let set = self.region(vec![index], name, 10.0)?;
                self.venn.sets.push(set);
                self.last = Some(Place::Set(index));
            }
            Some("union") => {
                let sets = self.sets()?;
                if sets.len() < 2 {
                    return Err(here.error("a union is of two sets or more"));
                }
                let size = 10.0 / (sets.len() * sets.len()) as f32;
                let union = self.region(sets, "", size)?;
                self.last = Some(Place::Union(self.venn.unions.len()));
                self.venn.unions.push(union);
            }
            Some("text") => {
                let place = self
                    .last
                    .ok_or_else(|| here.error("a text is in a set or a union"))?;
                let name = self.name()?;
                let label = self.label()?.unwrap_or(name).to_string();
                let texts = &mut self.at(place).texts;
                texts.push((label, Style::default()));
                let index = texts.len() - 1;
                self.texts.push((name, place, index));
            }
            Some(_) => return self.style(),
            None => return Err(here.unexpected()),
        }
        self.cursor.skip_spaces();
        match self.cursor.peek() {
            None | Some('\n' | ';') => Ok(()),
            _ => Err(self.cursor.unexpected()),
        }
    }

    fn at(&mut self, place: Place) -> &mut Region {
        match place {
            Place::Set(index) => &mut self.venn.sets[index],
            Place::Union(index) => &mut self.venn.unions[index],
        }
    }

    fn name(&mut self) -> Result<&'a str, Error> {
        let name = self.cursor.quoted();
        let name = name.unwrap_or_else(|| self.cursor.name());
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        Ok(name)
    }

    /// `A, B`, sets there are
    fn sets(&mut self) -> Result<Vec<usize>, Error> {
        let mut sets = Vec::new();
        loop {
            self.cursor.skip_spaces();
            let here = self.cursor.clone();
            let name = self.name()?;
            let set = self.names.iter().position(|other| *other == name);
            sets.push(set.ok_or_else(|| here.error(format!("there is no set '{name}'")))?);
            self.cursor.skip_spaces();
            if !self.cursor.eat(",") {
                sets.sort_unstable();
                sets.dedup();
                return Ok(sets);
            }
        }
    }

    /// `["Text"]`
    fn label(&mut self) -> Result<Option<&'a str>, Error> {
        let here = self.cursor.clone();
        if !self.cursor.eat("[") {
            return Ok(None);
        }
        let text = self.cursor.until_outside_quotes(']');
        let text = text.ok_or_else(|| here.error("'[' is not closed"))?;
        Ok(Some(unquoted(text.trim())))
    }

    /// The rest of a set or a union: `["Label"]:20`
    fn region(&mut self, sets: Vec<usize>, name: &str, size: f32) -> Result<Region, Error> {
        let label = self.label()?.unwrap_or(name).to_string();
        let mut size = size;
        if self.cursor.eat(":") {
            self.cursor.skip_spaces();
            let here = self.cursor.clone();
            let number = self.cursor.take_while(|c| c.is_ascii_digit() || c == '.');
            let number = number
                .parse()
                .ok()
                .filter(|size: &f32| size.is_finite() && *size > 0.0);
            size = number.ok_or_else(|| here.error("a size is a number over 0"))?;
        }
        Ok(Region {
            sets,
            label,
            size,
            texts: Vec::new(),
            style: Style::default(),
        })
    }

    /// `style A,B color:#333`
    fn style(&mut self) -> Result<(), Error> {
        let mut ahead = self.cursor.clone();
        let name = self.name()?;
        let text = self
            .texts
            .iter()
            .rev()
            .find(|(other, ..)| *other == name)
            .copied();
        let is_set = self.names.contains(&name);
        if let (Some((_, place, index)), false) = (text, is_set) {
            let style = Style::read(self.cursor.line());
            self.at(place).texts[index].1 = style;
            return Ok(());
        }
        std::mem::swap(&mut self.cursor, &mut ahead);
        let sets = self.sets()?;
        let style = Style::read(self.cursor.line());
        let Venn {
            sets: all, unions, ..
        } = &mut self.venn;
        let regions = all.iter_mut().chain(unions);
        for region in regions.filter(|region| region.sets == sets) {
            region.style = std::mem::take(&mut region.style).with(&style);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_unions_and_texts_are_read() {
        let text = "venn\ntitle \"T\"\nset A[\"Alpha\"]:20\n  text T1[\"One\"]\nset \"B c\"\n\
                    union \"B c\", A[\"Both\"]:3\n  text Two\nstyle A, \"B c\" color:red\nstyle T1 color:blue";
        let venn = read(&Source::read(text)).unwrap();
        assert_eq!(venn.title.as_deref(), Some("T"));
        let [a, b] = &venn.sets[..] else { panic!() };
        assert_eq!(
            (&*a.label, a.size, &*b.label, b.size),
            ("Alpha", 20.0, "B c", 10.0)
        );
        assert_eq!(a.texts[0].1.color.as_deref(), Some("blue"));
        let union = &venn.unions[0];
        assert_eq!((&union.sets[..], union.size), (&[0, 1][..], 3.0));
        assert_eq!(
            (&*union.texts[0].0, union.style.color.as_deref()),
            ("Two", Some("red"))
        );
        for wrong in [
            "union A,B",
            "set A\nset A",
            "text x",
            "set A:0",
            "set A\nunion A",
            "x",
        ] {
            assert!(
                read(&Source::read(&format!("venn\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
