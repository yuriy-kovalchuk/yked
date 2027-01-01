//! Writing SVG: shapes, lines, arrowheads and labels in the theme's colours, with nothing a
//! simple renderer does not know.

use std::fmt::Write;

use super::Drawing;
use super::geometry::{Point, Rect};
use super::label::{FONT_SIZE, LINE_HEIGHT, Label, Run, WRAP_WIDTH, text_width};

const FONTS: &str = "Arial, 'Liberation Sans', Arimo, Helvetica, 'DejaVu Sans', sans-serif";

/// Room left around a drawing.
const MARGIN: f32 = 12.0;

/// More than this is no diagram anybody reads; a [`Svg`] takes no more once it is reached.
pub const MAX_LENGTH: usize = 4_000_000;

/// The longest value of a style: a colour or a few numbers.
const MAX_VALUE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// The colours a diagram is drawn in, unless it names its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub background: Rgb,
    pub text: Rgb,
    /// Lines between things, and their arrowheads.
    pub line: Rgb,
    pub node: Rgb,
    pub node_line: Rgb,
    pub group: Rgb,
    pub group_line: Rgb,
    pub note: Rgb,
    pub note_line: Rgb,
    /// For things that are told apart by colour alone: slices, branches.
    pub series: [Rgb; 8],
}

/// How a shape is painted: the theme's colours with what the diagram asks for over them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub color: Option<String>,
    pub width: Option<String>,
    pub dash: Option<String>,
    pub opacity: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    /// Reads `fill:#f9f,stroke-width:4px`; what yked does not know, and values that are no
    /// plain colour or number, are left out.
    pub fn read(text: &str) -> Self {
        let mut style = Self::default();
        for part in outside_brackets(text) {
            let Some((name, value)) = part.split_once(':') else {
                continue;
            };
            let value = value.trim().trim_end_matches("!important").trim();
            let is_plain = value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " #.,%()-".contains(c));
            if value.is_empty()
                || value.len() > MAX_VALUE
                || !is_plain
                || value.starts_with("url")
                || value.contains("var(")
            {
                continue;
            }
            let slot = match name.trim() {
                "font-weight" => {
                    let weight: Result<u32, _> = value.parse();
                    style.bold = value == "bold" || weight.is_ok_and(|weight| weight >= 600);
                    continue;
                }
                "font-style" => {
                    style.italic = value == "italic" || value == "oblique";
                    continue;
                }
                "fill" | "background" | "background-color" => &mut style.fill,
                "stroke" | "border-color" => &mut style.stroke,
                "color" => &mut style.color,
                "stroke-width" => &mut style.width,
                "stroke-dasharray" => &mut style.dash,
                "opacity" => &mut style.opacity,
                _ => continue,
            };
            let value = value.trim_end_matches("px");
            let is_read = match name.trim() {
                "stroke-width" | "opacity" => is_number(value),
                "stroke-dasharray" => {
                    let mut parts = value.split([' ', ',']).filter(|part| !part.is_empty());
                    value == "none" || parts.all(is_number)
                }
                _ => true,
            };
            if is_read {
                *slot = Some(value.to_string());
            }
        }
        style
    }

    /// The colour of text over it: its own, one that can be read on a fill it names, or the
    /// theme's.
    pub fn text_color(&self, colors: &Colors) -> String {
        let on_fill = || self.fill.as_deref().and_then(readable_on);
        let named = self.color.clone().or_else(on_fill);
        named.unwrap_or_else(|| colors.text.to_string())
    }

    /// This style with what `over` names in its place.
    pub fn with(self, over: &Self) -> Self {
        let pick = |new: &Option<String>, old| new.clone().or(old);
        Self {
            fill: pick(&over.fill, self.fill),
            stroke: pick(&over.stroke, self.stroke),
            color: pick(&over.color, self.color),
            width: pick(&over.width, self.width),
            dash: pick(&over.dash, self.dash),
            opacity: pick(&over.opacity, self.opacity),
            bold: self.bold || over.bold,
            italic: self.italic || over.italic,
        }
    }

    /// `label` in the letters it asks for.
    pub fn dress(&self, label: Label) -> Label {
        if !self.bold && !self.italic {
            return label;
        }
        label.in_look(|run| {
            run.bold |= self.bold;
            run.italic |= self.italic;
        })
    }

    pub fn filled(fill: Rgb, stroke: Rgb) -> Self {
        Self {
            fill: Some(fill.to_string()),
            stroke: Some(stroke.to_string()),
            ..Self::default()
        }
    }

    /// A background in a colour the diagram names. One that covers what is under it would leave
    /// the theme's text on a ground it was not chosen for, so only a tint of it is laid.
    pub fn tinted(color: &str) -> Self {
        Self {
            fill: Some(color.to_string()),
            opacity: readable_on(color).map(|_| "0.25".to_string()),
            ..Self::default()
        }
    }

    /// Filled with `color`, which the diagram may name, on the theme's background.
    pub fn in_color(color: &str, colors: &Colors) -> Self {
        Self {
            fill: Some(color.to_string()),
            stroke: Some(colors.background.to_string()),
            ..Self::default()
        }
    }

    /// Only a line, `width` pixels wide.
    pub fn line(stroke: Rgb, width: f32) -> Self {
        Self {
            fill: Some("none".to_string()),
            stroke: Some(stroke.to_string()),
            width: Some(width.to_string()),
            ..Self::default()
        }
    }

    pub fn dashed(mut self, dash: &str) -> Self {
        self.dash = Some(dash.to_string());
        self
    }

    fn attributes(&self) -> String {
        let mut out = String::new();
        let names = [
            ("fill", &self.fill),
            ("stroke", &self.stroke),
            ("stroke-width", &self.width),
            ("stroke-dasharray", &self.dash),
            ("opacity", &self.opacity),
        ];
        for (name, value) in names {
            if let Some(value) = value {
                let _ = write!(out, " {name}=\"{value}\"");
            }
        }
        out
    }
}

/// Whether `text` is a number from 0 up, which may have a unit that SVG knows.
fn is_number(text: &str) -> bool {
    const UNITS: [&str; 9] = ["px", "%", "em", "ex", "pt", "pc", "mm", "cm", "in"];
    let unit = UNITS.into_iter().find_map(|unit| text.strip_suffix(unit));
    let number = unit.unwrap_or(text).parse::<f32>();
    number.is_ok_and(|number| number.is_finite() && number >= 0.0)
}

/// `text` cut at its commas and semicolons, but not those in `rgb(1, 2, 3)`.
fn outside_brackets(text: &str) -> Vec<&str> {
    let mut depth = 0;
    text.split(|c| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && matches!(c, ',' | ';')
    })
    .collect()
}

/// The colours that have a name.
const NAMED_COLORS: &str = "\
    aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue \
    blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk \
    crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki \
    darkmagenta darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen \
    darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue \
    dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro \
    ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred indigo \
    ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral \
    lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon \
    lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow \
    lime limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid \
    mediumpurple mediumseagreen mediumslateblue mediumspringgreen mediumturquoise \
    mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy oldlace \
    olive olivedrab orange orangered orchid palegoldenrod palegreen paleturquoise \
    palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red \
    rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver \
    skyblue slateblue slategray slategrey snow springgreen steelblue tan teal thistle \
    tomato transparent turquoise violet wheat white whitesmoke yellow yellowgreen";

pub fn is_named_color(word: &str) -> bool {
    let mut names = NAMED_COLORS.split(' ');
    names.any(|name| name.eq_ignore_ascii_case(word))
}

/// `text` as a colour, if it is nothing but one.
pub fn plain_color(text: &str) -> Option<String> {
    Style::read(&format!("fill:{}", text.trim())).fill
}

/// Black or white, whichever can be read on `fill`; `None` for a colour yked can't read.
pub fn readable_on(fill: &str) -> Option<String> {
    let fill = &*fill.to_ascii_lowercase();
    let rgb: Vec<f32> = if let Some(hex) = fill.strip_prefix('#') {
        let digits: Vec<f32> = hex
            .chars()
            .map(|c| c.to_digit(16).map(|digit| digit as f32))
            .collect::<Option<_>>()?;
        match digits[..] {
            [r, g, b] | [r, g, b, _] => vec![r * 17.0, g * 17.0, b * 17.0],
            [a, b, c, d, e, f, ..] => vec![a * 16.0 + b, c * 16.0 + d, e * 16.0 + f],
            _ => return None,
        }
    } else if let Some(numbers) = fill.strip_prefix("rgb") {
        let numbers = numbers.trim_start_matches(['a', '(']).trim_end_matches(')');
        let read = numbers
            .split([',', ' '])
            .filter_map(|n| n.trim().parse().ok());
        let all: Vec<f32> = read.collect();
        // what shows through is the theme's own background
        if all.len() < 3 || all.get(3).is_some_and(|&alpha| alpha < 0.5) {
            return None;
        }
        all
    } else {
        const DARK: [&str; 12] = [
            "black",
            "blue",
            "navy",
            "purple",
            "green",
            "maroon",
            "brown",
            "red",
            "darkblue",
            "darkgreen",
            "darkred",
            "indigo",
        ];
        return (fill != "none" && fill != "transparent").then(|| {
            if DARK.contains(&fill) {
                "#ffffff"
            } else {
                "#000000"
            }
            .to_string()
        });
    };
    let light = 0.3 * rgb[0] + 0.59 * rgb[1] + 0.11 * rgb[2];
    Some(if light > 140.0 { "#000000" } else { "#ffffff" }.to_string())
}

/// What a line ends in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Head {
    #[default]
    None,
    Arrow,
    /// Two strokes: an asynchronous message.
    Open,
    Cross,
    Circle,
    /// An empty circle: an interface.
    Ring,
    /// Half an arrowhead, on the left of the way the line goes when true.
    Half(bool),
    /// One stroke of an open one, on the left of the way the line goes when true.
    Stick(bool),
    /// UML's: an empty triangle, and a diamond that is filled or empty.
    Triangle,
    Diamond(bool),
    /// A crow's foot: how few and how many of something there are.
    Count {
        is_optional: bool,
        is_many: bool,
    },
}

impl Head {
    /// How far from its tip its line stops.
    pub fn room(self) -> f32 {
        match self {
            Self::Arrow => 7.0,
            Self::Circle => 9.0,
            Self::Ring => 12.0,
            Self::Triangle => 15.0,
            Self::Diamond(_) => 18.0,
            Self::Count {
                is_optional: true, ..
            } => 23.0,
            _ => 0.0,
        }
    }
}

/// How text stands on its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
}

/// A drawing being made.
#[derive(Debug, Default)]
pub struct Svg {
    body: String,
}

impl Svg {
    fn is_full(&self) -> bool {
        self.body.len() > MAX_LENGTH
    }

    pub fn rect(&mut self, rect: Rect, radius: f32, style: &Style) {
        if self.is_full() {
            return;
        }
        let _ = write!(
            self.body,
            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{radius}"{}/>"#,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            style.attributes()
        );
    }

    /// A box with its text in the middle, which can be read on its fill.
    pub fn block(&mut self, label: &Label, rect: Rect, style: &Style, colors: &Colors) {
        self.rect(rect, 4.0, style);
        self.label(label, rect.center(), &style.text_color(colors));
    }

    /// A circle of radius `radius` around `center`.
    pub fn circle(&mut self, center: Point, radius: f32, style: &Style) {
        let outline = format!(
            "M-{radius} 0A{radius} {radius} 0 1 0 {radius} 0A{radius} {radius} 0 1 0 -{radius} 0Z"
        );
        self.path(&outline, center, style);
    }

    /// A colour that turns into another from `from` to `to`, and what to paint with to get it.
    /// `name` is its own in the drawing.
    pub fn gradient(&mut self, name: usize, ends: [(Point, &str); 2]) -> String {
        let [(from, start), (to, end)] = ends;
        let _ = write!(
            self.body,
            concat!(
                r#"<linearGradient id="g{}" gradientUnits="userSpaceOnUse" x1="{:.1}" y1="{:.1}" "#,
                r#"x2="{:.1}" y2="{:.1}"><stop offset="0" stop-color="{}"/>"#,
                r#"<stop offset="1" stop-color="{}"/></linearGradient>"#
            ),
            name, from.x, from.y, to.x, to.y, start, end
        );
        format!("url(#g{name})")
    }

    /// An outline in SVG's path language, with its origin moved to `at`.
    pub fn path(&mut self, outline: &str, at: Point, style: &Style) {
        if self.is_full() {
            return;
        }
        let _ = write!(
            self.body,
            r#"<path transform="translate({:.1} {:.1})" d="{outline}"{}/>"#,
            at.x,
            at.y,
            style.attributes()
        );
    }

    pub fn line(&mut self, from: Point, to: Point, style: &Style) {
        if self.is_full() {
            return;
        }
        let _ = write!(
            self.body,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"{}/>"#,
            from.x,
            from.y,
            to.x,
            to.y,
            style.attributes()
        );
    }

    /// A line through `points`.
    pub fn polyline(&mut self, points: &[Point], style: &Style) {
        let mut path = String::new();
        for (index, point) in points.iter().enumerate() {
            let command = if index == 0 { 'M' } else { 'L' };
            let _ = write!(path, "{command}{:.1} {:.1}", point.x, point.y);
        }
        self.path(&path, Point::default(), style);
    }

    /// What `other` holds, over what is here.
    pub fn add(&mut self, other: Self) {
        self.body.push_str(&other.body);
    }

    /// What `other` holds, turned around `at` by so many degrees.
    /// Draws all of another drawing with its corner at `at`.
    pub fn embed(&mut self, drawing: &Drawing, at: Point) {
        if let Some(rest) = drawing.svg.strip_prefix("<svg ") {
            let _ = write!(self.body, r#"<svg x="{:.1}" y="{:.1}" {rest}"#, at.x, at.y);
        }
    }

    pub fn turned(&mut self, other: Self, at: Point, degrees: f32) {
        let _ = write!(
            self.body,
            r#"<g transform="rotate({degrees} {:.1} {:.1})">{}</g>"#,
            at.x, at.y, other.body
        );
    }

    /// What `other` holds, drawn around 0, 0, at `at` and `factor` times as large.
    pub fn scaled(&mut self, other: Self, at: Point, factor: f32) {
        let _ = write!(
            self.body,
            r#"<g transform="translate({:.1} {:.1}) scale({factor})">{}</g>"#,
            at.x, at.y, other.body
        );
    }

    /// The end of a line at `tip`, which comes from `from`, in `color`.
    pub fn head(&mut self, head: Head, from: Point, tip: Point, color: &str) {
        let (dx, dy) = (tip.x - from.x, tip.y - from.y);
        let length = dx.hypot(dy).max(0.01);
        let (dx, dy) = (dx / length, dy / length);
        // a place `back` along the line and `side` across it, seen from the tip
        let at = |back: f32, side: f32| {
            let (x, y) = (-back * dx - side * dy, -back * dy + side * dx);
            format!("{x:.1} {y:.1}")
        };
        let solid = Style {
            fill: Some(color.to_string()),
            ..Style::default()
        };
        let stroke = Style {
            fill: Some("none".to_string()),
            stroke: Some(color.to_string()),
            width: Some("1.6".to_string()),
            ..Style::default()
        };
        let (outline, style) = match head {
            Head::None => return,
            Head::Arrow => (format!("M0 0L{}L{}Z", at(9.0, 4.5), at(9.0, -4.5)), solid),
            Head::Half(is_left) => {
                let side = if is_left { -5.0 } else { 5.0 };
                (format!("M0 0L{}L{}Z", at(10.0, side), at(10.0, 0.0)), solid)
            }
            Head::Stick(is_left) => {
                let side = if is_left { -6.0 } else { 6.0 };
                (format!("M0 0L{}", at(10.0, side)), stroke)
            }
            Head::Open => (format!("M{}L0 0L{}", at(8.0, 5.0), at(8.0, -5.0)), stroke),
            Head::Cross => {
                let (a, b) = (at(10.0, 4.5), at(1.0, -4.5));
                let (c, d) = (at(10.0, -4.5), at(1.0, 4.5));
                (format!("M{a}L{b}M{c}L{d}"), stroke)
            }
            Head::Triangle => (
                format!("M0 0L{}L{}Z", at(15.0, 8.0), at(15.0, -8.0)),
                stroke,
            ),
            Head::Diamond(is_filled) => {
                let (left, right) = (at(9.0, 5.0), at(9.0, -5.0));
                let path = format!("M0 0L{left}L{}L{right}Z", at(18.0, 0.0));
                (path, if is_filled { solid } else { stroke })
            }
            Head::Count {
                is_optional,
                is_many,
            } => {
                let bar = |back: f32| format!("M{}L{}", at(back, 6.0), at(back, -6.0));
                let mut path = if is_many {
                    format!("M{}L{}L{}", at(0.0, 6.0), at(12.0, 0.0), at(0.0, -6.0))
                } else {
                    bar(8.0)
                };
                if is_optional {
                    let (near, far) = (at(13.0, 0.0), at(23.0, 0.0));
                    path += &format!("M0 0L{near}A5 5 0 1 0 {far}A5 5 0 1 0 {near}");
                } else {
                    path += &bar(if is_many { 16.0 } else { 13.0 });
                }
                (path, stroke)
            }
            Head::Ring => {
                let (near, far) = (at(0.0, 0.0), at(12.0, 0.0));
                (format!("M{near}A6 6 0 1 0 {far}A6 6 0 1 0 {near}Z"), stroke)
            }
            Head::Circle => {
                let (near, far) = (at(0.0, 0.0), at(9.0, 0.0));
                (
                    format!("M{near}A4.5 4.5 0 1 0 {far}A4.5 4.5 0 1 0 {near}Z"),
                    solid,
                )
            }
        };
        self.path(&outline, tip, &style);
    }

    /// `label` with its middle at `center`, its lines centred.
    pub fn label(&mut self, label: &Label, center: Point, color: &str) {
        let top = center.y - label.size.height / 2.0;
        self.text(label, Point::new(center.x, top), Align::Middle, color);
    }

    /// `label` with its first line's top at `at`.
    pub fn text(&mut self, label: &Label, at: Point, align: Align, color: &str) {
        let anchor = match align {
            Align::Start => "start",
            Align::Middle => "middle",
        };
        for (index, line) in label.lines.iter().enumerate() {
            if self.is_full() {
                return;
            }
            // the letters stand on a line a little below the middle of their row
            let y = at.y + index as f32 * LINE_HEIGHT + LINE_HEIGHT / 2.0 + FONT_SIZE * 0.35;
            let _ = write!(
                self.body,
                r#"<text x="{:.1}" y="{y:.1}" text-anchor="{anchor}" fill="{color}" xml:space="preserve">"#,
                at.x
            );
            let parts: Vec<(&Run, &str)> = line
                .iter()
                .flat_map(|run| by_font(&run.text).into_iter().map(move |part| (run, part)))
                .collect();
            let has_fonts = line.iter().any(|run| by_font(&run.text).len() > 1);
            let width: f32 = line.iter().map(|run| text_width(&run.text, run.bold)).sum();
            let mut x = match align {
                Align::Start => at.x,
                Align::Middle => at.x - width / 2.0,
            };
            for (run, part) in parts {
                let mut look = String::new();
                if run.bold {
                    look += r#" font-weight="bold""#;
                }
                if run.italic {
                    look += r#" font-style="italic""#;
                }
                if run.underline {
                    look += r#" text-decoration="underline""#;
                }
                if has_fonts {
                    // a place of its own is what makes it a piece of its own
                    let _ = write!(look, r#" x="{x:.1}" text-anchor="start""#);
                    x += text_width(part, run.bold);
                }
                let _ = write!(self.body, "<tspan{look}>{}</tspan>", escaped(part));
            }
            self.body.push_str("</text>");
        }
    }

    /// The finished drawing, showing what is in `bounds` with a margin around it.
    pub fn finish(self, bounds: Rect, colors: &Colors) -> Drawing {
        let (x, y) = (bounds.x - MARGIN, bounds.y - MARGIN);
        let (width, height) = (bounds.width + 2.0 * MARGIN, bounds.height + 2.0 * MARGIN);
        let svg = format!(
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.1}" height="{h:.1}" "#,
                r#"viewBox="{x:.1} {y:.1} {w:.1} {h:.1}" font-family="{fonts}" font-size="{size}">"#,
                r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{back}"/>"#,
                "{body}</svg>"
            ),
            w = width,
            h = height,
            x = x,
            y = y,
            fonts = FONTS,
            size = FONT_SIZE,
            back = colors.background,
            body = self.body,
        );
        Drawing { svg, width, height }
    }
}

/// `drawing` under its title.
pub fn titled(drawing: Drawing, title: &str, colors: &Colors) -> Drawing {
    let label = Label::new(title, drawing.width.max(WRAP_WIDTH)).bold();
    let above = label.size.height + MARGIN;
    let width = drawing.width.max(label.size.width + 2.0 * MARGIN);
    let mut svg = Svg::default();
    let at = Point::new(width / 2.0, MARGIN);
    svg.text(&label, at, Align::Middle, &colors.text.to_string());
    // an SVG in an SVG stands where its x and y say
    let inner = drawing.svg.replacen(
        "<svg ",
        &format!(
            r#"<svg x="{:.1}" y="{above:.1}" "#,
            (width - drawing.width) / 2.0
        ),
        1,
    );
    svg.body.push_str(&inner);
    let bounds = Rect::new(
        MARGIN,
        MARGIN,
        width - 2.0 * MARGIN,
        drawing.height + above - 2.0 * MARGIN,
    );
    svg.finish(bounds, colors)
}

/// `text` cut where chars that text fonts lack begin and end. A renderer takes one font for a
/// whole piece of text: a symbol in the same one would change the font of the letters beside it.
fn by_font(text: &str) -> Vec<&str> {
    let is_common = |c: char| {
        // up to Cyrillic; punctuation; arrows and maths; the suits of cards
        matches!(c, '\0'..'\u{530}' | '\u{2000}'..'\u{2300}' | '\u{2660}'..='\u{2666}')
    };
    let mut parts = Vec::new();
    let mut start = 0;
    let chars = text.char_indices().zip(text.chars().skip(1));
    for ((at, c), next) in chars {
        if is_common(c) != is_common(next) {
            let end = at + c.len_utf8();
            parts.push(&text[start..end]);
            start = end;
        }
    }
    parts.push(&text[start..]);
    parts
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            // XML has no way to write these
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_takes_colours_and_numbers_and_nothing_else() {
        let style = Style::read("fill:rgb(1, 2, 3),stroke:#333,stroke-width:4px,font-size:9px");
        assert_eq!(style.fill.as_deref(), Some("rgb(1, 2, 3)"));
        assert_eq!(style.stroke.as_deref(), Some("#333"));
        assert_eq!(style.width.as_deref(), Some("4"));
        let hostile = r#"fill:"/><script>,stroke:url(http://a.b),color:var(--x)"#;
        assert_eq!(Style::read(hostile), Style::default());
    }

    #[test]
    fn a_later_style_wins_where_it_says_something() {
        let style = Style::read("fill:red,stroke:blue").with(&Style::read("fill:green"));
        assert_eq!(style.fill.as_deref(), Some("green"));
        assert_eq!(style.stroke.as_deref(), Some("blue"));
    }

    #[test]
    fn text_on_a_fill_can_be_read() {
        let on = |fill| readable_on(fill);
        assert_eq!(on("#f9f").as_deref(), Some("#000000"));
        assert_eq!(on("#102030").as_deref(), Some("#ffffff"));
        assert_eq!(on("rgb(250, 250, 250)").as_deref(), Some("#000000"));
        assert_eq!(on("rgba(0, 0, 0, 0.1)"), None);
        assert_eq!(on("none"), None);
    }

    #[test]
    fn a_named_background_is_only_a_tint() {
        assert_eq!(Style::tinted("Lavender").opacity.as_deref(), Some("0.25"));
        assert_eq!(Style::tinted("rgba(1, 2, 3, 0.2)").opacity, None);
    }

    #[test]
    fn symbols_get_a_font_of_their_own() {
        assert_eq!(by_font("I ❤❤ you"), ["I ", "❤❤", " you"]);
        assert_eq!(by_font("да → “I ♥ you”"), ["да → “I ♥ you”"]);
        assert_eq!(by_font(""), [""]);
    }

    #[test]
    fn a_symbol_stands_between_the_words_around_it() {
        let mut svg = Svg::default();
        svg.text(
            &Label::new("I ❤ you", 200.0),
            Point::default(),
            Align::Start,
            "red",
        );
        let places: Vec<f32> = svg
            .body
            .split("<tspan x=\"")
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap().parse().unwrap())
            .collect();
        assert_eq!(places.len(), 3);
        assert!(
            places.is_sorted() && places[2] > places[1] + 10.0,
            "{places:?}"
        );
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(escaped("a<b> & \u{1}c"), "a&lt;b&gt; &amp;  c");
    }
}
