//! Packet diagrams: the fields of a packet or a register, bit by bit, in rows.

use std::collections::HashMap;
use std::rc::Rc;

use super::geometry::{Point, Rect};
use super::label::Label;
use super::source::{Source, first_word, unquoted};
use super::svg::{Colors, Style, Svg};
use super::{Diagram, Drawing, Error};

/// The width of a row of 32 bits; the bits of other rows are as wide as theirs.
const BIT: f32 = 38.0;
const PADDING: f32 = 8.0;
/// The room of the bits' numbers over a row.
const NUMBERS: f32 = 22.0;
const MAX_ROWS: u32 = 1000;

#[derive(Debug)]
pub struct Packet {
    title: Option<String>,
    fields: Vec<Field>,
    row: u32,
    shows_bits: bool,
    /// Whether rows have their highest bit on the left.
    is_mirrored: bool,
}

#[derive(Debug, PartialEq)]
struct Field {
    name: String,
    /// Its first bit and the one after its last.
    start: u32,
    end: u32,
}

pub fn read(source: &Source) -> Result<Packet, Error> {
    let config = &source.config;
    let row = config.number("packet.bitsPerRow").unwrap_or(32.0);
    let mut packet = Packet {
        title: None,
        fields: Vec::new(),
        row: row.clamp(1.0, 128.0) as u32,
        shows_bits: config.is("packet.showBits", true),
        is_mirrored: config.get("packet.bitOrder") == Some("descending"),
    };
    let mut cursor = source.cursor();
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            break;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let line = cursor.line();
        if let ("title", title) = first_word(line) {
            packet.title = Some(title.to_string());
            continue;
        }
        let (bits, name) = line.split_once(':').ok_or_else(|| here.unexpected())?;
        let next = packet.fields.last().map_or(0, |field| field.end);
        let (start, end) = range(bits.trim(), next).ok_or_else(|| here.unexpected())?;
        if start != next {
            return Err(here.error(format!("this field has to start at bit {next}")));
        }
        if end <= start {
            return Err(here.error("a field ends after it starts"));
        }
        if end > MAX_ROWS * packet.row {
            return Err(Error::TooLarge);
        }
        packet.fields.push(Field {
            name: unquoted(name.trim()).to_string(),
            start,
            end,
        });
    }
    Ok(packet)
}

/// The bits of `0-7`, `8` and `+16`, which follows `next`; up to the one after the last.
fn range(text: &str, next: u32) -> Option<(u32, u32)> {
    if let Some(count) = text.strip_prefix('+') {
        let count: u32 = count.trim().parse().ok()?;
        return Some((next, next.checked_add(count)?));
    }
    let (start, end) = text.split_once('-').unwrap_or((text, text));
    let end: u32 = end.trim().parse().ok()?;
    Some((start.trim().parse().ok()?, end.checked_add(1)?))
}

/// The part of a field that is in one row.
struct Cell<'a> {
    name: &'a str,
    start: u32,
    end: u32,
}

impl Packet {
    fn rows(&self) -> Vec<Vec<Cell<'_>>> {
        let count = self
            .fields
            .last()
            .map_or(0, |field| field.end.div_ceil(self.row));
        let mut rows: Vec<Vec<Cell>> = (0..count).map(|_| Vec::new()).collect();
        for field in &self.fields {
            let mut start = field.start;
            while start < field.end {
                let row = start / self.row;
                let end = field.end.min((row + 1) * self.row);
                let name = &field.name;
                rows[row as usize].push(Cell { name, start, end });
                start = end;
            }
        }
        rows
    }
}

impl Diagram for Packet {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let mut svg = Svg::default();
        let style = Style::filled(colors.node, colors.node_line);
        let mut y = 0.0;
        // a field that goes on for many rows has one text in all that are as wide
        let mut texts: HashMap<(&str, u32), Rc<Label>> = HashMap::new();
        for (row, cells) in self.rows().iter().enumerate() {
            let first = row as u32 * self.row;
            let labels: Vec<Rc<Label>> = cells
                .iter()
                .map(|cell| {
                    let bits = cell.end - cell.start;
                    let text = texts.entry((cell.name, bits)).or_insert_with(|| {
                        let room = bits as f32 * BIT - 2.0 * PADDING;
                        Rc::new(Label::new(cell.name, room.max(BIT - 4.0)))
                    });
                    text.clone()
                })
                .collect();
            let tallest = labels
                .iter()
                .map(|label| label.size.height)
                .fold(0.0, f32::max);
            let height = tallest.max(21.0) + 2.0 * PADDING;
            let top = y + if self.shows_bits { NUMBERS } else { 0.0 };
            for (cell, label) in cells.iter().zip(&labels) {
                let (from, to) = (cell.start - first, cell.end - first);
                let (from, to) = match self.is_mirrored {
                    true => (self.row - to, self.row - from),
                    false => (from, to),
                };
                let (left, right) = (from as f32 * BIT, to as f32 * BIT);
                let rect = Rect::new(left, top, right - left, height);
                svg.block(label, rect, &style, colors);
                if self.shows_bits {
                    self.draw_bits(&mut svg, cell, rect, colors);
                }
            }
            y = top + height + if self.shows_bits { 4.0 } else { PADDING };
        }
        let bounds = Rect::new(0.0, 0.0, self.row as f32 * BIT, y.max(1.0));
        Ok(svg.finish(bounds, colors))
    }
}

impl Packet {
    /// The numbers of a cell's first and last bit over its corners, or of its only one.
    fn draw_bits(&self, svg: &mut Svg, cell: &Cell, rect: Rect, colors: &Colors) {
        let (low, high) = (cell.start, cell.end - 1);
        let ends = if self.is_mirrored {
            [high, low]
        } else {
            [low, high]
        };
        let y = rect.y - NUMBERS / 2.0;
        let color = colors.line.to_string();
        if low == high {
            let at = Point::new(rect.center().x, y);
            svg.label(&Label::plain(&low.to_string()), at, &color);
            return;
        }
        let [left, right] = ends.map(|bit| Label::plain(&bit.to_string()));
        let half = |label: &Label| label.size.width / 2.0 + 2.0;
        svg.label(&left, Point::new(rect.x + half(&left), y), &color);
        svg.label(&right, Point::new(rect.right() - half(&right), y), &color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_follow_each_other_and_go_on_in_the_next_row() {
        let text = "packet\ntitle T\n0-15: \"a\"\n16: \"b: c\"\n+31: d";
        let packet = read(&Source::read(text)).unwrap();
        let bits: Vec<_> = packet
            .fields
            .iter()
            .map(|f| (&*f.name, f.start, f.end))
            .collect();
        assert_eq!(bits, [("a", 0, 16), ("b: c", 16, 17), ("d", 17, 48)]);
        let rows = packet.rows();
        let cells: Vec<_> = rows[1].iter().map(|cell| (cell.start, cell.end)).collect();
        assert_eq!((rows.len(), &cells[..]), (2, &[(32, 48)][..]));
        for wrong in ["2-4: x", "0-: x", "x", "+0: x", "-1: x", "+4294967295: x"] {
            let error = read(&Source::read(&format!("packet\n{wrong}"))).unwrap_err();
            let is_told = matches!(error, Error::Invalid { line: 2, .. } | Error::TooLarge);
            assert!(is_told, "{wrong}: {error:?}");
        }
    }
}
