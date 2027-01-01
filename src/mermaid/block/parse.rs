//! Reading a block diagram's text, in which spaces divide blocks as line ends do.

use std::collections::HashMap;

use super::arrow::{Arrow, Ways};
use super::{Block, Blocks, Body, Group};
use crate::mermaid::Error;
use crate::mermaid::chart::shape::Shape;
use crate::mermaid::chart::styles::Styles;
use crate::mermaid::chart::written::{arrow, bracketed};
use crate::mermaid::chart::{Ground, Link, MAX_DEPTH, MAX_LINKS, MAX_NODES, Shaped, Target};
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, unquoted};

/// More columns than this can't be read.
const MAX_COLUMNS: usize = 200;

pub fn read(source: &Source) -> Result<Blocks, Error> {
    let mut reader = Reader {
        cursor: source.cursor(),
        blocks: Vec::new(),
        ids: Vec::new(),
        block_named: HashMap::new(),
        open: vec![0],
        links: Vec::new(),
        styles: Styles::default(),
    };
    reader.add(None, 1, Body::Group(Group::default()));
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
        let is_deep = reader.open.len() > MAX_DEPTH;
        if is_deep || reader.blocks.len() > MAX_NODES || reader.links.len() > MAX_LINKS {
            return Err(Error::TooLarge);
        }
    }
    if reader.open.len() > 1 {
        return Err(reader.cursor.error("a block has no 'end'"));
    }
    Ok(reader.finish())
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    blocks: Vec<Block>,
    ids: Vec<Option<String>>,
    block_named: HashMap<String, usize>,
    /// The blocks the text is in, the innermost last.
    open: Vec<usize>,
    links: Vec<Link>,
    styles: Styles,
}

impl Reader<'_> {
    fn statement(&mut self) -> Result<(), Error> {
        let mut ahead = self.cursor.clone();
        let word = ahead.name();
        let is_alone = matches!(ahead.peek(), None | Some(' ' | '\t' | '\r' | '\n' | ';'));
        match word {
            "columns" if is_alone => {
                self.cursor = ahead;
                return self.columns();
            }
            "end" if is_alone => {
                if self.open.len() == 1 {
                    return Err(self.cursor.error("'end' without a block"));
                }
                self.cursor = ahead;
                self.open.pop();
            }
            "space" if is_alone || ahead.peek() == Some(':') => {
                self.cursor = ahead;
                let span = self.span()?;
                self.add(None, span, Body::Space);
            }
            "block" if is_alone || ahead.peek() == Some(':') => {
                self.cursor = ahead;
                self.open_block()?;
            }
            "classDef" | "class" | "style" if is_alone => {
                self.cursor = ahead;
                let text = self.cursor.directive();
                match word {
                    "classDef" => self.styles.define(text),
                    "class" => self.styles.classify(text),
                    _ => self.styles.style(text),
                }
            }
            _ => {
                if !self.cursor.skips_description() {
                    self.chain()?;
                }
            }
        }
        Ok(())
    }

    fn columns(&mut self) -> Result<(), Error> {
        self.cursor.skip_spaces();
        let here = self.cursor.clone();
        let count = match self.cursor.take_while(|c| c.is_ascii_alphanumeric()) {
            "auto" => None,
            number => {
                let count = number
                    .parse()
                    .ok()
                    .filter(|count| (1..=MAX_COLUMNS).contains(count));
                Some(count.ok_or_else(|| here.error("the columns are a number"))?)
            }
        };
        self.group(self.open[self.open.len() - 1]).columns = count;
        Ok(())
    }

    /// `:2`, the columns something takes; 1 without it.
    fn span(&mut self) -> Result<usize, Error> {
        let mut ahead = self.cursor.clone();
        if !ahead.eat(":") || !ahead.peek().is_some_and(|c| c.is_ascii_digit()) {
            return Ok(1);
        }
        let number = ahead.take_while(|c| c.is_ascii_digit());
        let span = number
            .parse()
            .ok()
            .filter(|span| (1..=MAX_COLUMNS).contains(span));
        let span = span.ok_or_else(|| self.cursor.error("a block takes 1 column or more"))?;
        self.cursor = ahead;
        Ok(span)
    }

    /// The rest of `block`, `block:id` or `block:id["Title"]:2`, up to what is in it.
    fn open_block(&mut self) -> Result<(), Error> {
        let mut span = self.span()?;
        let mut id = None;
        if self.cursor.eat(":") {
            let name = self.cursor.name();
            if name.is_empty() {
                return Err(self.cursor.unexpected());
            }
            id = Some(name.to_string());
        }
        let title = bracketed(&mut self.cursor).map(|(text, _)| Label::new(&text, WRAP_WIDTH));
        if span == 1 {
            span = self.span()?;
        }
        let group = Group {
            title: title.unwrap_or_default(),
            ..Group::default()
        };
        let block = self.add(id, span, Body::Group(group));
        self.open.push(block);
        Ok(())
    }

    /// Puts a block after the others in the innermost one.
    fn add(&mut self, id: Option<String>, span: usize, body: Body) -> usize {
        let index = self.blocks.len();
        if index > 0 {
            self.group(self.open[self.open.len() - 1])
                .children
                .push(index);
        }
        if let Some(id) = &id {
            self.block_named.entry(id.clone()).or_insert(index);
        }
        self.blocks.push(Block { span, body });
        self.ids.push(id);
        index
    }

    fn group(&mut self, index: usize) -> &mut Group {
        match &mut self.blocks[index].body {
            Body::Group(group) => group,
            _ => unreachable!("only blocks around others are opened"),
        }
    }

    /// `A["Text"]:2 --> B`
    fn chain(&mut self) -> Result<(), Error> {
        let mut from = self.block()?;
        loop {
            self.cursor.skip_spaces();
            let here = self.cursor.clone();
            let Some(written) = arrow(&mut self.cursor)? else {
                self.cursor = here;
                return Ok(());
            };
            self.cursor.skip_spaces();
            let to = self.block()?;
            self.links.push(Link {
                line: written.line,
                start: written.start,
                end: written.end,
                label: Label::new(&written.text, WRAP_WIDTH),
                ..Link::new(Target::Node(from), Target::Node(to))
            });
            from = to;
        }
    }

    /// The block that is named next, which is new unless its name is known.
    fn block(&mut self) -> Result<usize, Error> {
        let here = self.cursor.clone();
        let id = self.cursor.name().to_string();
        if id.is_empty() {
            return Err(here.unexpected());
        }
        let body = self.body()?;
        let span = self.span()?;
        if self.cursor.eat(":::") {
            let class = self.cursor.name();
            self.styles.give(&id, class);
        }
        if let Some(&known) = self.block_named.get(&id) {
            let block = &mut self.blocks[known];
            if let (Some(body), false) = (body, matches!(block.body, Body::Group(_))) {
                block.body = body;
            }
            block.span = block.span.max(span);
            return Ok(known);
        }
        let body = body.unwrap_or_else(|| shaped(&id, "rect"));
        Ok(self.add(Some(id), span, body))
    }

    /// What a block's brackets say it is: `("text")` or `<["text"]>(right, down)`.
    fn body(&mut self) -> Result<Option<Body>, Error> {
        let here = self.cursor.clone();
        if self.cursor.eat("<[") {
            let label = self.cursor.until("]>");
            let label = label.ok_or_else(|| here.error("'<[' is not closed"))?;
            self.cursor.skip_spaces();
            let ways = self
                .cursor
                .eat("(")
                .then(|| self.cursor.until(")"))
                .flatten();
            let ways = ways.ok_or_else(|| here.error("an arrow has its ways in '(' and ')'"))?;
            return Ok(Some(Body::Arrow(Arrow {
                label: Label::new(unquoted(label.trim()), WRAP_WIDTH),
                ways: Ways::read(ways),
                ..Arrow::default()
            })));
        }
        Ok(bracketed(&mut self.cursor).map(|(text, shape)| shaped(&text, shape)))
    }

    /// The diagram, with classes and styles put on what they name.
    fn finish(self) -> Blocks {
        let mut blocks = self.blocks;
        for (block, id) in blocks.iter_mut().zip(&self.ids) {
            let Some(id) = id else { continue };
            let style = self.styles.of(id);
            match &mut block.body {
                Body::Space => {}
                Body::Shape(shape) => {
                    shape.label = style.dress(std::mem::take(&mut shape.label));
                    shape.style = style;
                }
                Body::Arrow(arrow) => arrow.style = style,
                Body::Group(group) => group.style = style,
            }
        }
        Blocks {
            blocks,
            links: self.links,
        }
    }
}

fn shaped(text: &str, shape: &str) -> Body {
    let shape = Shape::named(shape).expect("a shape there is");
    let label = Label::new(text, WRAP_WIDTH);
    Body::Shape(Shaped::new(
        label,
        shape,
        Ground::Node,
        Default::default(),
        None,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_where_they_are_first_named() {
        let text = "block\n  columns 2\n  a(\"x\"):2 b<[\"go\"]>(right, down)\n  block:g\n    c\n  end\n\
                    a-- \"why\" -->c\n  a --> spaces\n  style a fill:#f96\n  block\n  d\n  end";
        let read = read(&Source::read(text)).unwrap();
        let children = |index: usize| match &read.blocks[index].body {
            Body::Group(group) => group.children.clone(),
            _ => panic!("{index}"),
        };
        assert_eq!(children(0), [1, 2, 3, 5, 6]);
        assert_eq!((children(3), children(6)), (vec![4], vec![7]));
        assert_eq!(read.blocks[1].span, 2);
        let Body::Shape(a) = &read.blocks[1].body else {
            panic!()
        };
        assert_eq!(a.style.fill.as_deref(), Some("#f96"));
        let Body::Arrow(b) = &read.blocks[2].body else {
            panic!()
        };
        assert!(b.ways.right && b.ways.down && !b.ways.up && !b.ways.left);
        let ends: Vec<_> = read.links.iter().map(|link| (link.from, link.to)).collect();
        let to = |to: usize| (Target::Node(1), Target::Node(to));
        assert_eq!(ends, [to(4), to(5)]);
        for wrong in ["end", "block\na", "columns x", "a:0", "a -->", "a<[x]>"] {
            assert!(
                super::read(&Source::read(&format!("block\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
