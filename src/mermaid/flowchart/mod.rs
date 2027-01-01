//! Flowcharts: nodes of many shapes, the links between them, and subgraphs around them.

mod parse;

pub use parse::read;

use super::chart::{Chart, Shaped};

pub type Flowchart = Chart<Shaped>;
