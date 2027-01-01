//! Reading a C4 diagram's text, which is calls: `Person(id, "Name", "What they do")`.

use std::collections::HashMap;

use super::{Element, Form, WIDTH};
use crate::mermaid::Error;
use crate::mermaid::chart::{Builder, Chart, Frame, Line, Link, Shaped, Target};
use crate::mermaid::label::Label;
use crate::mermaid::source::{Cursor, Source, split_outside_quotes, unquoted};
use crate::mermaid::svg::{Head, Style};

/// What only moves things about, or is about what Mermaid does not draw either.
const IGNORED: [&str; 6] = ["Lay_", "LAYOUT_", "SHOW_", "HIDE_", "Add", "Set"];

pub fn read(source: &Source) -> Result<Chart<Shaped>, Error> {
    let mut reader = Reader {
        chart: Builder::new(),
        relations: Vec::new(),
        looks: HashMap::new(),
        is_numbered: source.kind == "C4Dynamic",
        in_row: (4, 2),
    };
    let mut cursor = source.cursor();
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            break;
        }
        reader.statement(&mut cursor)?;
        reader.chart.check()?;
    }
    if reader.chart.innermost().is_some() {
        return Err(cursor.error("a boundary is not closed"));
    }
    for (ends, mut link) in reader.relations {
        if let Some(look) = reader.looks.get(&ends) {
            link.style = look.clone();
        }
        reader.chart.link(link);
    }
    reader.chart.check()?;
    let mut chart = reader.chart.finish();
    in_rows(&mut chart, reader.in_row);
    Ok(chart)
}

type Ends = (String, String);

struct Reader {
    chart: Builder<Element>,
    relations: Vec<(Ends, Link)>,
    /// What `UpdateRelStyle` says of the relations between two.
    looks: HashMap<Ends, Style>,
    is_numbered: bool,
    /// How many boxes and how many boundaries stand side by side when nothing joins them.
    in_row: (usize, usize),
}

/// What stands in a call's brackets: `a, "b", $tags="c"`.
struct Arguments<'a> {
    plain: Vec<&'a str>,
    named: Vec<(&'a str, &'a str)>,
}

impl<'a> Arguments<'a> {
    fn read(text: &'a str) -> Self {
        let (mut plain, mut named) = (Vec::new(), Vec::new());
        for part in split_outside_quotes(text, ',') {
            let pair = part.strip_prefix('$').and_then(|part| part.split_once('='));
            match pair {
                Some((name, value)) => named.push((name.trim(), unquoted(value.trim()))),
                None => plain.push(unquoted(part)),
            }
        }
        Self { plain, named }
    }

    /// The one called `name`, or else the one at `place`; "" without either.
    fn get(&self, place: usize, name: &str) -> &'a str {
        let named = self.named.iter().find(|(other, _)| *other == name);
        let value = named
            .map(|&(_, value)| value)
            .or(self.plain.get(place).copied());
        value.unwrap_or_default()
    }
}

impl Reader {
    fn statement(&mut self, cursor: &mut Cursor) -> Result<(), Error> {
        let here = cursor.clone();
        if cursor.eat("}") {
            let is_closed = self.chart.leave();
            return is_closed
                .then_some(())
                .ok_or_else(|| here.error("no boundary is open here"));
        }
        if let Some(_title) = cursor.keyword(&["title"]) {
            self.chart.title = Some(cursor.line().to_string());
            return Ok(());
        }
        if self.chart.reads_common(cursor) {
            return Ok(());
        }
        let name = cursor.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
        cursor.skip_spaces();
        if !cursor.eat("(") {
            return Err(here.unexpected());
        }
        let text = cursor.until_outside_quotes(')');
        let arguments = Arguments::read(text.ok_or_else(|| here.error("'(' is not closed"))?);
        if self.reads_boundary(name, &arguments) {
            cursor.take_while(char::is_whitespace);
            let is_open = cursor.eat("{");
            return is_open
                .then_some(())
                .ok_or_else(|| here.error("a boundary has no '{'"));
        }
        if name.starts_with("Rel") || name.starts_with("BiRel") {
            self.relation(name, &arguments);
        } else if name.eq_ignore_ascii_case("UpdateElementStyle") {
            let look = look(
                &arguments,
                &[("bgColor", 1), ("fontColor", 2), ("borderColor", 3)],
            );
            self.chart
                .styles
                .style(&format!("{} {look}", arguments.get(0, "elementName")));
        } else if name.eq_ignore_ascii_case("UpdateRelStyle") {
            let ends = (
                arguments.get(0, "from").into(),
                arguments.get(1, "to").into(),
            );
            let look = look(&arguments, &[("textColor", 2), ("lineColor", 3)]);
            let old = self.looks.remove(&ends).unwrap_or_default();
            self.looks.insert(ends, old.with(&Style::read(&look)));
        } else if name == "UpdateLayoutConfig" {
            let count = |place, name, old| {
                let count = arguments.get(place, name).parse::<usize>();
                count.map_or(old, |count| count.max(1))
            };
            self.in_row = (
                count(0, "c4ShapeInRow", self.in_row.0),
                count(1, "c4BoundaryInRow", self.in_row.1),
            );
        } else if let Some((element, place)) = element(name) {
            self.element(element, place, &arguments);
        } else if !IGNORED.iter().any(|ignored| name.starts_with(ignored)) {
            return Err(here.unexpected());
        }
        Ok(())
    }

    /// Goes into a boundary or a node of a deployment, if `name` is one's.
    fn reads_boundary(&mut self, name: &str, arguments: &Arguments) -> bool {
        let own = || arguments.get(2, "type").to_string();
        let is_node = ["Deployment_Node", "Node", "Node_L", "Node_R"].contains(&name);
        let kind = match name {
            "Boundary" => own(),
            _ if is_node => own(),
            _ => match name.strip_suffix("_Boundary") {
                Some(kind) => kind.to_lowercase(),
                None => return false,
            },
        };
        let mut title = Label::new(arguments.get(1, "label"), WIDTH).bold();
        if !kind.is_empty() {
            title = title.over(Label::new(&format!("[{kind}]"), WIDTH));
        }
        let group = self.chart.enter(arguments.get(0, "alias"), title);
        if !is_node {
            self.chart.group(group).frame = Frame::Part;
        }
        true
    }

    /// Takes in a box; what it does is at `place`, after its technology if it has one.
    fn element(&mut self, mut element: Element, place: usize, arguments: &Arguments) {
        element.name = arguments.get(1, "label").to_string();
        if place == 3 {
            element.technology = arguments.get(2, "techn").to_string();
        }
        element.description = arguments.get(place, "descr").to_string();
        let item = self.chart.item(arguments.get(0, "alias"));
        *self.chart.draft(item) = element;
    }

    /// `Rel(from, to, "label", "technology")`; `Rel_Back` and `Rel_U` lead the other way, the
    /// first also in its meaning. `RelIndex` has its number first.
    fn relation(&mut self, name: &str, arguments: &Arguments) {
        let first = usize::from(name == "RelIndex");
        let (from, to) = (arguments.get(first, "from"), arguments.get(first + 1, "to"));
        let mut text = arguments.get(first + 2, "label").to_string();
        if self.is_numbered {
            text = format!("{}: {text}", self.relations.len() + 1);
        }
        let mut label = Label::new(&text, WIDTH);
        let technology = arguments.get(first + 3, "techn");
        if !technology.is_empty() {
            label = label.over(Label::new(&format!("[{technology}]"), WIDTH));
        }
        let ends = [from, to].map(|end| Target::Node(self.chart.item(end)));
        let both = name.starts_with("BiRel");
        let is_back = name == "Rel_Back";
        // laid from the upper to the lower one
        let is_up = name.ends_with("_U") || name.ends_with("_Up");
        let (mut start, mut end) = match (both, is_back) {
            (true, _) => (Head::Arrow, Head::Arrow),
            (_, true) => (Head::Arrow, Head::None),
            _ => (Head::None, Head::Arrow),
        };
        let [mut above, mut below] = ends;
        if is_up {
            std::mem::swap(&mut above, &mut below);
            std::mem::swap(&mut start, &mut end);
        }
        let link = Link {
            start,
            end,
            label,
            ..Link::new(above, below)
        };
        self.relations
            .push(((from.to_string(), to.to_string()), link));
    }
}

/// Puts what nothing is joined to in rows, with links that are not drawn from one to the next.
fn in_rows(chart: &mut Chart<Shaped>, (boxes, boundaries): (usize, usize)) {
    let mut is_joined = vec![false; chart.groups.len()];
    let mut is_joined_box = vec![false; chart.nodes.len()];
    for link in &chart.links {
        for end in [link.from, link.to] {
            let mut around = match end {
                Target::Node(node) => {
                    is_joined_box[node] = true;
                    chart.nodes[node].group
                }
                Target::Group(group) => Some(group),
            };
            while let Some(group) = around {
                is_joined[group] = true;
                around = chart.groups[group].parent;
            }
        }
    }
    let mut rows: HashMap<(Option<usize>, bool), Vec<Target>> = HashMap::new();
    for (index, node) in chart
        .nodes
        .iter()
        .enumerate()
        .filter(|&(at, _)| !is_joined_box[at])
    {
        rows.entry((node.group, false))
            .or_default()
            .push(Target::Node(index));
    }
    for (index, group) in chart
        .groups
        .iter()
        .enumerate()
        .filter(|&(at, _)| !is_joined[at])
    {
        rows.entry((group.parent, true))
            .or_default()
            .push(Target::Group(index));
    }
    let mut links = Vec::new();
    for ((_, is_boundary), members) in rows {
        let count = if is_boundary { boundaries } else { boxes };
        links.extend(
            members
                .iter()
                .zip(members.iter().skip(count))
                .map(|(&above, &below)| Link {
                    line: Line::Hidden,
                    ..Link::new(above, below)
                }),
        );
    }
    // a map has no order, and the same text is always drawn alike
    links.sort_by_key(|link| match link.from {
        Target::Node(node) => (0, node),
        Target::Group(group) => (1, group),
    });
    chart.links.extend(links);
}

/// The box a call like `ContainerDb_Ext` makes, and the place of its description.
fn element(name: &str) -> Option<(Element, usize)> {
    let (inner, is_outside) = match name.strip_suffix("_Ext") {
        Some(inner) => (inner, true),
        None => (name, false),
    };
    let (inner, form) = match (inner.strip_suffix("Db"), inner.strip_suffix("Queue")) {
        (Some(inner), _) => (inner, Form::Database),
        (_, Some(inner)) => (inner, Form::Queue),
        _ if inner == "Person" => (inner, Form::Person),
        _ => (inner, Form::Box),
    };
    let (kind, place) = match inner {
        "Person" => ("person", 2),
        "System" => ("system", 2),
        "Container" => ("container", 3),
        "Component" => ("component", 3),
        _ => return None,
    };
    let kind = format!("{}{kind}", if is_outside { "external " } else { "" });
    let element = Element {
        kind,
        form,
        is_outside,
        ..Element::default()
    };
    Some((element, place))
}

/// The colours a call names, as `style` writes them.
fn look(arguments: &Arguments, names: &[(&str, usize)]) -> String {
    let property = |name: &str| match name {
        "bgColor" => "fill",
        "borderColor" | "lineColor" => "stroke",
        _ => "color",
    };
    let named = names
        .iter()
        .map(|&(name, place)| (property(name), arguments.get(place, name)));
    let given = named.filter(|(_, value)| !value.is_empty());
    given
        .map(|(name, value)| format!("{name}:{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nothing_joins_stands_in_rows() {
        let text = "C4Context\nPerson(a, A)\nPerson(b, B)\nPerson(c, C)\nPerson(d, D)\n\
                    Person(e, E)\nRel(a, b, x)\nBoundary(f, F) {\nPerson(h, H)\n}\n\
                    Boundary(g, G) {\nPerson(i, I)\n}\nUpdateLayoutConfig(2, 1)";
        let chart = read(&Source::read(text)).unwrap();
        let hidden = chart.links.iter().filter(|link| link.line == Line::Hidden);
        let ends: Vec<_> = hidden.map(|link| (link.from, link.to)).collect();
        let boxes = (Target::Node(2), Target::Node(4));
        assert_eq!(ends, [boxes, (Target::Group(0), Target::Group(1))]);
    }

    #[test]
    fn calls_make_boxes_boundaries_and_relations() {
        let text = "C4Dynamic\ntitle T\nSystem_Boundary(b, \"B\") {\n  ContainerDb_Ext(c, \"C, d\", \
                    $descr=\"does\", $techn=\"SQL\")\n}\nPerson(p, P)\nRel_Back(p, c, \"reads\")\n\
                    Rel_U(c, p, \"asks\", \"HTTP\")\nUpdateRelStyle(p, c, $lineColor=\"red\")\n\
                    UpdateLayoutConfig($c4ShapeInRow=\"3\")";
        let chart = read(&Source::read(text)).unwrap();
        assert_eq!(chart.title.as_deref(), Some("T"));
        assert_eq!((chart.groups.len(), chart.nodes[0].group), (1, Some(0)));
        let words: Vec<&str> = (chart.nodes[0].label.lines.iter().flatten())
            .map(|run| &*run.text)
            .collect();
        assert_eq!(words, ["«external container»", "C, d", "[SQL]", "does"]);
        let (c, p) = (Target::Node(0), Target::Node(1));
        let [back, up] = &chart.links[..] else {
            panic!()
        };
        assert_eq!(
            (back.from, back.to, back.start, back.end),
            (p, c, Head::Arrow, Head::None)
        );
        assert_eq!(
            (up.from, up.to, up.start, up.end),
            (p, c, Head::Arrow, Head::None)
        );
        assert_eq!(back.style.stroke.as_deref(), Some("red"));
        assert_eq!(up.style.stroke, None);
        for wrong in [
            "Person(a",
            "Thing(a)",
            "}",
            "Boundary(a, b)\nPerson(c)",
            "Boundary(a) {",
        ] {
            assert!(
                read(&Source::read(&format!("C4Context\n{wrong}"))).is_err(),
                "{wrong}"
            );
        }
    }
}
