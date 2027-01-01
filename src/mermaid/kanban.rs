//! Kanban boards: columns of cards, a card with its ticket and who has it.

use super::geometry::{Point, Rect, Size};
use super::label::{LINE_HEIGHT, Label};
use super::nesting::Nesting;
use super::palette::Palette;
use super::source::{Cursor, Source, settings, unquoted};
use super::svg::{Align, Colors, Style, Svg};
use super::{Diagram, Drawing, Error};

const WIDTH: f32 = 220.0;
const PADDING: f32 = 10.0;
const GAP: f32 = 10.0;

#[derive(Debug)]
pub struct Kanban {
    columns: Vec<Column>,
    palette: Palette,
}

#[derive(Debug)]
struct Column {
    name: Label,
    cards: Vec<Card>,
}

#[derive(Debug)]
struct Card {
    text: Label,
    ticket: String,
    assigned: String,
    priority: String,
}

pub fn read(source: &Source) -> Result<Kanban, Error> {
    let mut board = Kanban {
        columns: Vec::new(),
        palette: Palette::read(&source.config),
    };
    let mut nesting = Nesting::default();
    let mut cursor = source.cursor();
    let mut count = 0;
    while !cursor.is_done() {
        let indent = cursor.take_while(|c| matches!(c, ' ' | '\t' | '\r')).len();
        if cursor.eat("\n") {
            continue;
        }
        // icons and classes are for a page's style sheets
        if cursor.rest().starts_with("::") {
            cursor.line();
            continue;
        }
        nesting.place(indent, count);
        count += 1;
        let (text, data) = item(&mut cursor)?;
        let text = Label::new(text, WIDTH - 4.0 * PADDING);
        let column = match board.columns.last_mut() {
            Some(column) if nesting.depth() > 0 => column,
            _ => {
                let (name, cards) = (text, Vec::new());
                board.columns.push(Column { name, cards });
                continue;
            }
        };
        let of = |name: &str| {
            let found = data.iter().find(|(other, _)| other == name);
            found.map(|(_, value)| value.clone()).unwrap_or_default()
        };
        column.cards.push(Card {
            text,
            ticket: of("ticket"),
            assigned: of("assigned"),
            priority: of("priority"),
        });
    }
    Ok(board)
}

/// What is said about a card: names and values.
type Data = Vec<(String, String)>;

/// `id[text]@{ ticket: x }`, `[text]` or only a text, up to the end of the line.
fn item<'a>(cursor: &mut Cursor<'a>) -> Result<(&'a str, Data), Error> {
    let here = cursor.clone();
    let name = cursor.take_while(|c| !matches!(c, '[' | '\n' | '@'));
    let text = if cursor.eat("[") {
        let text = cursor.until_outside_quotes(']');
        unquoted(text.ok_or_else(|| here.error("'[' is not closed"))?.trim())
    } else {
        name.trim()
    };
    let mut data = Vec::new();
    if cursor.eat("@{") {
        let inner = cursor.until_outside_quotes('}');
        data = settings(inner.ok_or_else(|| here.error("'{' is not closed"))?);
    }
    cursor.skip_spaces();
    match cursor.peek() {
        None | Some('\n') => Ok((text, data)),
        _ => Err(cursor.unexpected()),
    }
}

impl Card {
    fn has_footer(&self) -> bool {
        !self.ticket.is_empty() || !self.assigned.is_empty()
    }

    fn height(&self) -> f32 {
        let footer = if self.has_footer() {
            LINE_HEIGHT + 4.0
        } else {
            0.0
        };
        self.text.size.height.max(LINE_HEIGHT) + footer + 2.0 * PADDING
    }

    fn draw(&self, svg: &mut Svg, rect: Rect, colors: &Colors) {
        svg.rect(
            rect,
            4.0,
            &Style::filled(colors.background, colors.group_line),
        );
        let color = colors.text.to_string();
        let corner = Point::new(rect.x + PADDING, rect.y + PADDING);
        svg.text(&self.text, corner, Align::Start, &color);
        let y = rect.bottom() - PADDING - LINE_HEIGHT;
        let faint = colors.line.to_string();
        let room = (rect.width - 2.0 * PADDING) / 2.0 - 4.0;
        let ticket = Label::plain(&self.ticket).shortened(room);
        svg.text(&ticket, Point::new(corner.x, y), Align::Start, &faint);
        let assigned = Label::plain(&self.assigned).shortened(room);
        let x = rect.right() - PADDING - assigned.size.width;
        svg.text(&assigned, Point::new(x, y), Align::Start, &faint);
        let urgency = match &*self.priority {
            "Very High" => 6,
            "High" => 4,
            "Low" => 0,
            "Very Low" => 5,
            _ => return,
        };
        // along its left edge
        let stripe = Rect::new(rect.x, rect.y + 3.0, 4.0, rect.height - 6.0);
        let style = Style::filled(colors.series[urgency], colors.series[urgency]);
        svg.rect(stripe, 2.0, &style);
    }
}

impl Diagram for Kanban {
    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let names = self.columns.iter().map(|column| column.name.size.height);
        let top = names.fold(LINE_HEIGHT, f32::max) + 2.0 * PADDING;
        let heights = self.columns.iter().map(|column| {
            let cards = column.cards.iter().map(|card| card.height() + GAP);
            top + cards.sum::<f32>()
        });
        let height = heights.fold(top + LINE_HEIGHT, f32::max) + GAP;
        let mut svg = Svg::default();
        let mut bounds = Rect::new(0.0, 0.0, 1.0, height);
        for (index, column) in self.columns.iter().enumerate() {
            let corner = Point::new(index as f32 * (WIDTH + GAP), 0.0);
            let rect = Rect::new(corner.x, corner.y, WIDTH, height);
            let color = self.palette.color(index, colors);
            svg.rect(rect, 6.0, &Style::filled(colors.group, colors.group_line));
            let head = Rect::new(rect.x, rect.y, WIDTH, top);
            svg.block(&column.name, head, &Style::in_color(&color, colors), colors);
            let mut y = top + GAP;
            for card in &column.cards {
                let size = Size::new(WIDTH - 2.0 * GAP, card.height());
                let place = Rect::new(rect.x + GAP, y, size.width, size.height);
                card.draw(&mut svg, place, colors);
                y = place.bottom() + GAP;
            }
            bounds = bounds.with(rect);
        }
        Ok(svg.finish(bounds, colors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_are_in_the_column_above_them() {
        let text = "kanban\n  Todo\n    [A, b]\n    c[D]@{ ticket: X-1, assigned: 'me',\n\
                    priority: 'High' }\n  id[Done it]\n      e";
        let board = read(&Source::read(text)).unwrap();
        let counts: Vec<_> = board
            .columns
            .iter()
            .map(|column| column.cards.len())
            .collect();
        assert_eq!(counts, [2, 1]);
        let card = &board.columns[0].cards[1];
        assert_eq!(
            (&*card.ticket, &*card.assigned, &*card.priority),
            ("X-1", "me", "High")
        );
        let error = read(&Source::read("kanban\na[b")).unwrap_err();
        assert!(matches!(error, Error::Invalid { line: 2, .. }), "{error:?}");
    }
}
