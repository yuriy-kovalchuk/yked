//! Mermaid diagrams as SVG: text in, a picture out. [`draw`] is all the rest of yked calls.
//!
//! Each diagram type is a [`Diagram`] with a parser and a drawer of its own, which [`read`] picks
//! by the word the text starts with; [`chart`] arranges and draws boxes joined by lines, for
//! every type that is made of them. What is drawn means what Mermaid's own picture does, without
//! being the same to the pixel.

mod architecture;
mod block;
mod c4;
mod chart;
mod class;
mod config;
mod cynefin;
mod document;
mod entity;
mod event_model;
mod flowchart;
mod gantt;
mod geometry;
mod git_graph;
mod ishikawa;
mod journey;
mod json;
mod kanban;
mod label;
mod layered;
mod legend;
mod mindmap;
mod nesting;
mod packet;
mod palette;
mod pie;
mod quadrant;
mod radar;
mod railroad;
mod requirement;
mod sankey;
mod sequence;
mod source;
mod state;
mod svg;
mod swimlanes;
mod timeline;
mod tree_view;
mod treemap;
mod use_case;
mod venn;
mod wardley;
mod xy_chart;

use source::Source;
pub use svg::{Colors, Rgb};

/// A diagram drawn: its SVG, and its size at a font of [`FONT_SIZE`].
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub svg: String,
    pub width: f32,
    pub height: f32,
}

/// The height of the letters in a [`Drawing`], to show it at the size of the text around it.
pub const FONT_SIZE: f32 = label::FONT_SIZE;

/// Why a diagram is not drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A type of diagram yked does not draw (yet).
    Unsupported,
    /// The text is no diagram: the line (from 1) and what is wrong there.
    Invalid { line: usize, message: String },
    /// More than is worth laying out.
    TooLarge,
}

/// A diagram that was read and can be drawn.
trait Diagram {
    /// The title its own text gives it, over one given before it.
    fn title(&self) -> Option<&str> {
        None
    }

    fn draw(&self, colors: &Colors) -> Result<Drawing, Error>;
}

/// Mermaid's own limit on a diagram's text.
const MAX_TEXT: usize = 50_000;
/// The longest side of a drawing.
const MAX_SIDE: f32 = 1e6;

/// Draws the diagram `text` describes, as it is at `now` (milliseconds since 1970): a chart of
/// dates shows where today is.
pub fn draw(text: &str, colors: &Colors, now: i64) -> Result<Drawing, Error> {
    if text.len() > MAX_TEXT {
        return Err(Error::TooLarge);
    }
    let mut source = Source::read(text);
    source.now = now;
    let diagram = read(&source)?;
    let drawing = drawn(&*diagram, colors)?;
    if drawing.svg.len() > svg::MAX_LENGTH {
        return Err(Error::TooLarge);
    }
    Ok(match diagram.title().or(source.title.as_deref()) {
        Some(title) => svg::titled(drawing, title, colors),
        None => drawing,
    })
}

/// Draws `diagram`, unless that is larger than any picture can be.
fn drawn(diagram: &dyn Diagram, colors: &Colors) -> Result<Drawing, Error> {
    let drawing = diagram.draw(colors)?;
    // a side without an end is no number at all
    let has_end = |side: f32| side <= MAX_SIDE;
    if has_end(drawing.width) && has_end(drawing.height) {
        Ok(drawing)
    } else {
        Err(Error::TooLarge)
    }
}

/// The diagram `source` holds, of the type its first word names. A new type is added here.
fn read(source: &Source) -> Result<Box<dyn Diagram>, Error> {
    Ok(match source.kind.as_str() {
        "architecture" | "architecture-beta" => Box::new(architecture::read(source)?),
        "block" | "block-beta" => Box::new(block::read(source)?),
        "C4Context" | "C4Container" | "C4Component" | "C4Dynamic" | "C4Deployment" => {
            Box::new(c4::read(source)?)
        }
        "flowchart" | "graph" | "flowchart-elk" | "agentflow" | "agentflow-beta" => {
            Box::new(flowchart::read(source)?)
        }
        "classDiagram" | "classDiagram-v2" => Box::new(class::read(source)?),
        "stateDiagram" | "stateDiagram-v2" => Box::new(state::read(source)?),
        "erDiagram" => Box::new(entity::read(source)?),
        "cynefin" | "cynefin-beta" => Box::new(cynefin::read(source)?),
        "eventmodeling" => Box::new(event_model::read(source)?),
        "gantt" => Box::new(gantt::read(source)?),
        "gitGraph" => Box::new(git_graph::read(source)?),
        "ishikawa" | "ishikawa-beta" => Box::new(ishikawa::read(source)?),
        "journey" => Box::new(journey::read(source)?),
        "json" | "json-beta" => Box::new(document::read_json(source)?),
        "kanban" => Box::new(kanban::read(source)?),
        "mindmap" => Box::new(mindmap::read(source)?),
        "packet" | "packet-beta" => Box::new(packet::read(source)?),
        "pie" => Box::new(pie::read(source)?),
        "quadrantChart" => Box::new(quadrant::read(source)?),
        "radar" | "radar-beta" => Box::new(radar::read(source)?),
        "railroad" | "railroad-beta" | "railroad-ebnf" | "railroad-ebnf-beta" | "railroad-abnf"
        | "railroad-abnf-beta" | "railroad-peg" | "railroad-peg-beta" => {
            Box::new(railroad::read(source)?)
        }
        "requirementDiagram" | "requirement" => Box::new(requirement::read(source)?),
        "sankey" | "sankey-beta" => Box::new(sankey::read(source)?),
        "sequenceDiagram" => Box::new(sequence::read(source)?),
        "swimlane" | "swimlane-beta" => Box::new(swimlanes::read(source)?),
        "timeline" => Box::new(timeline::read(source)?),
        "treeView" | "treeView-beta" => Box::new(tree_view::read(source)?),
        "treemap" | "treemap-beta" => Box::new(treemap::read(source)?),
        "usecase" | "usecase-beta" => Box::new(use_case::read(source)?),
        "venn" | "venn-beta" => Box::new(venn::read(source)?),
        "wardley" | "wardley-beta" => Box::new(wardley::read(source)?),
        "xychart" | "xychart-beta" => Box::new(xy_chart::read(source)?),
        "yaml" | "yaml-beta" => Box::new(document::read_yaml(source)?),
        "zenuml" => Box::new(sequence::zenuml::read(source)?),
        _ => return Err(Error::Unsupported),
    })
}

#[cfg(test)]
mod tests;
