//! Tree views: folders and files under each other, as `tree` prints them.

use super::geometry::{Point, Rect};
use super::label::{LINE_HEIGHT, Label};
use super::nesting::Nesting;
use super::source::{Cursor, Source};
use super::svg::{Align, Colors, Style, Svg};
use super::{Diagram, Drawing, Error};

const ROW: f32 = LINE_HEIGHT + 5.0;
/// From a row's start to the line that goes down to what is in it.
const STEM: f32 = 8.0;

#[derive(Debug)]
pub struct TreeView {
    rows: Vec<Row>,
    /// How much further right a row is than the one it is in.
    indent: f32,
}

#[derive(Debug)]
struct Row {
    name: Label,
    comment: Label,
    is_marked: bool,
    parent: Option<usize>,
    depth: usize,
}

pub fn read(source: &Source) -> Result<TreeView, Error> {
    let indent = source.config.number("treeView.rowIndent").unwrap_or(24.0);
    let mut tree = TreeView {
        rows: Vec::new(),
        indent: indent.clamp(20.0, 200.0),
    };
    let mut nesting = Nesting::default();
    let mut cursor = source.cursor();
    while !cursor.is_done() {
        // the lines somebody drew before a name are as good as spaces
        let before = cursor.take_while(|c| {
            c != '\n' && (c.is_whitespace() || matches!(c, '\u{2500}'..='\u{257f}'))
        });
        if cursor.eat("\n") {
            continue;
        }
        let parent = nesting.place(before.chars().count(), tree.rows.len());
        let mut row = row(&mut cursor)?;
        (row.parent, row.depth) = (parent, nesting.depth());
        tree.rows.push(row);
    }
    Ok(tree)
}

/// `App.tsx :::highlight icon(logos:react) ## main component`
fn row(cursor: &mut Cursor) -> Result<Row, Error> {
    let name = match cursor.quoted() {
        Some(name) => name,
        None => {
            let rest = cursor.rest().split('\n').next().unwrap_or_default();
            let marks = [":::", " icon(", " ##", "\t##"];
            let ends = marks.iter().filter_map(|mark| rest.find(mark));
            cursor.take(ends.min().unwrap_or(rest.len())).trim()
        }
    };
    let mut row = Row {
        name: Label::plain(name),
        comment: Label::default(),
        is_marked: false,
        parent: None,
        depth: 0,
    };
    loop {
        cursor.skip_spaces();
        if matches!(cursor.peek(), None | Some('\n')) {
            return Ok(row);
        }
        if cursor.eat(":::") {
            row.is_marked |= cursor.take_while(|c| !c.is_whitespace()) == "highlight";
        } else if cursor.eat("icon(") {
            // icons are in packs from the net, which a picture does not have
            let here = cursor.clone();
            let icon = cursor.take_while(|c| !matches!(c, ')' | '\n'));
            if !cursor.eat(")") {
                return Err(here.error(format!("'icon({icon}' is not closed")));
            }
        } else if cursor.eat("##") {
            row.comment = Label::plain(cursor.line());
        } else {
            return Err(cursor.unexpected());
        }
    }
}

impl Diagram for TreeView {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let line = Style::line(colors.group_line, 1.0);
        let left = |row: &Row| row.depth as f32 * self.indent;
        // comments stand under each other
        let ends = self.rows.iter().map(|row| left(row) + row.name.size.width);
        let comments = ends.fold(0.0, f32::max) + 24.0;
        let mut bounds = Rect::new(0.0, 0.0, 40.0, ROW * self.rows.len().max(1) as f32);
        for (index, row) in self.rows.iter().enumerate() {
            let at = Point::new(left(row), index as f32 * ROW + (ROW - LINE_HEIGHT) / 2.0);
            let middle = at.y + LINE_HEIGHT / 2.0;
            if let Some(parent) = row.parent {
                let x = left(&self.rows[parent]) + STEM;
                let top = (parent + 1) as f32 * ROW;
                let corner = Point::new(x, middle);
                let end = Point::new(at.x - 4.0, middle);
                svg.polyline(&[Point::new(x, top), corner, end], &line);
            }
            let size = row.name.size;
            if row.is_marked {
                let back = Rect::new(at.x - 4.0, at.y - 1.0, size.width + 8.0, LINE_HEIGHT + 2.0);
                svg.rect(back, 3.0, &Style::filled(colors.note, colors.note_line));
            }
            svg.text(&row.name, at, Align::Start, &colors.text.to_string());
            let comment = Point::new(comments, at.y);
            svg.text(
                &row.comment,
                comment,
                Align::Start,
                &colors.line.to_string(),
            );
            bounds = bounds.with(Rect::new(at.x, at.y, size.width, 1.0));
            if !row.comment.is_empty() {
                bounds = bounds.with(Rect::new(comments, at.y, row.comment.size.width, 1.0));
            }
        }
        Ok(svg.finish(bounds, colors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<(String, Option<usize>)> {
        let tree = read(&Source::read(text)).unwrap();
        let name = |row: &Row| {
            row.name
                .lines
                .iter()
                .flatten()
                .map(|run| &*run.text)
                .collect()
        };
        tree.rows
            .iter()
            .map(|row| (name(row), row.parent))
            .collect()
    }

    #[test]
    fn drawn_lines_and_spaces_make_the_same_tree() {
        let drawn =
            "treeView\n├── src/\n│   ├── a b.ts ## why\n│   └── \"c ## d\"\n└── e :::highlight";
        let spaced = "treeView\n  src/\n    a b.ts icon(x:y)\n    \"c ## d\"\n  e";
        let expected = [
            ("src/", None),
            ("a b.ts", Some(0)),
            ("c ## d", Some(0)),
            ("e", None),
        ];
        let expected = expected.map(|(name, parent)| (name.to_string(), parent));
        assert_eq!(rows(drawn), expected);
        assert_eq!(rows(spaced), expected);
    }
}
