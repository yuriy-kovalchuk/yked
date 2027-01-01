//! Reading a flowchart's text.

use std::collections::HashMap;

use super::shape::Shape;
use super::{Direction, Flowchart, Line, Link, Node, Subgraph, Target};
use crate::mermaid::Error;
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, settings, unquoted};
use crate::mermaid::svg::{Head, Style};

/// More than this takes too long to lay out.
const MAX_NODES: usize = 600;
const MAX_LINKS: usize = 1200;
const MAX_DEPTH: usize = 40;
/// The text on all links together; one text can be on many.
const MAX_LINK_TEXT: usize = 200_000;
/// A link keeps its ends at most this many ranks apart.
const MAX_LENGTH: usize = 30;

/// What opens and closes each shape a node's text is written in; of those that start alike the
/// longer first.
const BRACKETS: [(&str, &str, &str); 16] = [
    ("(((", ")))", "dbl-circ"),
    ("((", "))", "circle"),
    ("([", "])", "stadium"),
    ("(-", "-)", "ellipse"),
    ("[(", ")]", "cyl"),
    ("[[", "]]", "subproc"),
    ("[/", "/]", "lean-r"),
    ("[/", "\\]", "trap-b"),
    ("[\\", "\\]", "lean-l"),
    ("[\\", "/]", "trap-t"),
    ("{{", "}}", "hex"),
    (">", "]", "odd"),
    ("(", ")", "rounded"),
    ("[", "]", "rect"),
    ("{", "}", "diam"),
    ("[|", "|]", "rect"),
];

pub fn read(source: &Source) -> Result<Flowchart, Error> {
    let mut parser = Parser {
        cursor: source.cursor(),
        chart: Flowchart::default(),
        nodes: Vec::new(),
        links: Vec::new(),
        groups: Vec::new(),
        by_id: HashMap::new(),
        open: Vec::new(),
        link_text: 0,
        classes: HashMap::new(),
        styles: Vec::new(),
        link_styles: Vec::new(),
    };
    parser.cursor.skip_spaces();
    let first = parser.cursor.clone();
    let name = parser.cursor.take_while(|c| !c.is_whitespace() && c != ';');
    match Direction::named(name) {
        Some(direction) => parser.chart.direction = direction,
        None => parser.cursor = first,
    }
    parser.statements()?;
    Ok(parser.finish())
}

/// A node as it is written, before its classes are known.
struct Written {
    id: String,
    text: String,
    shape: &'static Shape,
    /// Whether it says more than its name.
    is_described: bool,
    classes: Vec<String>,
    group: Option<usize>,
}

struct WrittenLink {
    id: Option<String>,
    /// Indexes of [`Parser::nodes`].
    from: usize,
    to: usize,
    arrow: Arrow,
}

#[derive(Debug, Clone, Default)]
struct Arrow {
    line: Line,
    start: Head,
    end: Head,
    length: usize,
    text: String,
}

struct WrittenGroup {
    id: String,
    title: String,
    parent: Option<usize>,
    direction: Option<Direction>,
    classes: Vec<String>,
    is_collapsed: bool,
}

struct Parser<'a> {
    cursor: Cursor<'a>,
    chart: Flowchart,
    nodes: Vec<Written>,
    links: Vec<WrittenLink>,
    groups: Vec<WrittenGroup>,
    by_id: HashMap<String, usize>,
    /// The subgraphs being read, and the nodes named in each.
    open: Vec<(usize, Vec<usize>)>,
    /// How much text is on the links so far.
    link_text: usize,
    classes: HashMap<String, Style>,
    /// What `style` says, by id.
    styles: Vec<(String, Style)>,
    /// What `linkStyle` says; `None` for all links.
    link_styles: Vec<(Option<usize>, Style)>,
}

impl Parser<'_> {
    fn statements(&mut self) -> Result<(), Error> {
        loop {
            self.cursor.skip_to_statement();
            if self.cursor.is_done() {
                break;
            }
            self.statement()?;
            let is_deep = self.open.len() > MAX_DEPTH;
            if is_deep || self.nodes.len() + self.groups.len() > MAX_NODES {
                return Err(Error::TooLarge);
            }
        }
        if self.open.is_empty() {
            Ok(())
        } else {
            Err(self.cursor.error("a subgraph has no 'end'"))
        }
    }

    fn statement(&mut self) -> Result<(), Error> {
        match self.keyword() {
            "subgraph" => self.open_group(),
            "end" => self.close_group()?,
            "direction" => {
                let direction = Direction::named(self.cursor.directive());
                if let Some(&(group, _)) = self.open.last() {
                    self.groups[group].direction = direction;
                }
            }
            "classDef" => self.class_def(),
            "class" => {
                let line = self.cursor.directive();
                let (ids, class) = line.rsplit_once([' ', '\t']).unwrap_or((line, ""));
                for id in ids.split(',') {
                    self.add_class(unquoted(id.trim()), class);
                }
            }
            "style" => {
                let line = self.cursor.directive();
                let (id, style) = line.split_once([' ', '\t']).unwrap_or((line, ""));
                self.styles.push((id.to_string(), Style::read(style)));
            }
            "linkStyle" => self.link_style(),
            "click" | "href" | "accTitle" => drop(self.cursor.line()),
            "accDescr" => {
                self.cursor.skip_spaces();
                let end = if self.cursor.eat("{") { "}" } else { "\n" };
                if self.cursor.until(end).is_none() {
                    self.cursor.line();
                }
            }
            _ => self.chain()?,
        }
        Ok(())
    }

    /// Moves past the keyword that comes next, or gives "" and stays.
    fn keyword(&mut self) -> &'static str {
        const KEYWORDS: [&str; 11] = [
            "subgraph",
            "end",
            "direction",
            "classDef",
            "class",
            "style",
            "linkStyle",
            "click",
            "href",
            "accTitle",
            "accDescr",
        ];
        for keyword in KEYWORDS {
            let after = self.cursor.rest().strip_prefix(keyword);
            let is_word = after.is_some_and(|after| {
                after.is_empty() || after.starts_with([' ', '\t', '\n', '\r', ';', ':'])
            });
            // "end --> x" is a node, as far as it can be told
            let is_linked = after.is_some_and(|after| {
                let after = after.trim_start_matches([' ', '\t']);
                keyword != "subgraph" && ["--", "==", "-."].iter().any(|l| after.starts_with(l))
            });
            if is_word && !is_linked {
                self.cursor.eat(keyword);
                self.cursor.skip_spaces();
                return keyword;
            }
        }
        ""
    }

    fn open_group(&mut self) {
        let line = self.cursor.statement();
        let (id, title) = match line.split_once('[') {
            Some((id, title)) if !id.trim().is_empty() && !line.starts_with('"') => {
                (id.trim(), title.trim_end().trim_end_matches(']'))
            }
            _ => (line, line),
        };
        let parent = self.open.last().map(|&(group, _)| group);
        self.open.push((self.groups.len(), Vec::new()));
        self.groups.push(WrittenGroup {
            id: unquoted(id).to_string(),
            title: unquoted(title.trim()).to_string(),
            parent,
            direction: None,
            classes: Vec::new(),
            is_collapsed: false,
        });
    }

    /// A node belongs to the first subgraph closed around a place that names it.
    fn close_group(&mut self) -> Result<(), Error> {
        let Some((group, named)) = self.open.pop() else {
            return Err(self.cursor.error("'end' without a subgraph"));
        };
        for node in named {
            self.nodes[node].group.get_or_insert(group);
        }
        Ok(())
    }

    fn class_def(&mut self) {
        let line = self.cursor.directive();
        let (names, style) = line.split_once([' ', '\t']).unwrap_or((line, ""));
        let style = Style::read(style);
        for name in names.split(',') {
            self.classes.insert(name.trim().to_string(), style.clone());
        }
    }

    fn link_style(&mut self) {
        let line = self.cursor.directive();
        let (links, style) = line.split_once([' ', '\t']).unwrap_or((line, ""));
        let style = Style::read(style);
        for link in links.split(',') {
            match link.trim().parse() {
                Ok(index) => self.link_styles.push((Some(index), style.clone())),
                Err(_) if link.trim() == "default" => self.link_styles.push((None, style.clone())),
                Err(_) => {}
            }
        }
    }

    fn add_class(&mut self, id: &str, class: &str) {
        let class = class.trim().to_string();
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.classes.push(class);
        } else if let Some(&node) = self.by_id.get(id) {
            self.nodes[node].classes.push(class);
        } else if let Some(style) = self.classes.get(&class) {
            // a link's
            self.styles.push((id.to_string(), style.clone()));
        }
    }

    /// `A & B --> C -- text --> D`
    fn chain(&mut self) -> Result<(), Error> {
        if self.link_settings() {
            return Ok(());
        }
        let mut from = self.nodes_and()?;
        loop {
            self.cursor.skip_spaces();
            let id = self.link_id();
            if matches!(self.cursor.peek(), None | Some('\n' | ';')) {
                return Ok(());
            }
            let Some(arrow) = self.arrow()? else {
                return Err(self.cursor.unexpected());
            };
            let after_link = self.cursor.clone();
            self.cursor.take_while(char::is_whitespace);
            if self.cursor.is_done() {
                return Err(after_link.unexpected());
            }
            let to = self.nodes_and()?;
            let count = from.len() * to.len();
            self.link_text += count * arrow.text.len();
            if self.links.len() + count > MAX_LINKS || self.link_text > MAX_LINK_TEXT {
                return Err(Error::TooLarge);
            }
            for &from in &from {
                for &to in &to {
                    self.links.push(WrittenLink {
                        id: id.clone(),
                        from,
                        to,
                        arrow: arrow.clone(),
                    });
                }
            }
            from = to;
        }
    }

    /// The name before a link: `e1@-->`.
    fn link_id(&mut self) -> Option<String> {
        let mut ahead = self.cursor.clone();
        let id = name(&mut ahead);
        (!id.is_empty() && ahead.eat("@")).then(|| {
            self.cursor = ahead;
            id
        })
    }

    /// Moves past `e1@{ animate: true }`, which a picture can't show.
    fn link_settings(&mut self) -> bool {
        let mut ahead = self.cursor.clone();
        let id = name(&mut ahead);
        let is_link = self
            .links
            .iter()
            .any(|link| link.id.as_deref() == Some(&id));
        let is_read = is_link && ahead.eat("@{") && ahead.until_outside_quotes('}').is_some();
        if is_read {
            self.cursor = ahead;
        }
        is_read
    }

    fn nodes_and(&mut self) -> Result<Vec<usize>, Error> {
        let mut nodes = vec![self.node()?];
        loop {
            let before = self.cursor.clone();
            self.cursor.take_while(char::is_whitespace);
            if !self.cursor.eat("&") {
                self.cursor = before;
                return Ok(nodes);
            }
            self.cursor.take_while(char::is_whitespace);
            nodes.push(self.node()?);
        }
    }

    fn node(&mut self) -> Result<usize, Error> {
        let id = name(&mut self.cursor);
        if id.is_empty() {
            return Err(self.cursor.unexpected());
        }
        let node = *self.by_id.entry(id.clone()).or_insert_with(|| {
            self.nodes.push(Written {
                text: id.clone(),
                id: id.clone(),
                shape: Shape::named("rect").expect("it is in the table"),
                is_described: false,
                classes: Vec::new(),
                group: None,
            });
            self.nodes.len() - 1
        });
        if let Some((_, named)) = self.open.last_mut() {
            named.push(node);
        }
        if let Some((text, shape)) = self.bracketed() {
            let written = &mut self.nodes[node];
            written.text = text;
            written.shape = Shape::named(shape).expect("the brackets' shapes are in the table");
            written.is_described = true;
        }
        if self.cursor.eat("@{") {
            let Some(text) = self.cursor.until_outside_quotes('}') else {
                return Err(self.cursor.error("'@{' has no '}'"));
            };
            self.set(node, &id, text)?;
        }
        while self.cursor.eat(":::") || self.cursor.eat(",") {
            // a name as a node's is, which ends where a link starts
            let class = name(&mut self.cursor);
            self.nodes[node].classes.push(class);
        }
        Ok(node)
    }

    /// What `id@{ shape: ..., label: ... }` says of a node or a subgraph.
    fn set(&mut self, node: usize, id: &str, text: &str) -> Result<(), Error> {
        let settings = settings(text);
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.is_collapsed |= settings.contains(&("view".into(), "collapsed".into()));
            return Ok(());
        }
        for (name, value) in settings {
            let written = &mut self.nodes[node];
            match name.as_str() {
                "label" => written.text = value,
                "shape" => match Shape::named(&value) {
                    Some(shape) => written.shape = shape,
                    None => return Err(self.cursor.error(format!("no shape is called '{value}'"))),
                },
                _ => {}
            }
            self.nodes[node].is_described = true;
        }
        Ok(())
    }

    /// The text in brackets after a node's name, and the shape they stand for.
    fn bracketed(&mut self) -> Option<(String, &'static str)> {
        for (open, close, shape) in BRACKETS {
            let mut ahead = self.cursor.clone();
            if !ahead.eat(open) {
                continue;
            }
            ahead.take_while(char::is_whitespace);
            let text = if ahead.eat("\"") {
                let text = ahead.until("\"");
                ahead.take_while(char::is_whitespace);
                text.filter(|_| ahead.eat(close))
            } else {
                ahead.until(close).filter(|text| !text.contains('\n'))
            };
            if let Some(text) = text {
                self.cursor = ahead;
                return Some((text.to_string(), shape));
            }
        }
        None
    }

    /// The link that comes next; `None` when nothing that looks like one does.
    fn arrow(&mut self) -> Result<Option<Arrow>, Error> {
        let mut ahead = self.cursor.clone();
        let start = match ahead.peek() {
            Some('<') => Head::Arrow,
            Some('x') => Head::Cross,
            Some('o') => Head::Circle,
            _ => Head::None,
        };
        if start != Head::None {
            ahead.take_while(one());
        }
        let Some(mut arrow) = body(&mut ahead) else {
            return Ok(None);
        };
        if arrow.length == 0 {
            // opened, with its text before it is closed: `-- text -->`
            arrow = self.around_text(&mut ahead, arrow.line)?;
        }
        arrow.start = start;
        self.cursor = ahead;
        let before = self.cursor.clone();
        self.cursor.skip_spaces();
        if self.cursor.eat("|") {
            let Some(text) = self.cursor.until_outside_quotes('|') else {
                return Err(self.cursor.error("the link's text has no closing '|'"));
            };
            arrow.text = unquoted(text.trim()).to_string();
        } else {
            self.cursor = before;
        }
        Ok(Some(arrow))
    }

    fn around_text(&self, ahead: &mut Cursor, line: Line) -> Result<Arrow, Error> {
        let closing = match line {
            Line::Thick => "==",
            Line::Dotted => ".-",
            _ => "--",
        };
        ahead.take_while(char::is_whitespace);
        let quoted = ahead.eat("\"").then(|| ahead.until("\"")).flatten();
        let mut text = quoted.unwrap_or_default().to_string();
        let start = ahead.clone();
        while !ahead.is_done() && !ahead.rest().starts_with('\n') {
            if ahead.rest().starts_with(closing) {
                let mut end = ahead.clone();
                let read = body(&mut end).filter(|arrow| arrow.length > 0);
                if let Some(arrow) = read.filter(|arrow| arrow.line == line) {
                    let length = start.rest().len() - ahead.rest().len();
                    let read = &start.rest()[..length];
                    // a longer dotted link's other dots
                    let words = if line == Line::Dotted {
                        read.trim_end_matches('.')
                    } else {
                        read
                    };
                    text.push_str(words.trim());
                    *ahead = end;
                    return Ok(Arrow {
                        text,
                        length: arrow.length + read.len() - words.len(),
                        ..arrow
                    });
                }
            }
            ahead.take_while(one());
        }
        Err(self.cursor.error("a link is not finished"))
    }

    /// The chart, with classes and styles put on what they name, and links to a subgraph's name
    /// led to the subgraph.
    fn finish(mut self) -> Flowchart {
        let group_named: HashMap<&str, usize> = self
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| (group.id.as_str(), index))
            .collect();
        let hidden_in = |mut group: Option<usize>| {
            let mut outermost = None;
            while let Some(at) = group {
                if self.groups[at].is_collapsed {
                    outermost = Some(at);
                }
                group = self.groups[at].parent;
            }
            outermost
        };
        let style_of = |id: &str, classes: &[String]| {
            let all = self.classes.get("default").into_iter();
            let named = classes.iter().filter_map(|class| self.classes.get(class));
            let own = self.styles.iter().filter(|(name, _)| name == id);
            all.chain(named)
                .chain(own.map(|(_, style)| style))
                .fold(Style::default(), Style::with)
        };
        let mut targets = Vec::new();
        for node in &self.nodes {
            let named = group_named
                .get(node.id.as_str())
                .filter(|_| !node.is_described);
            let target = match (named, hidden_in(node.group)) {
                (Some(&group), _) => Target::Group(hidden_in(Some(group)).unwrap_or(group)),
                (None, Some(group)) => Target::Group(group),
                (None, None) => {
                    self.chart.nodes.push(Node {
                        label: Label::new(&node.text, WRAP_WIDTH),
                        shape: node.shape,
                        style: style_of(&node.id, &node.classes),
                        group: node.group,
                    });
                    Target::Node(self.chart.nodes.len() - 1)
                }
            };
            targets.push(target);
        }
        let of_all = self.link_styles.iter().filter(|(at, _)| at.is_none());
        let of_all = of_all
            .map(|(_, style)| style)
            .fold(Style::default(), Style::with);
        // one name can be on many links
        let mut own: HashMap<&str, Style> = HashMap::new();
        for id in self.links.iter().filter_map(|link| link.id.as_deref()) {
            own.entry(id).or_insert_with(|| style_of(id, &[]));
        }
        for (index, link) in self.links.iter().enumerate() {
            let (from, to) = (targets[link.from], targets[link.to]);
            if from == to && matches!(from, Target::Group(_)) {
                // inside a collapsed subgraph
                continue;
            }
            let of_this = self.link_styles.iter().filter(|(at, _)| *at == Some(index));
            let own = link.id.as_deref().and_then(|id| own.get(id));
            let style = of_this
                .map(|(_, style)| style)
                .chain(own)
                .fold(of_all.clone(), Style::with);
            self.chart.links.push(Link {
                from,
                to,
                line: link.arrow.line,
                start: link.arrow.start,
                end: link.arrow.end,
                length: link.arrow.length.min(MAX_LENGTH),
                label: Label::new(&link.arrow.text, WRAP_WIDTH),
                style,
            });
        }
        // a subgraph inside a collapsed one is not shown; the rest get new numbers
        let mut numbers = vec![None; self.groups.len()];
        for (index, group) in self.groups.iter().enumerate() {
            if hidden_in(group.parent).is_some() {
                continue;
            }
            numbers[index] = Some(self.chart.groups.len());
            self.chart.groups.push(Subgraph {
                title: Label::new(&group.title, WRAP_WIDTH),
                style: style_of(&group.id, &group.classes),
                parent: group.parent.and_then(|parent| numbers[parent]),
                direction: group.direction,
            });
        }
        let renumber = |target: &mut Target| {
            if let Target::Group(group) = target {
                *group = numbers[*group].expect("links lead to subgraphs that are shown");
            }
        };
        for link in &mut self.chart.links {
            renumber(&mut link.from);
            renumber(&mut link.to);
        }
        for node in &mut self.chart.nodes {
            node.group = node.group.and_then(|group| numbers[group]);
        }
        self.chart
    }
}

/// Takes one char.
fn one() -> impl FnMut(char) -> bool {
    let mut is_first = true;
    move |_| std::mem::replace(&mut is_first, false)
}

/// The name of a node. A dash or dot in it is followed by more of the name; others start a link.
fn name(cursor: &mut Cursor) -> String {
    let rest = cursor.rest();
    let mut end = 0;
    for (at, c) in rest.char_indices() {
        let next = rest[at + c.len_utf8()..].chars().next();
        let goes_on = matches!(c, '-' | '.') && at > 0 && next.is_some_and(char::is_alphanumeric);
        let is_name = c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace());
        if !is_name && !goes_on {
            break;
        }
        end = at + c.len_utf8();
    }
    cursor.eat(&rest[..end]);
    rest[..end].to_string()
}

/// A link's line and the head at its end. Its length is 0 when it only opens one with text.
fn body(cursor: &mut Cursor) -> Option<Arrow> {
    let count = |cursor: &mut Cursor, wanted: char| cursor.take_while(|c| c == wanted).len();
    let tildes = count(cursor, '~');
    if tildes >= 3 {
        return Some(Arrow {
            line: Line::Hidden,
            length: tildes - 2,
            ..Arrow::default()
        });
    }
    let (line, strokes) = if cursor.rest().starts_with("==") {
        (Line::Thick, count(cursor, '='))
    } else if cursor.rest().starts_with("--") {
        (Line::Solid, count(cursor, '-'))
    } else if cursor.rest().starts_with("-.") || cursor.rest().starts_with('.') {
        cursor.eat("-");
        let dots = count(cursor, '.');
        // one more than the dots, as the others have one more stroke than their length
        (Line::Dotted, if cursor.eat("-") { dots + 2 } else { 0 })
    } else {
        return None;
    };
    let end = match cursor.peek() {
        _ if strokes == 0 => Head::None,
        Some('>') => Head::Arrow,
        Some('x') => Head::Cross,
        Some('o') => Head::Circle,
        _ => Head::None,
    };
    let length = match (line, end) {
        (Line::Dotted, _) => strokes.saturating_sub(2),
        (_, Head::None) => strokes - 2,
        _ => strokes - 1,
    };
    if end != Head::None {
        cursor.take_while(one());
    }
    Some(Arrow {
        line,
        end,
        length,
        ..Arrow::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(text: &str) -> Flowchart {
        read(&Source::read(text)).unwrap()
    }

    fn words(label: &Label) -> String {
        let runs = label.lines.iter().flatten().map(|run| run.text.as_str());
        runs.collect::<Vec<_>>().join("|")
    }

    fn links(chart: &Flowchart) -> Vec<(Target, Target, String)> {
        let links = chart.links.iter();
        links.map(|l| (l.from, l.to, words(&l.label))).collect()
    }

    #[test]
    fn brackets_give_a_node_its_shape() {
        let cases = [
            ("a[x]", "rect"),
            ("a(x)", "rounded"),
            ("a([x])", "stadium"),
            ("a[[x]]", "fr-rect"),
            ("a[(x)]", "cyl"),
            ("a((x))", "circle"),
            ("a(((x)))", "dbl-circ"),
            ("a>x]", "odd"),
            ("a{x}", "diam"),
            ("a{{x}}", "hex"),
            ("a[/x/]", "lean-r"),
            ("a[\\x\\]", "lean-l"),
            ("a[/x\\]", "trap-b"),
            ("a[\\x/]", "trap-t"),
            ("a[\"x\"]", "rect"),
            ("a@{ shape: cloud, label: \"x\" }", "cloud"),
        ];
        for (text, shape) in cases {
            let chart = chart(&format!("graph\n{text}"));
            assert_eq!(format!("{:?}", chart.nodes[0].shape), shape, "{text}");
            assert_eq!(words(&chart.nodes[0].label), "x", "{text}");
        }
        assert_eq!(
            words(&chart("graph\na[/usr/bin]").nodes[0].label),
            "/usr/bin"
        );
    }

    #[test]
    fn links_have_a_line_heads_and_a_length() {
        use Head::{Arrow, Circle, Cross, None};
        let cases = [
            ("a-->b", Line::Solid, None, Arrow, 1),
            ("a---b", Line::Solid, None, None, 1),
            ("a---->b", Line::Solid, None, Arrow, 3),
            ("a==>b", Line::Thick, None, Arrow, 1),
            ("a=====b", Line::Thick, None, None, 3),
            ("a-.->b", Line::Dotted, None, Arrow, 1),
            ("a-...-b", Line::Dotted, None, None, 3),
            ("a --x b", Line::Solid, None, Cross, 1),
            ("a o--o b", Line::Solid, Circle, Circle, 1),
            ("a <--> b", Line::Solid, Arrow, Arrow, 1),
            ("a ~~~ b", Line::Hidden, None, None, 1),
        ];
        for (text, line, start, end, length) in cases {
            let chart = chart(&format!("graph\n{text}"));
            let link = &chart.links[0];
            let read = (link.line, link.start, link.end, link.length);
            assert_eq!(read, (line, start, end, length), "{text}");
            assert_eq!(chart.nodes.len(), 2, "{text}");
        }
    }

    #[test]
    fn a_link_has_its_text_in_the_middle_or_after_it() {
        for text in [
            "a-- x y -->b",
            "a -->|x y| b",
            "a == x y ==> b",
            "a -. x y .-> b",
            "a -- \"x y\" --> b",
            "a e1@-->|\"x y\"| b",
        ] {
            let (a, b) = (Target::Node(0), Target::Node(1));
            let expected = [(a, b, "x y".to_string())];
            assert_eq!(links(&chart(&format!("graph\n{text}"))), expected, "{text}");
        }
    }

    #[test]
    fn chains_join_every_node_to_every_next_one() {
        let chart = chart("graph LR; a & b --> c-d --> e;");
        assert_eq!(chart.direction, Direction::Right);
        assert_eq!(chart.nodes.len(), 4);
        assert_eq!(chart.links.len(), 3);
    }

    #[test]
    fn a_node_is_in_the_subgraph_that_names_it_first() {
        let text = "graph\nx-->a\nsubgraph one [First one]\na\nsubgraph two\nb\nend\nend\n\
                    subgraph three\ndirection LR\na-->c\nend\none --> c";
        let chart = chart(text);
        let groups: Vec<Option<usize>> = chart.nodes.iter().map(|node| node.group).collect();
        assert_eq!(groups, [None, Some(0), Some(1), Some(2)]);
        assert_eq!(words(&chart.groups[0].title), "First one");
        assert_eq!(chart.groups[1].parent, Some(0));
        assert_eq!(chart.groups[2].direction, Some(Direction::Right));
        assert_eq!(chart.links[2].from, Target::Group(0));
    }

    #[test]
    fn a_collapsed_subgraph_hides_what_is_in_it() {
        let text = "graph\nsubgraph one\na-->b\nend\nb-->c\none@{ view: collapsed }";
        let chart = chart(text);
        assert_eq!(chart.nodes.len(), 1);
        let expected = [(Target::Group(0), Target::Node(0), String::new())];
        assert_eq!(links(&chart), expected);
    }

    #[test]
    fn classes_and_styles_colour_what_they_name() {
        let text = "graph\na:::hot --> b\nclassDef hot,warm fill:red,stroke:blue\nclass b warm\n\
                    style a fill:green\nlinkStyle 0 stroke:pink";
        let chart = chart(text);
        assert_eq!(chart.nodes[0].style.fill.as_deref(), Some("green"));
        assert_eq!(chart.nodes[0].style.stroke.as_deref(), Some("blue"));
        assert_eq!(chart.nodes[1].style.fill.as_deref(), Some("red"));
        assert_eq!(chart.links[0].style.stroke.as_deref(), Some("pink"));
    }

    #[test]
    fn a_links_settings_are_no_node() {
        let chart = chart("graph\na e1@--> b\ne1@{ animate: true }");
        assert_eq!((chart.nodes.len(), chart.links.len()), (2, 1));
    }

    #[test]
    fn a_mistake_is_named_with_its_line() {
        let error = |text: &str| match read(&Source::read(text)) {
            Err(Error::Invalid { line, message }) => (line, message),
            other => panic!("expected a mistake, got {other:?}"),
        };
        assert_eq!(
            error("graph\na --> "),
            (2, "something is missing at the end of the line".into())
        );
        assert_eq!(
            error("graph\na\nsubgraph x\nb").1,
            "a subgraph has no 'end'"
        );
        assert_eq!(error("graph\na b").0, 2);
        assert_eq!(
            error("graph\na@{ shape: blob }").1,
            "no shape is called 'blob'"
        );
    }
}
