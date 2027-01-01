//! Git graphs: commits along the branches they were made on.

mod draw;
mod parse;

pub use parse::read;

#[derive(Debug)]
pub struct GitGraph {
    flow: Flow,
    /// In the order they are drawn in.
    branches: Vec<String>,
    commits: Vec<Commit>,
    shows_branches: bool,
    shows_labels: bool,
    turns_labels: bool,
    /// Whether a commit stands right after its parent, and not after all those made before it.
    is_parallel: bool,
}

/// Which way time goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Flow {
    #[default]
    Right,
    Down,
    Up,
}

#[derive(Debug)]
struct Commit {
    /// Empty when the text gives it none: a name made up for it would say nothing.
    id: String,
    tags: Vec<String>,
    look: Look,
    branch: usize,
    /// The one before it on its branch, or the one the branch starts at.
    parent: Option<usize>,
    /// What it brings in from another branch.
    other: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Look {
    #[default]
    Normal,
    Reverse,
    Highlight,
    Merge,
    CherryPick,
}
