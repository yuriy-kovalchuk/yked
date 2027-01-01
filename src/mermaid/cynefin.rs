//! Cynefin diagrams: five domains, from clear to chaotic, and what belongs in each.

use super::geometry::{Point, Rect, Size};
use super::label::Label;
use super::source::{Cursor, Source, unquoted};
use super::svg::{Align, Colors, Head, Style, Svg};
use super::{Diagram, Drawing, Error};

const WIDTH: f32 = 400.0;
/// The least height of a quarter.
const HEIGHT: f32 = 250.0;
/// What is kept free beside the boundaries, for transitions.
const MARGIN: f32 = 76.0;
const ITEM_WIDTH: f32 = 230.0;
const GAP: f32 = 8.0;
const MAX_ITEMS: usize = 300;

struct Domain {
    word: &'static str,
    name: &'static str,
    practice: &'static str,
    acts: &'static str,
}

/// The four in the quarters, in the order of reading, and the one in the middle.
const DOMAINS: [Domain; 5] = [
    Domain {
        word: "complex",
        name: "Complex",
        practice: "Emergent practices",
        acts: "Probe → Sense → Respond",
    },
    Domain {
        word: "complicated",
        name: "Complicated",
        practice: "Good practices",
        acts: "Sense → Analyse → Respond",
    },
    Domain {
        word: "chaotic",
        name: "Chaotic",
        practice: "Novel practices",
        acts: "Act → Sense → Respond",
    },
    Domain {
        word: "clear",
        name: "Clear",
        practice: "Best practices",
        acts: "Sense → Categorise → Respond",
    },
    Domain {
        word: "confusion",
        name: "Confusion",
        practice: "",
        acts: "",
    },
];

const CONFUSION: usize = 4;

#[derive(Debug, Default)]
pub struct Cynefin {
    title: Option<String>,
    items: [Vec<Label>; 5],
    transitions: Vec<(usize, usize, Label)>,
    has_descriptions: bool,
}

pub fn read(source: &Source) -> Result<Cynefin, Error> {
    let mut chart = Cynefin {
        has_descriptions: source.config.is("cynefin.showDomainDescriptions", true),
        ..Cynefin::default()
    };
    let mut cursor = source.cursor();
    let mut open = None;
    let mut count = 0;
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            return Ok(chart);
        }
        if cursor.skips_description() {
            continue;
        }
        if let Some(text) = cursor.quoted() {
            let domain: usize = open.ok_or_else(|| cursor.error("an item is in a domain"))?;
            chart.items[domain].push(Label::new(text, ITEM_WIDTH - 20.0));
        } else if cursor.keyword(&["title"]).is_some() {
            chart.title = Some(unquoted(cursor.line()).to_string());
        } else {
            let from = domain(&mut cursor)?;
            cursor.skip_spaces();
            if cursor.eat("-->") {
                cursor.skip_spaces();
                let to = domain(&mut cursor)?;
                cursor.skip_spaces();
                let text = if cursor.eat(":") { cursor.line() } else { "" };
                let label = Label::new(unquoted(text), 130.0);
                chart.transitions.push((from, to, label));
            } else {
                open = Some(from);
            }
        }
        cursor.skip_spaces();
        if !matches!(cursor.peek(), None | Some('\n' | ';')) {
            return Err(cursor.unexpected());
        }
        count += 1;
        if count > MAX_ITEMS {
            return Err(Error::TooLarge);
        }
    }
}

fn domain(cursor: &mut Cursor) -> Result<usize, Error> {
    let here = cursor.clone();
    let word = cursor.take_while(|c| c.is_ascii_alphabetic());
    let found = DOMAINS.iter().position(|domain| domain.word == word);
    found.ok_or_else(|| here.unexpected())
}

impl Diagram for Cynefin {
    fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error> {
        let heads: Vec<Label> = (0..CONFUSION).map(|domain| self.head(domain)).collect();
        // the middle of the drawing is where the boundaries meet
        let need = |domain: usize| {
            let items = self.items[domain].iter();
            let items: f32 = items.map(|item| item.size.height + 10.0 + GAP).sum();
            heads[domain].size.height + items + GAP + 16.0 + MARGIN
        };
        let above = need(0).max(need(1)).max(HEIGHT);
        let below = need(2).max(need(3)).max(HEIGHT);
        let mut svg = Svg::default();
        let corners = [(-WIDTH, -above), (0.0, -above), (-WIDTH, 0.0), (0.0, 0.0)];
        let quarters: Vec<Rect> = corners
            .iter()
            .map(|&(x, y)| Rect::new(x, y, WIDTH, if y < 0.0 { above } else { below }))
            .collect();
        for (index, &rect) in quarters.iter().enumerate() {
            let fill = Style {
                fill: Some(colors.series[[2, 0, 6, 1][index]].to_string()),
                opacity: Some("0.16".to_string()),
                ..Style::default()
            };
            svg.rect(rect, 0.0, &fill);
        }
        let boundary = Style::line(colors.line, 2.0);
        svg.path(&wave(WIDTH, true), Point::new(-WIDTH, 0.0), &boundary);
        svg.path(&wave(WIDTH, true), Point::default(), &boundary);
        svg.path(&wave(above, false), Point::new(0.0, -above), &boundary);
        // over the edge of what is clear it goes straight down
        let cliff = Style {
            stroke: Some(colors.series[6].to_string()),
            ..Style::line(colors.line, 5.0)
        };
        svg.path(&wave(below, false), Point::default(), &cliff);
        for (index, rect) in quarters.iter().enumerate() {
            let top = if index < 2 { rect.y + 16.0 } else { MARGIN };
            self.draw_items(
                &mut svg,
                index,
                &heads[index],
                Point::new(rect.center().x, top),
                colors,
            );
        }
        self.draw_confusion(&mut svg, colors);
        for (from, to, label) in &self.transitions {
            draw_transition(&mut svg, (*from, *to), label, colors);
        }
        let bounds = quarters[0].with(quarters[3]);
        Ok(svg.finish(bounds, colors))
    }
}

/// A line of waves, `length` long, across or down.
fn wave(length: f32, is_across: bool) -> String {
    let count = (length / 50.0).round().max(1.0);
    let step = length / count;
    let mut path = "M0 0".to_string();
    for index in 0..count as usize {
        let side = if index % 2 == 0 { 9.0 } else { -9.0 };
        let (half, step) = (step / 2.0, step);
        path += &match is_across {
            true => format!("q{half:.1} {side} {step:.1} 0"),
            false => format!("q{side} {half:.1} 0 {step:.1}"),
        };
    }
    path
}

impl Cynefin {
    /// What a quarter is called, and what to do there.
    fn head(&self, domain: usize) -> Label {
        let Domain {
            name,
            practice,
            acts,
            ..
        } = DOMAINS[domain];
        let name = Label::plain(name).bold();
        if !self.has_descriptions {
            return name;
        }
        let small = |text: &str| Label::plain(text).in_look(|run| run.italic = true);
        name.over(small(acts)).over(small(practice))
    }

    fn draw_items(&self, svg: &mut Svg, domain: usize, head: &Label, top: Point, colors: &Colors) {
        svg.text(head, top, Align::Middle, &colors.text.to_string());
        let mut y = top.y + head.size.height + GAP;
        let style = Style::filled(colors.node, colors.node_line);
        for item in &self.items[domain] {
            let size = Size::new(ITEM_WIDTH, item.size.height + 10.0);
            let center = Point::new(top.x, y + size.height / 2.0);
            svg.block(item, Rect::around(center, size), &style, colors);
            y += size.height + GAP;
        }
    }

    /// The place in the middle, which has room for few.
    fn draw_confusion(&self, svg: &mut Svg, colors: &Colors) {
        const SHOWN: usize = 3;
        let items = &self.items[CONFUSION];
        let name = Label::plain(DOMAINS[CONFUSION].name).bold();
        let shown = items
            .iter()
            .take(SHOWN)
            .map(|item| item.clone().shortened(170.0));
        let mut label = shown.fold(name, Label::over);
        if items.len() > SHOWN {
            label = label.over(Label::plain(&format!("+{} more", items.len() - SHOWN)));
        }
        let (w, h) = (
            label.size.width * 0.5 + 34.0,
            label.size.height * 0.5 + 16.0,
        );
        let outline = format!("M-{w} 0A{w} {h} 0 1 0 {w} 0A{w} {h} 0 1 0 -{w} 0Z");
        let style = Style::filled(colors.group, colors.line);
        svg.path(&outline, Point::default(), &style);
        svg.label(&label, Point::default(), &colors.text.to_string());
    }
}

/// An arrow over the boundary between two domains, near the middle of their side of it.
fn draw_transition(svg: &mut Svg, (from, to): (usize, usize), label: &Label, colors: &Colors) {
    if from == to {
        return;
    }
    // which side of each boundary a domain is on; the middle one is on none
    let side = |domain: usize| match domain {
        0 => (-1.0, -1.0),
        1 => (1.0, -1.0),
        2 => (-1.0, 1.0),
        3 => (1.0, 1.0),
        _ => (0.0, 0.0),
    };
    let ((ax, ay), (bx, by)) = (side(from), side(to));
    // those that go back run beside those that go there
    let beside = if from < to { -1.0 } else { 1.0 };
    let (start, control, end) = if ay == by {
        let y = ay * (150.0 + 22.0 * beside);
        (
            Point::new(ax * 62.0, y),
            Point::new(0.0, y),
            Point::new(bx * 62.0, y),
        )
    } else if ax == bx {
        let x = ax * (WIDTH / 2.0 + 60.0 * beside);
        (
            Point::new(x, ay * 46.0),
            Point::new(x, 0.0),
            Point::new(x, by * 46.0),
        )
    } else if from == CONFUSION || to == CONFUSION {
        let at = |x: f32, y: f32| match (x, y) {
            (0.0, _) => Point::new((ax + bx) * 90.0, (ay + by) * 40.0),
            _ => Point::new(x * 150.0, y * 66.0),
        };
        let (start, end) = (at(ax, ay), at(bx, by));
        (
            start,
            Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0),
            end,
        )
    } else {
        let bend = Point::new(-ay * beside * ax * 190.0, ax * beside * ax * 120.0 * ay);
        (
            Point::new(ax * 140.0, ay * 62.0),
            bend,
            Point::new(bx * 140.0, by * 62.0),
        )
    };
    let style = Style::line(colors.text, 2.0);
    let curve = format!(
        "M{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}",
        start.x, start.y, control.x, control.y, end.x, end.y
    );
    svg.path(&curve, Point::default(), &style);
    svg.head(Head::Arrow, control, end, &colors.text.to_string());
    if label.is_empty() {
        return;
    }
    let along = |a: f32, b: f32, c: f32| (a + 2.0 * b + c) / 4.0;
    let mut middle = Point::new(
        along(start.x, control.x, end.x),
        along(start.y, control.y, end.y),
    );
    if ay == by {
        middle.y += beside * (label.size.height / 2.0 + 8.0) * if ay < 0.0 { 1.0 } else { -1.0 };
    }
    let ground = Style {
        fill: Some(colors.background.to_string()),
        opacity: Some("0.8".into()),
        ..Style::default()
    };
    let size = Size::new(label.size.width + 8.0, label.size.height);
    svg.rect(Rect::around(middle, size), 3.0, &ground);
    svg.label(label, middle, &colors.text.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_and_transitions_are_read() {
        let text =
            "cynefin\ntitle T\ncomplex\n\"a\"\n\"b\"\nclear\ncomplex --> clear : \"c\"\n\"d\"";
        let chart = read(&Source::read(text)).unwrap();
        let counts = chart.items.each_ref().map(Vec::len);
        assert_eq!(counts, [2, 0, 0, 1, 0]);
        assert_eq!(chart.transitions, [(0, 3, Label::plain("c"))]);
        for wrong in ["\"a\"", "simple", "clear --> x", "clear \"a\""] {
            assert!(
                read(&Source::read(&format!("cynefin\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
