//! Railroad diagrams: the rules of a grammar as tracks, where every way through is a text that
//! follows the rule.

mod draw;
mod parse;

pub use parse::read;

#[derive(Debug)]
pub struct Railroad {
    title: Option<String>,
    /// Each rule's name and what it is.
    rules: Vec<(String, Track)>,
}

/// What a rule is made of, whatever notation it is written in.
#[derive(Debug, Clone, PartialEq)]
enum Track {
    /// What stands in the text as it is.
    Terminal(String),
    /// Another rule.
    Rule(String),
    /// Something said in words.
    Special(String),
    /// One after the other; none is a way with nothing on it.
    Sequence(Vec<Track>),
    Choice(Vec<Track>),
    Optional(Box<Track>),
    Repeat {
        track: Box<Track>,
        /// Whether it can also be left out.
        is_optional: bool,
        /// How many times, when that is said.
        times: String,
    },
    /// What only has to be there, or must not be: a word, and what it is about.
    Noted(&'static str, Box<Track>),
}
