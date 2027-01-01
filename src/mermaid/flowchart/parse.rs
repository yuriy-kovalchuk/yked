//! Reading a flowchart's text.

use std::collections::HashMap;

use super::Flowchart;
use crate::mermaid::Error;
use crate::mermaid::chart::embedded::{self, Embedded};
use crate::mermaid::chart::grid::{Grid, Place};
use crate::mermaid::chart::shape::Shape;
use crate::mermaid::chart::styles::Styles;
use crate::mermaid::chart::written::{Arrow, arrow, bracketed};
use crate::mermaid::chart::{
    Direction, Frame, Ground, Group, Link, MAX_DEPTH, MAX_LINKS, MAX_NODES, Shaped, Target,
};
use crate::mermaid::label::{Label, WRAP_WIDTH};
use crate::mermaid::source::{Cursor, Source, settings, unquoted};
use crate::mermaid::svg::Style;

/// The text on all links together; one text can be on many.
const MAX_LINK_TEXT: usize = 200_000;
/// A link keeps its ends at most this many ranks apart.
const MAX_LENGTH: usize = 30;

pub fn read(source: &Source) -> Result<Flowchart, Error> {
    let mut parser = Parser {
        source,
        is_agentic: source.kind.starts_with("agentflow"),
        cursor: source.cursor(),
        chart: Flowchart::default(),
        nodes: Vec::new(),
        links: Vec::new(),
        groups: Vec::new(),
        by_id: HashMap::new(),
        open: Vec::new(),
        link_text: 0,
        styles: Styles::default(),
        link_styles: Vec::new(),
    };
    parser.chart.grid = Grid::read(&source.config)?;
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
    embedded: Option<Embedded>,
    group: Option<usize>,
    /// Whether it is in no subgraph, whichever names it.
    is_global: bool,
    place: Place,
}

struct WrittenLink {
    id: Option<String>,
    /// Indexes of [`Parser::nodes`].
    from: usize,
    to: usize,
    arrow: Arrow,
}

struct WrittenGroup {
    id: String,
    title: String,
    parent: Option<usize>,
    direction: Option<Direction>,
    is_collapsed: bool,
    place: Place,
}

/// What the text is in, up to its `end`.
enum Open {
    /// A subgraph, and the nodes named in it.
    Group(usize, Vec<usize>),
    /// A place for nodes that are in no subgraph.
    Global,
}

struct Parser<'a> {
    source: &'a Source,
    /// Whether it is an agentflow: a flowchart with a few words of its own.
    is_agentic: bool,
    cursor: Cursor<'a>,
    chart: Flowchart,
    nodes: Vec<Written>,
    links: Vec<WrittenLink>,
    groups: Vec<WrittenGroup>,
    by_id: HashMap<String, usize>,
    open: Vec<Open>,
    /// How much text is on the links so far.
    link_text: usize,
    styles: Styles,
    /// What `linkStyle` says; `None` for all links.
    link_styles: Vec<(Option<usize>, Style)>,
}

/// What an agentflow calls some shapes.
const AGENTIC_SHAPES: [(&str, &str); 6] = [
    ("task", "rounded"),
    ("tool", "fr-rect"),
    ("input", "lean-r"),
    ("decision", "diam"),
    ("refdoc", "lin-doc"),
    ("action", "hex"),
];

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
        if let Some(written) = embedded::read(&mut self.cursor, self.source)? {
            let node = self.named(written.id);
            let node = &mut self.nodes[node];
            node.text = written.title;
            node.embedded = Some(written.embedded);
            node.is_described = true;
            return Ok(());
        }
        match self.keyword() {
            "global" => self.open.push(Open::Global),
            "connector" => self.chain()?,
            "subgraph" | "flow" => self.open_group(),
            "end" => self.close_group()?,
            "direction" => {
                let direction = Direction::named(self.cursor.directive());
                if let Some(Open::Group(group, _)) = self.open.last() {
                    self.groups[*group].direction = direction;
                }
            }
            "classDef" => self.styles.define(self.cursor.directive()),
            "class" => self.styles.classify(self.cursor.directive()),
            "style" => self.styles.style(self.cursor.directive()),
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
        const AGENTIC: [&str; 3] = ["flow", "global", "connector"];
        let own = if self.is_agentic { &AGENTIC[..] } else { &[] };
        for &keyword in KEYWORDS.iter().chain(own) {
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
        let parent = match self.open.last() {
            Some(&Open::Group(group, _)) => Some(group),
            _ => None,
        };
        self.open.push(Open::Group(self.groups.len(), Vec::new()));
        self.groups.push(WrittenGroup {
            id: unquoted(id).to_string(),
            title: unquoted(title.trim()).to_string(),
            parent,
            direction: None,
            is_collapsed: false,
            place: Place::default(),
        });
    }

    /// A node belongs to the first subgraph closed around a place that names it.
    fn close_group(&mut self) -> Result<(), Error> {
        let Some(open) = self.open.pop() else {
            return Err(self.cursor.error("'end' without a subgraph"));
        };
        if let Open::Group(group, named) = open {
            for node in named {
                self.nodes[node].group.get_or_insert(group);
            }
        }
        Ok(())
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
            let Some(arrow) = arrow(&mut self.cursor)? else {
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
        let id = ahead.name().to_string();
        (!id.is_empty() && ahead.eat("@")).then(|| {
            self.cursor = ahead;
            id
        })
    }

    /// Moves past `e1@{ animate: true }`, which a picture can't show.
    fn link_settings(&mut self) -> bool {
        let mut ahead = self.cursor.clone();
        let id = ahead.name().to_string();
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

    /// The node called `id`, which is there from now on.
    fn named(&mut self, id: &str) -> usize {
        let node = *self.by_id.entry(id.to_string()).or_insert_with(|| {
            self.nodes.push(Written {
                text: id.to_string(),
                id: id.to_string(),
                shape: Shape::named("rect").expect("it is in the table"),
                is_described: false,
                embedded: None,
                group: None,
                is_global: false,
                place: Place::default(),
            });
            self.nodes.len() - 1
        });
        match self.open.last_mut() {
            Some(Open::Group(_, named)) => named.push(node),
            Some(Open::Global) => self.nodes[node].is_global = true,
            None => {}
        }
        node
    }

    fn node(&mut self) -> Result<usize, Error> {
        let id = self.cursor.name().to_string();
        if id.is_empty() {
            return Err(self.cursor.unexpected());
        }
        let node = self.named(&id);
        if let Some((text, shape)) = bracketed(&mut self.cursor) {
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
            let class = self.cursor.name().to_string();
            self.styles.give(&id, &class);
        }
        Ok(node)
    }

    /// What `id@{ shape: ..., label: ... }` says of a node or a subgraph.
    fn set(&mut self, node: usize, id: &str, text: &str) -> Result<(), Error> {
        let settings = settings(text);
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.is_collapsed |= settings.contains(&("view".into(), "collapsed".into()));
            return match self.chart.grid {
                Some(_) => set_place(&mut group.place, &settings, &self.cursor),
                None => Ok(()),
            };
        }
        if self.chart.grid.is_some() {
            set_place(&mut self.nodes[node].place, &settings, &self.cursor)?;
        }
        for (name, value) in settings {
            let written = &mut self.nodes[node];
            match name.as_str() {
                "label" => written.text = value,
                "shape" => match Shape::named(&value) {
                    Some(shape) => written.shape = shape,
                    None if self.is_agentic => {
                        let mut own = AGENTIC_SHAPES.iter();
                        let own = own.find(|(name, _)| *name == value);
                        let shape = own.and_then(|(_, shape)| Shape::named(shape));
                        let error = || self.cursor.error(format!("no shape is called '{value}'"));
                        written.shape = shape.ok_or_else(error)?;
                    }
                    None => return Err(self.cursor.error(format!("no shape is called '{value}'"))),
                },
                _ => {}
            }
            self.nodes[node].is_described = true;
        }
        Ok(())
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
        let mut targets = Vec::new();
        // the subgraphs that links name themselves, not through something folded in them
        let mut is_itself = Vec::new();
        for node in &mut self.nodes {
            let named = group_named
                .get(node.id.as_str())
                .filter(|_| !node.is_described);
            let target = match (named, hidden_in(node.group.filter(|_| !node.is_global))) {
                (Some(&group), _) => Target::Group(hidden_in(Some(group)).unwrap_or(group)),
                (None, Some(group)) => Target::Group(group),
                (None, None) => {
                    self.chart.nodes.push(Shaped {
                        embedded: node.embedded.take(),
                        ..Shaped::new(
                            Label::new(&node.text, WRAP_WIDTH),
                            node.shape,
                            Ground::Node,
                            self.styles.of(&node.id),
                            node.group.filter(|_| !node.is_global),
                        )
                    });
                    let target = Target::Node(self.chart.nodes.len() - 1);
                    if let Some(grid) = &mut self.chart.grid {
                        grid.place(target, &node.id, node.place);
                    }
                    target
                }
            };
            let group = named.copied();
            is_itself.push(group.is_some_and(|group| target == Target::Group(group)));
            targets.push(target);
        }
        let of_all = self.link_styles.iter().filter(|(at, _)| at.is_none());
        let of_all = of_all
            .map(|(_, style)| style)
            .fold(Style::default(), Style::with);
        // one name can be on many links
        let mut own: HashMap<&str, Style> = HashMap::new();
        for id in self.links.iter().filter_map(|link| link.id.as_deref()) {
            own.entry(id).or_insert_with(|| self.styles.of(id));
        }
        for (index, link) in self.links.iter().enumerate() {
            let (from, to) = (targets[link.from], targets[link.to]);
            let is_written = link.from == link.to && is_itself[link.from];
            if from == to && matches!(from, Target::Group(_)) && !is_written {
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
                line: link.arrow.line,
                start: link.arrow.start,
                end: link.arrow.end,
                length: link.arrow.length.min(MAX_LENGTH),
                label: Label::new(&link.arrow.text, WRAP_WIDTH),
                style,
                ..Link::new(from, to)
            });
        }
        // a subgraph inside a collapsed one is not shown; the rest get new numbers
        let mut numbers = vec![None; self.groups.len()];
        for (index, group) in self.groups.iter().enumerate() {
            if hidden_in(group.parent).is_some() {
                continue;
            }
            numbers[index] = Some(self.chart.groups.len());
            if let Some(grid) = &mut self.chart.grid {
                let target = Target::Group(self.chart.groups.len());
                grid.place(target, &group.id, group.place);
            }
            self.chart.groups.push(Group {
                title: Label::new(&group.title, WRAP_WIDTH),
                style: self.styles.of(&group.id),
                parent: group.parent.and_then(|parent| numbers[parent]),
                direction: group.direction,
                frame: Frame::Box,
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

/// Takes in what `settings` say of a place in a grid.
fn set_place(
    place: &mut Place,
    settings: &[(String, String)],
    cursor: &Cursor,
) -> Result<(), Error> {
    let mut settings = settings.iter();
    let set = settings.try_for_each(|(name, value)| place.set(name, value));
    set.map_err(|message| cursor.error(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::chart::Line;
    use crate::mermaid::svg::Head;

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
    fn an_agentflow_has_words_of_its_own() {
        let text = "agentflow LR\nflow a[\"A\"]\nt@{ shape: tool, params: \"x :: Y\" } --> s\nend\n\
                    global\ns@{ shape: refdoc }\nend\nconnector c[\"C\"]\nc@{ protocol: http }\n\
                    flow b\ns --> u\nend\nb@{ view: collapsed }";
        let chart = chart(text);
        let groups: Vec<_> = chart.nodes.iter().map(|node| node.group).collect();
        assert_eq!(groups, [Some(0), None, None]);
        assert_eq!(format!("{:?}", chart.nodes[0].shape), "fr-rect");
        assert_eq!(chart.links[1].to, Target::Group(1));
        // in a flowchart these are names as others are
        assert_eq!(
            super::tests::chart("graph\nflow --> global\nconnector")
                .nodes
                .len(),
            3
        );
    }

    #[test]
    fn a_node_can_hold_a_diagram() {
        let text = "graph\na --> b\nmermaid b[\"T\"] {\n ---\n title: x\n ---\n json\n {\n \"c\": {\n\
                    \"d\": 1 }\n }\n}\nb:::x --> mermaid\nclassDef x fill:red";
        // `}` at the start of a line is matched with the `{` at the end of one
        let text = text.replace("\"d\": 1 }\n }", "\"d\": 1\n }\n }");
        let chart = chart(&text);
        assert_eq!((chart.nodes.len(), chart.links.len()), (3, 2));
        let node = &chart.nodes[1];
        assert!(
            node.embedded
                .as_ref()
                .is_some_and(|inner| inner.size.width > 50.0)
        );
        assert_eq!(
            (words(&node.label).as_str(), node.style.fill.as_deref()),
            ("T", Some("red"))
        );
        for (inner, line) in [("graph\na b", 4), ("what", 3), ("", 2)] {
            let text = format!("graph\nmermaid a {{\n{inner}\n}}");
            let found = match read(&Source::read(&text)) {
                Err(Error::Invalid { line, .. }) => line,
                other => panic!("{other:?}"),
            };
            assert!(found.abs_diff(line) < 2, "{inner}: {found}");
        }
        let nested = |count: usize| {
            format!(
                "graph\n{}a\n{}",
                "mermaid a {\ngraph\n".repeat(count),
                "}\n".repeat(count)
            )
        };
        assert!(read(&Source::read(&nested(4))).is_ok());
        assert_eq!(read(&Source::read(&nested(5))).err(), Some(Error::TooLarge));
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
