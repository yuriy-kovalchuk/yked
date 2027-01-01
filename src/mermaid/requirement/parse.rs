//! Reading a requirement diagram's text.

use super::Entry;
use crate::mermaid::Error;
use crate::mermaid::chart::table::Table;
use crate::mermaid::chart::{Builder, Chart, Grid, Line, Link, Target};
use crate::mermaid::label::Label;
use crate::mermaid::source::{Cursor, Source, unquoted};
use crate::mermaid::svg::Head;

/// What can be declared, and what it is called in the drawing.
const KINDS: [(&str, &str); 7] = [
    ("requirement", "Requirement"),
    ("functionalRequirement", "Functional Requirement"),
    ("interfaceRequirement", "Interface Requirement"),
    ("performanceRequirement", "Performance Requirement"),
    ("physicalRequirement", "Physical Requirement"),
    ("designConstraint", "Design Constraint"),
    ("element", "Element"),
];

/// What can be said of one, in small letters, and the word it is shown after.
const FACTS: [(&str, &str); 6] = [
    ("id", "ID"),
    ("text", "Text"),
    ("risk", "Risk"),
    ("verifymethod", "Verification"),
    ("type", "Type"),
    ("docref", "Doc Ref"),
];

const RELATIONS: [&str; 7] = [
    "contains",
    "copies",
    "derives",
    "satisfies",
    "verifies",
    "refines",
    "traces",
];

pub fn read(source: &Source) -> Result<Chart<Table>, Error> {
    let mut chart = Builder::<Entry>::new();
    chart.grid = Grid::read(&source.config)?;
    let mut cursor = source.cursor();
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            return Ok(chart.finish());
        }
        if chart.reads_common(&mut cursor) {
            continue;
        }
        let kinds = KINDS.map(|(word, _)| word);
        match cursor.keyword(&kinds) {
            Some(word) => {
                let (_, kind) = KINDS
                    .into_iter()
                    .find(|(other, _)| *other == word)
                    .expect("one");
                declaration(kind, &mut cursor, &mut chart)?;
            }
            None => relation(&mut cursor, &mut chart)?,
        }
        chart.check()?;
    }
}

/// `name:::class { id: 1 ... }`
fn declaration(
    kind: &'static str,
    cursor: &mut Cursor,
    chart: &mut Builder<Entry>,
) -> Result<(), Error> {
    let entry = named(cursor, chart)?;
    chart.draft(entry).kind = kind;
    cursor.take_while(char::is_whitespace);
    let open = cursor.clone();
    if !cursor.eat("{") {
        return Err(cursor.unexpected());
    }
    loop {
        cursor.take_while(char::is_whitespace);
        if cursor.eat("}") {
            return Ok(());
        }
        if cursor.is_done() {
            return Err(open.error("'{' is not closed"));
        }
        let here = cursor.clone();
        let (word, text) = cursor
            .line()
            .split_once(':')
            .ok_or_else(|| here.unexpected())?;
        let word = word.trim().to_ascii_lowercase();
        let fact = FACTS.into_iter().find(|(other, _)| *other == word);
        let (_, shown) = fact.ok_or_else(|| here.unexpected())?;
        let text = markdown(unquoted(text.trim()));
        chart.draft(entry).facts.push((shown, text));
    }
}

/// `a - satisfies -> b`, `b <- satisfies - a`, or `a:::class`
fn relation(cursor: &mut Cursor, chart: &mut Builder<Entry>) -> Result<(), Error> {
    let first = named(cursor, chart)?;
    cursor.skip_spaces();
    if matches!(cursor.peek(), None | Some('\n')) {
        return Ok(());
    }
    let is_back = cursor.eat("<-");
    if !is_back && !cursor.eat("-") {
        return Err(cursor.unexpected());
    }
    cursor.skip_spaces();
    let here = cursor.clone();
    let word = cursor.take_while(|c| c.is_ascii_alphabetic());
    if !RELATIONS.contains(&word) {
        return Err(here.unexpected());
    }
    cursor.skip_spaces();
    if !cursor.eat(if is_back { "-" } else { "->" }) {
        return Err(cursor.unexpected());
    }
    cursor.skip_spaces();
    let second = named(cursor, chart)?;
    let (from, to) = if is_back {
        (second, first)
    } else {
        (first, second)
    };
    let is_whole = word == "contains";
    chart.link(Link {
        line: if is_whole { Line::Solid } else { Line::Dotted },
        start: if is_whole { Head::Ring } else { Head::None },
        end: if is_whole { Head::None } else { Head::Open },
        label: Label::plain(&format!("«{word}»")),
        ..Link::new(Target::Node(from), Target::Node(to))
    });
    Ok(())
}

/// The requirement or element that is named next, with the classes after it.
fn named(cursor: &mut Cursor, chart: &mut Builder<Entry>) -> Result<usize, Error> {
    let name = match cursor.quoted() {
        Some(name) => markdown(name),
        None => cursor.name().to_string(),
    };
    if name.is_empty() {
        return Err(cursor.unexpected());
    }
    let entry = chart.item(&name);
    if cursor.eat(":::") {
        let classes = cursor.take_while(|c| !c.is_whitespace() && c != '{');
        chart.styles.give(&name, classes);
    }
    Ok(entry)
}

/// `text` as a label reads Markdown, when it has any.
fn markdown(text: &str) -> String {
    let has_any = text.contains("**") || text.contains("__") || text.matches('*').count() > 1;
    if has_any {
        format!("`{text}`")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_go_both_ways_and_what_is_wrong_is_told() {
        let text = "requirementDiagram\nrequirement a {\nid: 1\ntext: \"x: y\"\n}\n\
                    element b {\ndocRef: z\n}\na <- copies - b\nb - contains -> a";
        let chart = read(&Source::read(text)).unwrap();
        let ends: Vec<_> = chart
            .links
            .iter()
            .map(|link| (link.from, link.to))
            .collect();
        let (a, b) = (Target::Node(0), Target::Node(1));
        assert_eq!(ends, [(b, a), (b, a)]);
        assert_eq!(chart.links[1].line, Line::Solid);
        for wrong in [
            "a - likes -> b",
            "a - copies b",
            "element c {",
            "element c {\nx: 1\n}",
        ] {
            assert!(read(&Source::read(&format!("requirementDiagram\n{wrong}"))).is_err());
        }
    }
}
