//! Syntax highlighting with tree-sitter. The tree is kept in step with every edit and parsed
//! again incrementally; only the visible lines are queried for highlights. Parts written in
//! another language (Markdown code fences, HTML `<script>`) are parsed on demand and drawn on top.

#[cfg(any(
    feature = "lang-rust",
    feature = "lang-go",
    feature = "lang-python",
    feature = "lang-javascript",
    feature = "lang-typescript",
    feature = "lang-json",
    feature = "lang-toml",
    feature = "lang-bash",
    feature = "lang-yaml",
    feature = "lang-markdown",
    feature = "lang-html",
    feature = "lang-css",
    feature = "lang-dockerfile",
    feature = "lang-make",
    feature = "lang-nim",
    feature = "lang-c",
    feature = "lang-cpp",
    feature = "lang-csharp",
    feature = "lang-java",
    feature = "lang-kotlin",
    feature = "lang-php",
    feature = "lang-ruby",
    feature = "lang-lua",
    feature = "lang-scss",
    feature = "lang-sql",
    feature = "lang-cmake",
    feature = "lang-zig",
    feature = "lang-elixir",
    feature = "lang-haskell",
    feature = "lang-scala",
    feature = "lang-dart",
    feature = "lang-r",
    feature = "lang-vue",
    feature = "lang-svelte",
    feature = "lang-graphql",
    feature = "lang-terraform",
    feature = "lang-nix",
    feature = "lang-xml",
    feature = "lang-diff",
    feature = "lang-protobuf",
    feature = "lang-gotmpl",
    feature = "lang-jinja",
    feature = "lang-ini",
    feature = "lang-properties",
    feature = "lang-sshconfig",
    feature = "lang-git",
    feature = "lang-nginx",
    feature = "lang-starlark",
    feature = "lang-just",
    feature = "lang-hyprlang",
    feature = "lang-editorconfig",
    feature = "lang-jsonnet",
    feature = "lang-json5",
    feature = "lang-requirements",
))]
mod grammars;
mod language;

pub use language::{Language, LanguageChoice};

use std::cell::{OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use streaming_iterator::StreamingIterator;
use tree_sitter::{
    InputEdit, Node, Parser, Point, Query, QueryCursor, QueryMatch, QueryPredicateArg, Tree,
};

use crate::text::{Buffer, Position, TextChange};

/// One line's highlights: char columns and the highlight name, in the order to paint them.
pub type LineHighlights = Vec<(Range<usize>, String)>;

/// Every line's highlights in `text`, coloured as a file at `path` (its extension says the
/// language); none for a language yked doesn't know. For text shown outside an editor.
pub fn highlight_text(path: &Path, text: &str) -> Vec<LineHighlights> {
    highlight_in(Language::for_path(path), text)
}

/// Every line's highlights in `text`, coloured as the language a Markdown code fence names
/// (`rust`, `sh`); none for a language yked doesn't know.
pub fn highlight_code(language: &str, text: &str) -> Vec<LineHighlights> {
    highlight_in(Language::named(language), text)
}

fn highlight_in(language: Option<Language>, text: &str) -> Vec<LineHighlights> {
    let buffer = Buffer::from_text(text);
    let mut lines = vec![LineHighlights::new(); buffer.line_count()];
    let Some(language) = language else {
        return lines;
    };
    let Ok(syntax) = Syntax::new(language, &buffer) else {
        return lines;
    };
    for span in syntax.highlights(&buffer, 0..buffer.line_count()) {
        for line in span.start.line..=span.end.line.min(lines.len() - 1) {
            let from = if line == span.start.line {
                span.start.col
            } else {
                0
            };
            let to = if line == span.end.line {
                span.end.col
            } else {
                usize::MAX
            };
            let (range, line) = (from..to, &mut lines[line]);
            // strings in strings cover the same lines: the same colour over all of it counts
            // once, as the last one
            let is_same = |(other, name): &(Range<usize>, String)| {
                range == (0..usize::MAX) && *other == range && name == span.name
            };
            match line.iter().rposition(is_same) {
                Some(at) if at + 1 == line.len() => {}
                Some(at) => {
                    let again = line.remove(at);
                    line.push(again);
                }
                None => line.push((range, span.name.to_string())),
            }
        }
    }
    lines
}

/// How deep injected parts may nest (HTML in Markdown's inline text is two levels).
const MAX_INJECTION_DEPTH: usize = 3;

/// How many trees of injected parts are kept: many screens of Markdown, where each paragraph is
/// one.
const MAX_INJECTED_TREES: usize = 1000;

/// A stretch of text and the highlight name its rule gave it (`keyword`, `string.special`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan<'a> {
    pub start: Position,
    pub end: Position,
    pub name: &'a str,
}

/// A language ready to use: its grammar with its rules compiled.
struct Grammar {
    language: Language,
    grammar: tree_sitter::Language,
    highlights: Query,
    injections: Option<Query>,
}

impl Grammar {
    /// `language`'s grammar, its rules compiled the first time and shared after: compiling
    /// takes milliseconds, and previews colour many small texts.
    fn shared(language: Language) -> Result<Arc<Self>, String> {
        static COMPILED: Mutex<Vec<(&str, Arc<Grammar>)>> = Mutex::new(Vec::new());
        let mut compiled = COMPILED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, grammar)) = compiled.iter().find(|(name, _)| *name == language.name) {
            return Ok(Arc::clone(grammar));
        }
        let grammar = Arc::new(Self::new(language)?);
        compiled.push((language.name, Arc::clone(&grammar)));
        Ok(grammar)
    }

    fn new(language: Language) -> Result<Self, String> {
        let grammar = (language.grammar)();
        let compile = |rules: &str, what: &str| {
            Query::new(&grammar, &lua_matches_as_regex(rules))
                .map_err(|error| format!("{} {what}: {error}", language.name))
        };
        let highlights = compile(&language.highlights.concat(), "highlight rules")?;
        let injections = match language.injections {
            "" => None,
            rules => Some(compile(rules, "injection rules")?),
        };
        Ok(Self {
            language,
            grammar,
            highlights,
            injections,
        })
    }
}

/// `rules` as tree-sitter checks them, for rules written for Neovim (nvim-treesitter's):
/// `#lua-match?` / `#not-lua-match?` become `#match?` / `#not-match?`, their Lua patterns
/// written as regexes, and a `#match?` in Vim's dialect (`\c`: ignore case) is written in the
/// regex one. Other patterns are left as they are. A `#set!` on a capture (`@url url @url`,
/// metadata for links), which tree-sitter refuses, is dropped.
fn lua_matches_as_regex(rules: &str) -> String {
    static SET_ON_CAPTURE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\(#set!\s+@[^)]*\)").expect("a valid regex")
    });
    let rules = SET_ON_CAPTURE.replace_all(rules, "");
    static PREDICATE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"#(not-)?(lua-)?match\?(\s+@[\w.]+\s+)"((?:[^"\\]|\\.)*)""#)
            .expect("a valid regex")
    });
    PREDICATE
        .replace_all(&rules, |found: &regex::Captures| {
            let pattern = unescape(&found[4]);
            let regex = if found.get(2).is_some() {
                lua_pattern_as_regex(&pattern)
            } else if pattern.contains("\\c") {
                format!("(?i){}", pattern.replace("\\c", ""))
            } else {
                return found[0].to_string();
            };
            let regex = regex.replace('\\', "\\\\").replace('"', "\\\"");
            let not = found.get(1).map_or("", |not| not.as_str());
            format!("#{not}match?{}\"{regex}\"", &found[3])
        })
        .into_owned()
}

/// A query string's text: `\"` and `\\` become what they stand for.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' {
            chars.next().unwrap_or('\\')
        } else {
            c
        });
    }
    out
}

/// A Lua pattern as the regex that matches the same: `%d` and the other classes become POSIX
/// classes, `-` (the shortest repeat) `*?`, and `%` before anything else escapes it.
fn lua_pattern_as_regex(pattern: &str) -> String {
    let class = |letter: char| {
        let name = match letter.to_ascii_lowercase() {
            'a' => "alpha",
            'c' => "cntrl",
            'd' => "digit",
            'g' => "graph",
            'l' => "lower",
            'p' => "punct",
            's' => "space",
            'u' => "upper",
            'w' => "alnum",
            'x' => "xdigit",
            _ => return None,
        };
        let not = if letter.is_ascii_uppercase() { "^" } else { "" };
        Some(format!("[:{not}{name}:]"))
    };
    let literal = |c: char| regex::escape(&c.to_string());
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    let mut in_set = false;
    let mut first = true;
    while let Some(c) = chars.next() {
        match c {
            '%' => {
                let Some(next) = chars.next() else { break };
                match class(next) {
                    Some(class) if in_set => out.push_str(&class),
                    Some(class) => out.push_str(&format!("[{class}]")),
                    None => out.push_str(&literal(next)),
                }
            }
            '[' if !in_set => {
                in_set = true;
                out.push('[');
                if chars.peek() == Some(&'^') {
                    chars.next();
                    out.push('^');
                }
                // a `]` first in a set is the character itself
                if chars.peek() == Some(&']') {
                    chars.next();
                    out.push_str("\\]");
                }
            }
            ']' if in_set => {
                in_set = false;
                out.push(']');
            }
            // in a set, characters a regex reads as more than themselves
            '\\' | '[' | '&' | '~' | '^' if in_set => out.push_str(&literal(c)),
            _ if in_set => out.push(c),
            '-' => out.push_str("*?"),
            '^' if first => out.push('^'),
            '$' if chars.peek().is_none() => out.push('$'),
            '.' | '*' | '+' | '?' | '(' | ')' => out.push(c),
            _ => out.push_str(&literal(c)),
        }
        first = false;
    }
    out
}

/// Whether `found` passes the checks on nodes nvim-treesitter's rules use and tree-sitter leaves
/// to its caller: `#has-ancestor?` and `#has-parent?` (`@capture "kind" ...`), and their `not-`
/// forms. Other checks it does not know let the match through.
fn holds(query: &Query, found: &QueryMatch<'_, '_>) -> bool {
    query
        .general_predicates(found.pattern_index)
        .iter()
        .all(|predicate| {
            let (negated, operator) = match predicate.operator.strip_prefix("not-") {
                Some(operator) => (true, operator),
                None => (false, &*predicate.operator),
            };
            let parent_only = match operator {
                "has-ancestor?" => false,
                "has-parent?" => true,
                _ => return true,
            };
            let [QueryPredicateArg::Capture(index), kinds @ ..] = &*predicate.args else {
                return true;
            };
            let is_one = |node: Node| {
                kinds.iter().any(|kind| {
                    matches!(kind, QueryPredicateArg::String(kind) if **kind == *node.kind())
                })
            };
            found
                .captures()
                .iter()
                .filter(|capture| capture.index == *index)
                .all(|capture| {
                    let mut above = capture.node.parent();
                    let mut has = false;
                    while let Some(node) = above {
                        if is_one(node) {
                            has = true;
                            break;
                        }
                        above = if parent_only { None } else { node.parent() };
                    }
                    has != negated
                })
        })
}

/// Whether a capture is a colour: Neovim's rules also mark text for its spell checker
/// (`@spell`, `@nospell`, `@conceal`) and name parts a rule only checks (`@_name`).
fn draws(name: &str) -> bool {
    !(name.starts_with('_') || matches!(name, "spell" | "nospell" | "conceal"))
}

/// A capture found while highlighting, before it becomes a span.
struct Found<'a> {
    bytes: Range<usize>,
    /// Its node's length: more than `bytes` when that is one of the parts it spans.
    size: usize,
    depth: usize,
    pattern: usize,
    name: &'a str,
}

/// Whether a node of `kind` folds, in any of yked's grammars: the parts of code with a body
/// or items (`block`, `function_item`, `if_statement`, `array`, `object`, `section` ...).
fn folds(kind: &str) -> bool {
    const WORDS: [&str; 30] = [
        "block",
        "body",
        "function",
        "method",
        "closure",
        "lambda",
        "class",
        "struct",
        "enum",
        "trait",
        "impl",
        "interface",
        "mod",
        "namespace",
        "object",
        "array",
        "list",
        "table",
        "if",
        "for",
        "while",
        "loop",
        "match",
        "switch",
        "case",
        "try",
        "call",
        "declaration",
        "element",
        "section",
    ];
    WORDS.iter().any(|word| kind.contains(word))
}

/// What `if` / `af` and `ic` / `ac` take, found by the syntax tree's node kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxObject {
    Function,
    Class,
}

impl SyntaxObject {
    /// Whether a node of `kind` is one, in any of yked's grammars (`function_item`,
    /// `method_definition`, `arrow_function`, `class_declaration`, `impl_item` ...).
    fn is(self, kind: &str) -> bool {
        if kind == "constructor_declaration" {
            return self == SyntaxObject::Function;
        }
        let (names, not): (&[&str], &[&str]) = match self {
            SyntaxObject::Function => (
                &["function", "method", "closure", "lambda", "func_literal"],
                &[
                    "call",
                    "signature",
                    "type",
                    "parameter",
                    "modifier",
                    "name",
                    "body",
                    "declarator",
                    "argument",
                    "invocation",
                    "reference",
                    "spec",
                    "elem",
                ],
            ),
            SyntaxObject::Class if kind == "type_declaration" => return true,
            SyntaxObject::Class => (
                // whole words: `constructor` has "struct" in it
                if ["class", "struct", "enum", "trait", "interface", "union"]
                    .iter()
                    .any(|name| kind.split('_').any(|word| word == *name))
                {
                    &[""]
                } else {
                    &["impl_item"]
                },
                &[
                    "body",
                    "heritage",
                    "name",
                    "field",
                    "variant",
                    "expression",
                    "pattern",
                    "_type",
                    "identifier",
                    // what is in a class, or only names one
                    "constructor",
                    "constant",
                    "element",
                    "assignment",
                    "modifier",
                    "parameter",
                    "clause",
                    "selector",
                    "_value",
                    "literal",
                    "bound",
                    "entry",
                    "case",
                    "member",
                ],
            ),
        };
        names.iter().any(|name| kind.contains(name)) && !not.iter().any(|word| kind.contains(word))
    }
}

pub struct Syntax {
    root: Arc<Grammar>,
    parser: Parser,
    tree: Option<Tree>,
    /// Every language a part could be written in, compiled the first time one is needed.
    injected: Vec<(Language, OnceCell<Option<Arc<Grammar>>>)>,
    /// The trees of injected parts of this text, by their language and where they are.
    trees: RefCell<HashMap<(&'static str, Vec<tree_sitter::Range>), Tree>>,
}

impl Syntax {
    pub fn new(language: Language, buffer: &Buffer) -> Result<Self, String> {
        let root = Grammar::shared(language)?;
        let mut parser = Parser::new();
        parser
            .set_language(&root.grammar)
            .map_err(|error| format!("{}: {error}", root.language.name))?;
        let injected = if root.injections.is_some() {
            language::all()
                .into_iter()
                .map(|language| (language, OnceCell::new()))
                .collect()
        } else {
            Vec::new()
        };
        let mut syntax = Self {
            root,
            parser,
            tree: None,
            injected,
            trees: RefCell::default(),
        };
        syntax.tree = syntax.parse(buffer);
        Ok(syntax)
    }

    /// The named nodes around `pos`, the smallest first, each span once: what `S` labels.
    pub fn nodes_around(&self, buffer: &Buffer, pos: Position) -> Vec<(Position, Position)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let byte = buffer.position_to_byte(pos);
        let mut node = tree.root_node().named_descendant_for_byte_range(byte, byte);
        let mut spans: Vec<Range<usize>> = Vec::new();
        while let Some(found) = node {
            let bytes = found.byte_range();
            if !bytes.is_empty() && spans.last() != Some(&bytes) {
                spans.push(bytes);
            }
            node = found.parent();
        }
        spans
            .into_iter()
            .map(|bytes| {
                let start = buffer.byte_to_position(bytes.start);
                (start, buffer.byte_to_position(bytes.end))
            })
            .collect()
    }

    /// `object` around `pos` (the `count`th out), or else the next one after it, as mini.ai
    /// searches: the whole node (`around`), or its body without the braces.
    pub fn object(
        &self,
        buffer: &Buffer,
        object: SyntaxObject,
        pos: Position,
        around: bool,
        count: usize,
    ) -> Option<(Position, Position)> {
        let tree = self.tree.as_ref()?;
        let byte = buffer.position_to_byte(pos);
        let root = tree.root_node();
        // the char under the cursor: a zero-width range at a node's start can give its parent
        let end = (byte + 1).min(root.end_byte());
        let over = nodes_over(root, byte..end).into_iter();
        let mut covering = over.filter(|node| node.is_named() && object.is(node.kind()));
        let found = match covering.nth(count.max(1) - 1) {
            Some(found) => found,
            None => next_node(root, byte, object)?,
        };
        let bytes = if around {
            found.byte_range()
        } else {
            body_inside(found)?
        };
        let start = buffer.byte_to_position(bytes.start);
        Some((start, buffer.byte_to_position(bytes.end)))
    }

    /// The lines a fold can cover, first and last, outer ones first: every node of a kind that
    /// folds (a block, a function, a list ...) spanning two lines or more, its closing line
    /// included, as Neovim's tree-sitter folds. Nodes on the same lines give one fold.
    pub fn fold_ranges(&self) -> Vec<(usize, usize)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut ranges = Vec::new();
        let mut cursor = tree.walk();
        // depth first, without the root (the whole file)
        let mut entered = cursor.goto_first_child();
        while entered {
            let node = cursor.node();
            let (start, end) = (node.start_position(), node.end_position());
            // a node that ends at a line's start ends on the line before
            let last = if end.column == 0 {
                end.row.saturating_sub(1)
            } else {
                end.row
            };
            if node.is_named() && last > start.row && folds(node.kind()) {
                ranges.push((start.row, last));
            }
            if cursor.goto_first_child() {
                continue;
            }
            entered = loop {
                if cursor.goto_next_sibling() {
                    break true;
                }
                if !cursor.goto_parent() || cursor.depth() == 0 {
                    break false;
                }
            };
        }
        // outer first: by first line, then the longest
        ranges.sort_by_key(|&(start, end)| (start, std::cmp::Reverse(end)));
        ranges.dedup();
        ranges
    }

    pub fn language_name(&self) -> &'static str {
        self.root.language.name
    }

    /// Brings the tree up to date with `changes`, already made to `buffer`.
    pub fn update(&mut self, buffer: &Buffer, changes: &[TextChange]) {
        if let Some(tree) = &mut self.tree {
            for change in changes {
                tree.edit(&input_edit(change));
            }
        }
        self.tree = self.parse(buffer);
        self.trees.borrow_mut().clear();
    }

    fn parse(&mut self, buffer: &Buffer) -> Option<Tree> {
        let mut read = |byte: usize, _: Point| buffer.bytes_at(byte);
        self.parser
            .parse_with_options(&mut read, self.tree.as_ref(), None)
    }

    /// Highlights on `lines`, in the order to paint them: later spans go on top. Injected parts
    /// come after their host, inner nodes after the ones around them, and for the same text,
    /// earlier rules win.
    pub fn highlights(&self, buffer: &Buffer, lines: Range<usize>) -> Vec<HighlightSpan<'_>> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let start = buffer.line_to_byte(lines.start);
        let end = if lines.end < buffer.line_count() {
            buffer.line_to_byte(lines.end)
        } else {
            buffer.len_bytes()
        };
        let mut found = Vec::new();
        self.collect(
            &self.root,
            tree.root_node(),
            start..end,
            buffer,
            0,
            None,
            &mut found,
        );
        found.sort_by_key(|found| (found.depth, Reverse(found.size), Reverse(found.pattern)));
        found
            .into_iter()
            .map(|found| HighlightSpan {
                start: buffer.byte_to_position(found.bytes.start),
                end: buffer.byte_to_position(found.bytes.end),
                name: found.name,
            })
            .collect()
    }

    /// Highlights of `grammar`'s tree under `root` within `bytes`, then of the parts it says
    /// are in other languages. A tree of joined parts is given those as `joined`: its nodes also
    /// span what is between them, which is not theirs to colour.
    #[expect(clippy::too_many_arguments, reason = "one recursive walk")]
    fn collect<'a>(
        &'a self,
        grammar: &'a Grammar,
        root: Node,
        bytes: Range<usize>,
        buffer: &Buffer,
        depth: usize,
        joined: Option<&[tree_sitter::Range]>,
        found: &mut Vec<Found<'a>>,
    ) {
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(bytes.clone());
        let text = |node: Node| buffer.byte_chunks(node.byte_range());
        let names = grammar.highlights.capture_names();
        let mut matches = cursor.matches(&grammar.highlights, root, text);
        while let Some(found_match) = matches.next() {
            if !holds(&grammar.highlights, found_match) {
                continue;
            }
            for capture in found_match.captures() {
                let name = names[capture.index as usize];
                if !draws(name) {
                    continue;
                }
                // sorting puts lower pattern numbers on top, so flip them when later rules win
                let pattern = if grammar.language.later_rules_win {
                    usize::MAX - found_match.pattern_index
                } else {
                    found_match.pattern_index
                };
                let node = capture.node.byte_range();
                let mut push = |bytes: Range<usize>| {
                    found.push(Found {
                        bytes,
                        size: node.len(),
                        depth,
                        pattern,
                        name,
                    });
                };
                let Some(joined) = joined else {
                    push(node.clone());
                    continue;
                };
                // the parts are in order, and only those asked for are drawn
                let first =
                    joined.partition_point(|part| part.end_byte <= node.start.max(bytes.start));
                let last = node.end.min(bytes.end);
                let parts = joined[first..].iter();
                for part in parts.take_while(|part| part.start_byte < last) {
                    let start = part.start_byte.max(node.start);
                    let end = part.end_byte.min(node.end);
                    if start < end {
                        push(start..end);
                    }
                }
            }
        }
        if depth >= MAX_INJECTION_DEPTH {
            return;
        }
        for (name, ranges) in injections(grammar, root, bytes.clone(), buffer) {
            let Some(injected) = self.injected_grammar(&name) else {
                continue;
            };
            let Some(tree) = self.injected_tree(injected, &ranges, buffer) else {
                continue;
            };
            self.collect(
                injected,
                tree.root_node(),
                bytes.clone(),
                buffer,
                depth + 1,
                (ranges.len() > 1).then_some(&ranges),
                found,
            );
        }
    }

    /// The tree of the parts of the text that are in another language, read once for a text:
    /// every frame asks for it.
    fn injected_tree(
        &self,
        injected: &Grammar,
        ranges: &[tree_sitter::Range],
        buffer: &Buffer,
    ) -> Option<Tree> {
        let key = (injected.language.name, ranges.to_vec());
        if let Some(tree) = self.trees.borrow().get(&key) {
            return Some(tree.clone());
        }
        let mut parser = Parser::new();
        parser.set_language(&injected.grammar).ok()?;
        parser.set_included_ranges(ranges).ok()?;
        let mut read = |byte: usize, _: Point| buffer.bytes_at(byte);
        let tree = parser.parse_with_options(&mut read, None, None)?;
        let mut trees = self.trees.borrow_mut();
        if trees.len() >= MAX_INJECTED_TREES {
            trees.clear();
        }
        trees.insert(key, tree.clone());
        Some(tree)
    }

    fn injected_grammar(&self, name: &str) -> Option<&Grammar> {
        let (language, grammar) = self
            .injected
            .iter()
            .find(|(language, _)| language.is_called(name))?;
        grammar
            .get_or_init(|| Grammar::shared(*language).ok())
            .as_deref()
    }
}

/// The parts of `root` within `bytes` that `grammar`'s injection rules put in another language:
/// the language's name (from the text, like a code fence's, or set by the rule) and the range.
/// The text around a Helm chart's templates is one YAML file, so all of it is one part.
fn injections(
    grammar: &Grammar,
    root: Node,
    bytes: Range<usize>,
    buffer: &Buffer,
) -> Vec<(String, Vec<tree_sitter::Range>)> {
    let Some(query) = &grammar.injections else {
        return Vec::new();
    };
    let content = query.capture_index_for_name("injection.content");
    let language = query.capture_index_for_name("injection.language");
    // a Dockerfile's rule says `injection.combined` too, but its commands are apart
    let has_joined = grammar.language.name == language::HELM;
    let mut cursor = QueryCursor::new();
    if !has_joined {
        cursor.set_byte_range(bytes.clone());
    }
    let text = |node: Node| buffer.byte_chunks(node.byte_range());
    let mut matches = cursor.matches(query, root, text);
    let mut parts: Vec<(String, Vec<tree_sitter::Range>)> = Vec::new();
    let mut joined: Vec<tree_sitter::Range> = Vec::new();
    let mut joined_name = None;
    while let Some(found_match) = matches.next() {
        if !holds(query, found_match) {
            continue;
        }
        let named = |index| {
            found_match
                .captures()
                .iter()
                .find(|capture| Some(capture.index) == index)
        };
        let set_by_rule = || {
            query
                .property_settings(found_match.pattern_index)
                .iter()
                .find(|property| &*property.key == "injection.language")
                .and_then(|property| property.value.as_deref().map(str::to_string))
        };
        let name = named(language)
            .map(|capture| {
                let bytes: Vec<u8> = buffer
                    .byte_chunks(capture.node.byte_range())
                    .flatten()
                    .copied()
                    .collect();
                String::from_utf8_lossy(&bytes).into_owned()
            })
            .or_else(set_by_rule);
        if let (Some(name), Some(capture)) = (name, named(content)) {
            let range = capture.node.range();
            let is_combined = || {
                let settings = query.property_settings(found_match.pattern_index);
                settings.iter().any(|set| &*set.key == "injection.combined")
            };
            if has_joined && is_combined() {
                joined.push(range);
                joined_name = Some(name);
            } else if range.start_byte < bytes.end && range.end_byte > bytes.start {
                parts.push((name, vec![range]));
            }
        }
    }
    if let Some(name) = joined_name {
        joined.sort_by_key(|range| range.start_byte);
        // under the parts inside the templates, which come after
        parts.insert(0, (name, joined));
    }
    parts
}

fn input_edit(change: &TextChange) -> InputEdit {
    let point = |(row, column): (usize, usize)| Point { row, column };
    InputEdit {
        start_byte: change.start_byte,
        old_end_byte: change.old_end_byte,
        new_end_byte: change.new_end_byte,
        start_position: point(change.start_point),
        old_end_position: point(change.old_end_point),
        new_end_position: point(change.new_end_point),
    }
}

/// The first node of `object`'s kind starting after `byte`, in the order of the text.
fn next_node(root: Node, byte: usize, object: SyntaxObject) -> Option<Node> {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.start_byte() > byte && node.is_named() && object.is(node.kind()) {
            return Some(node);
        }
        if node.end_byte() > byte && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return None;
            }
        }
    }
}

/// The nodes around the byte range, the smallest first. Going down from the root once: a node
/// finds its parent by doing the same.
fn nodes_over(root: Node, bytes: Range<usize>) -> Vec<Node> {
    let mut cursor = root.walk();
    let mut over = vec![root];
    while cursor.goto_first_child_for_byte(bytes.start).is_some() {
        let node = cursor.node();
        if node.start_byte() > bytes.start || node.end_byte() < bytes.end {
            break;
        }
        over.push(node);
    }
    over.reverse();
    over
}

/// A function's or class's body without its braces: from what follows `{` to what comes
/// before `}` (an expression body whole); None when it is empty.
fn body_inside(node: Node) -> Option<Range<usize>> {
    let body = node.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let mut parts: Vec<Node> = body.children(&mut cursor).collect();
    let braced = parts.first().is_some_and(|first| first.kind() == "{");
    let is_block = braced
        || ["block", "body", "list"]
            .iter()
            .any(|word| body.kind().contains(word));
    if !is_block {
        return Some(body.byte_range());
    }
    if braced {
        parts.remove(0);
        if parts.last().is_some_and(|last| last.kind() == "}") {
            parts.pop();
        }
    }
    Some(parts.first()?.start_byte()..parts.last()?.end_byte())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Position;

    /// The highlight name on top at each `(line, col)`.
    fn name_at<'a>(spans: &[HighlightSpan<'a>], line: usize, col: usize) -> Option<&'a str> {
        let pos = Position::new(line, col);
        spans
            .iter()
            .rev()
            .find(|span| span.start <= pos && pos < span.end)
            .map(|span| span.name)
    }

    fn rust(text: &str) -> (Buffer, Syntax) {
        let buffer = Buffer::from_text(text);
        let language = Language::for_path(std::path::Path::new("x.rs")).unwrap();
        let syntax = Syntax::new(language, &buffer).unwrap();
        (buffer, syntax)
    }

    #[test]
    fn every_language_parses_and_its_rules_compile() {
        for language in language::all() {
            let name = language.name;
            let syntax = Syntax::new(language, &Buffer::from_text("x"));
            assert!(syntax.is_ok(), "{name}: {:?}", syntax.err());
        }
    }

    #[test]
    fn rust_keywords_strings_and_comments() {
        let (buffer, syntax) = rust("fn main() {\n    let s = \"hi\"; // note\n}");
        let spans = syntax.highlights(&buffer, 0..3);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword.function"));
        assert_eq!(name_at(&spans, 0, 3), Some("function"));
        assert_eq!(name_at(&spans, 1, 4), Some("keyword"));
        assert_eq!(name_at(&spans, 1, 13), Some("string"));
        assert_eq!(name_at(&spans, 1, 20), Some("comment"));
    }

    #[test]
    fn edits_keep_the_tree_in_step() {
        let (mut buffer, mut syntax) = rust("let x = 1;");
        buffer.take_changes();
        buffer.insert(Position::new(0, 0), "// ");
        let changes = buffer.take_changes();
        syntax.update(&buffer, &changes);
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 5), Some("comment"));

        buffer.remove(Position::new(0, 0), Position::new(0, 3));
        let changes = buffer.take_changes();
        syntax.update(&buffer, &changes);
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword"));
    }

    #[test]
    fn only_the_asked_lines_are_highlighted() {
        let (buffer, syntax) = rust("// a\nfn f() {}\n// b");
        let spans = syntax.highlights(&buffer, 1..2);
        assert!(
            spans
                .iter()
                .all(|span| span.start.line <= 1 && span.end.line >= 1)
        );
    }

    fn highlighted(file: &str, text: &str) -> (Buffer, Syntax) {
        let buffer = Buffer::from_text(text);
        let language = Language::for_path(std::path::Path::new(file)).unwrap();
        let syntax = Syntax::new(language, &buffer).unwrap();
        (buffer, syntax)
    }

    #[test]
    fn dockerfile_instructions_and_what_run_shells() {
        let (buffer, syntax) = highlighted(
            "Dockerfile",
            "FROM node:20 AS build\nRUN npm ci\nENV KEY=value\n",
        );
        let spans = syntax.highlights(&buffer, 0..3);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword"));
        assert_eq!(name_at(&spans, 0, 13), Some("keyword"));
        // the shell inside RUN is bash, from the grammar's injections
        assert_eq!(name_at(&spans, 1, 4), Some("function.call"));
        assert_eq!(name_at(&spans, 2, 4), Some("property"));
    }

    #[test]
    #[cfg(feature = "lang-typescript")]
    fn tsx_elements_get_their_own_colours() {
        let (buffer, syntax) = highlighted(
            "x.tsx",
            "function App() {\n  return <div><foo attr=\"1\" /><Bar /></div>;\n}",
        );
        let spans = syntax.highlights(&buffer, 0..3);
        // from nvim-treesitter's jsx rules, which tsx inherits
        assert_eq!(name_at(&spans, 1, 9), Some("tag.delimiter"));
        assert_eq!(name_at(&spans, 1, 15), Some("tag.builtin"));
        assert_eq!(name_at(&spans, 1, 19), Some("tag.attribute"));
        // a capitalised name matches the later @tag rule, as in Neovim
        assert_eq!(name_at(&spans, 1, 31), Some("tag"));
    }

    #[test]
    fn a_makefile_and_a_mk_file() {
        for file in ["Makefile", "GNUmakefile", "rules.mk"] {
            let (buffer, syntax) = highlighted(file, "# a note\nCC = gcc\n");
            let spans = syntax.highlights(&buffer, 0..2);
            assert_eq!(name_at(&spans, 0, 0), Some("comment"), "{file}");
            // as LazyVim colours it since the grammar's rules moved to nvim-treesitter's style:
            // the variable's name, not its value
            assert_eq!(
                name_at(&spans, 1, 0),
                Some("string.special.symbol"),
                "{file}"
            );
            assert_eq!(name_at(&spans, 1, 3), Some("operator"), "{file}");
            assert_eq!(name_at(&spans, 1, 5), None, "{file}");
        }
    }

    #[test]
    fn markdown_blocks_inline_text_and_code_fences() {
        let text = "# Title\n\nSome **bold** and `code`.\n\n```rust\nfn main() {}\n```";
        let (buffer, syntax) = highlighted("x.md", text);
        let spans = syntax.highlights(&buffer, 0..buffer.line_count());
        assert_eq!(name_at(&spans, 0, 2), Some("markup.heading.1"));
        assert_eq!(name_at(&spans, 2, 7), Some("markup.strong"));
        assert_eq!(name_at(&spans, 2, 19), Some("markup.raw"));
        assert_eq!(name_at(&spans, 5, 0), Some("keyword.function"));
        assert_eq!(name_at(&spans, 5, 3), Some("function"));
        // the space between them keeps the fence's own colour, the rust on top of it
        assert_eq!(name_at(&spans, 5, 2), Some("markup.raw.block"));
    }

    #[test]
    fn html_script_and_style_use_their_languages() {
        let text =
            "<p class=\"a\">hi</p>\n<script>let a = 1;</script>\n<style>p { color: red; }</style>";
        let (buffer, syntax) = highlighted("x.html", text);
        let spans = syntax.highlights(&buffer, 0..3);
        assert_eq!(name_at(&spans, 0, 1), Some("tag"));
        assert_eq!(name_at(&spans, 0, 3), Some("tag.attribute"));
        assert_eq!(name_at(&spans, 1, 8), Some("keyword"));
        assert_eq!(name_at(&spans, 2, 11), Some("property"));
    }

    #[test]
    fn lua_patterns_become_the_regexes_that_match_the_same() {
        let cases = [
            ("^[A-Z][A-Z_0-9]*$", "^[A-Z][A-Z_0-9]*$"),
            ("^%u", "^[[:upper:]]"),
            ("^_?[%u][%u%d_]+$", "^_?[[:upper:]][[:upper:][:digit:]_]+$"),
            ("^[-]?%d*%.%d*$", "^[-]?[[:digit:]]*\\.[[:digit:]]*$"),
            ("%S+", "[[:^space:]]+"),
            ("^a-b", "^a*?b"),
            ("^[.]?[.]?[/]", "^[.]?[.]?[/]"),
            ("{%%}|", "\\{%\\}\\|"),
        ];
        for (lua, regex) in cases {
            assert_eq!(lua_pattern_as_regex(lua), regex, "{lua}");
            regex::Regex::new(regex).unwrap();
        }
    }

    #[test]
    fn a_lua_match_in_rules_becomes_a_match_tree_sitter_checks() {
        let rules = r#"((identifier) @constant (#lua-match? @constant "^%u%.x"))
((identifier) @variable (#not-lua-match? @variable "^\"q"))
((identifier) @keyword (#match? @keyword "\\c^set$"))
((identifier) @tag (#match? @tag "^\\.[a-z]"))
((url) @link (#set! @link url @link))"#;
        assert_eq!(
            lua_matches_as_regex(rules),
            r#"((identifier) @constant (#match? @constant "^[[:upper:]]\\.x"))
((identifier) @variable (#not-match? @variable "^\"q"))
((identifier) @keyword (#match? @keyword "(?i)^set$"))
((identifier) @tag (#match? @tag "^\\.[a-z]"))
((url) @link )"#
        );
    }

    #[test]
    #[cfg(feature = "lang-rust")]
    fn ancestor_and_parent_checks_keep_only_the_matches_they_describe() {
        let mut parser = Parser::new();
        let language = grammars::rust();
        parser.set_language(&language).unwrap();
        let source = "fn f() { let a = 1; }\nconst B: u8 = 2;\n";
        let tree = parser.parse(source, None).unwrap();
        let names = |check: &str| {
            let rules = format!("((identifier) @x ({check} @x \"function_item\" \"block\"))");
            let query = Query::new(&language, &rules).unwrap();
            let mut cursor = QueryCursor::new();
            let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
            let mut names = Vec::new();
            while let Some(found) = matches.next() {
                if holds(&query, found) {
                    names.extend(
                        found
                            .captures()
                            .iter()
                            .map(|c| &source[c.node.byte_range()]),
                    );
                }
            }
            names
        };
        // `f`'s parent is the function itself; `a`'s is a let, inside the function's block
        assert_eq!(names("#has-ancestor?"), ["f", "a"]);
        assert_eq!(names("#not-has-ancestor?"), ["B"]);
        assert_eq!(names("#has-parent?"), ["f"]);
        assert_eq!(names("#not-has-parent?"), ["a", "B"]);
    }

    #[test]
    #[cfg(feature = "lang-cpp")]
    fn hip_and_cuda_files_are_cpp_with_words_of_their_own() {
        let text = "__global__ void add(float* a) {\n  a[threadIdx.x] = 1.0f; // one\n}\n\
                    __host__ __device__ float half(float x) { return x / 2; }\n\
                    __device__ int count;\n";
        for path in ["x.hip", "x.cu"] {
            let (buffer, syntax) = highlighted(path, text);
            let spans = syntax.highlights(&buffer, 0..5);
            for (line, col, name) in [
                (0, 0, "keyword.modifier"),
                (0, 11, "type.builtin"),
                (0, 16, "function"),
                (0, 20, "type.builtin"),
                (1, 19, "number"),
                (1, 25, "comment"),
                (3, 0, "keyword.modifier"),
                (3, 9, "keyword.modifier"),
                (3, 20, "type.builtin"),
                (3, 26, "function"),
                (4, 0, "keyword.modifier"),
                (4, 11, "type.builtin"),
            ] {
                assert_eq!(
                    name_at(&spans, line, col),
                    Some(name),
                    "{path} {line}:{col}"
                );
            }
        }
    }

    #[test]
    #[cfg(feature = "lang-nim")]
    fn nim_keywords_strings_and_comments() {
        let text = "proc greet(name: string) =\n  if name.len > 0: echo \"hi\" # say it";
        let (buffer, syntax) = highlighted("x.nim", text);
        let spans = syntax.highlights(&buffer, 0..2);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword.function"));
        assert_eq!(name_at(&spans, 0, 5), Some("function"));
        assert_eq!(name_at(&spans, 1, 2), Some("keyword.conditional"));
        assert_eq!(name_at(&spans, 1, 24), Some("string"));
        assert_eq!(name_at(&spans, 1, 29), Some("comment"));
    }

    #[test]
    fn yaml_keys_are_properties_and_values_strings() {
        let (buffer, syntax) = highlighted("x.yml", "name: yked\nflag: true # on");
        let spans = syntax.highlights(&buffer, 0..2);
        assert_eq!(name_at(&spans, 0, 0), Some("property"));
        assert_eq!(name_at(&spans, 0, 6), Some("string"));
        assert_eq!(name_at(&spans, 1, 6), Some("boolean"));
        assert_eq!(name_at(&spans, 1, 12), Some("comment"));
    }

    #[test]
    #[cfg(all(feature = "lang-gotmpl", feature = "lang-yaml"))]
    fn a_helm_template_is_yaml_around_go_templates() {
        let text = "\
{{- range $what := list \"state\" \"steering\" }}
{{- if and .enabled (not .existing) }}
---
apiVersion: v1
metadata:
  name: {{ include \"app.fullname\" $ }}-{{ $what }}
  labels:
    {{- include \"app.labels\" $ | nindent 4 }}
  annotations:
    {{- if .keep }}
    helm.sh/resource-policy: keep
    {{- end }}
  image: \"repo/{{ .Values.image }}:latest\"
spec: # why
  size: {{ .size }}
{{- end }}
{{- end }}
";
        let buffer = Buffer::from_text(text);
        let language = Language::named("Helm").unwrap();
        let syntax = Syntax::new(language, &buffer).unwrap();
        let expected = [
            ((0, 4), "keyword.repeat"),
            ((0, 10), "variable"),
            ((0, 19), "function.builtin"),
            ((0, 24), "string"),
            ((1, 4), "keyword.conditional"),
            ((3, 0), "property"),
            ((3, 12), "string"),
            ((5, 2), "property"),
            ((5, 11), "function.builtin"),
            ((5, 19), "string"),
            ((5, 39), "punctuation.bracket"),
            ((7, 33), "function.builtin"),
            ((10, 4), "property"),
            ((10, 29), "string"),
            ((11, 8), "keyword.conditional"),
            ((12, 10), "string"),
            // the YAML string goes around the template, not over it
            ((12, 20), "constant.builtin"),
            ((12, 38), "string"),
            ((13, 0), "property"),
            ((13, 6), "comment"),
            ((14, 2), "property"),
            ((16, 4), "keyword.repeat"),
        ];
        let all = syntax.highlights(&buffer, 0..buffer.line_count());
        for ((line, col), name) in expected {
            assert_eq!(name_at(&all, line, col), Some(name), "{line}:{col}");
            // and the same when only that line is on screen
            let one = syntax.highlights(&buffer, line..line + 1);
            assert_eq!(name_at(&one, line, col), Some(name), "only {line}:{col}");
        }
    }

    #[test]
    fn json_keys_are_not_plain_strings() {
        let (buffer, syntax) = highlighted("x.json", "{\"a\": \"b\"}");
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 1), Some("property"));
        assert_eq!(name_at(&spans, 0, 7), Some("string"));
    }

    #[test]
    fn css_properties_and_at_rules() {
        let (buffer, syntax) = highlighted("x.css", "@media screen { a { color: red; } }");
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword.directive"));
        assert_eq!(name_at(&spans, 0, 20), Some("property"));
    }

    #[test]
    fn code_fences_name_languages_by_name_alias_or_extension() {
        let named = |name: &str| {
            language::all()
                .into_iter()
                .find(|language| language.is_called(name))
                .map(|l| l.name)
        };
        assert_eq!(named("RUST"), Some("Rust"));
        assert_eq!(named("js"), Some("JavaScript"));
        assert_eq!(named("sh"), Some("Bash"));
        assert_eq!(named("yml"), Some("YAML"));
        assert_eq!(named("markdown_inline"), Some("Markdown inline"));
        assert_eq!(named("cobol"), None);
    }

    #[test]
    fn text_outside_an_editor_gets_highlights_per_line() {
        let lines = highlight_text(Path::new("x.rs"), "/* a\nb */ fn f() {}\n");
        assert_eq!(lines[0], [(0..usize::MAX, "comment".to_string())]);
        assert!(lines[1].contains(&(0..4, "comment".to_string())));
        assert!(
            lines[1]
                .iter()
                .any(|(cols, name)| *cols == (5..7) && name == "keyword.function")
        );
        assert!(highlight_text(Path::new("notes.txt"), "fn")[0].is_empty());
    }

    #[test]
    fn unknown_extensions_have_no_language() {
        assert!(Language::for_path(std::path::Path::new("notes.txt")).is_none());
        assert!(Language::for_path(std::path::Path::new("Procfile")).is_none());
        assert!(Language::for_path(std::path::Path::new("notes")).is_none());
    }

    #[test]
    fn the_languages_with_neovims_rules_colour_their_keywords_strings_and_comments() {
        // (file, first line, column, name it gets): nvim-treesitter's rules, as LazyVim shows
        let cases: &[(&str, &str, usize, &str)] = &[
            #[cfg(feature = "lang-c")]
            (
                "x.c",
                "int main(void) { return 0; } // hi",
                17,
                "keyword.return",
            ),
            #[cfg(feature = "lang-c")]
            ("x.c", "int main(void) { return 0; } // hi", 29, "comment"),
            #[cfg(feature = "lang-cpp")]
            (
                "x.cpp",
                "class A { public: int x; }; // hi",
                0,
                "keyword.type",
            ),
            #[cfg(feature = "lang-cpp")]
            ("x.cpp", "class A { public: int x; }; // hi", 28, "comment"),
            #[cfg(feature = "lang-csharp")]
            (
                "x.cs",
                "public class A { string s = \"hi\"; }",
                28,
                "string",
            ),
            #[cfg(feature = "lang-java")]
            (
                "x.java",
                "public class A { String s = \"hi\"; }",
                0,
                "keyword.modifier",
            ),
            #[cfg(feature = "lang-kotlin")]
            (
                "x.kt",
                "fun main() { val s = \"hi\" } // c",
                0,
                "keyword.function",
            ),
            #[cfg(feature = "lang-kotlin")]
            ("x.kt", "fun main() { val s = \"hi\" } // c", 30, "comment"),
            #[cfg(feature = "lang-php")]
            (
                "x.php",
                "<?php function f() { return \"hi\"; }",
                6,
                "keyword.function",
            ),
            #[cfg(feature = "lang-ruby")]
            ("x.rb", "def f; return \"hi\"; end # c", 14, "string"),
            #[cfg(feature = "lang-ruby")]
            ("Gemfile", "gem \"rails\" # c", 14, "comment"),
            #[cfg(feature = "lang-lua")]
            (
                "x.lua",
                "local function f() return \"hi\" end -- c",
                6,
                "keyword.function",
            ),
            #[cfg(feature = "lang-scss")]
            ("x.scss", "$c: #fff; .a { color: $c; } // c", 0, "variable"),
            #[cfg(feature = "lang-sql")]
            (
                "x.sql",
                "SELECT name FROM users WHERE id = 1; -- c",
                0,
                "keyword",
            ),
            #[cfg(feature = "lang-cmake")]
            ("CMakeLists.txt", "set(A \"hi\") # c", 0, "function.builtin"),
            #[cfg(feature = "lang-cmake")]
            ("CMakeLists.txt", "set(A \"hi\") # c", 12, "comment"),
            #[cfg(feature = "lang-zig")]
            (
                "x.zig",
                "const std = @import(\"std\"); // c",
                12,
                "keyword.import",
            ),
            #[cfg(feature = "lang-elixir")]
            ("x.ex", "def f, do: \"hi\" # c", 0, "keyword.function"),
            #[cfg(feature = "lang-haskell")]
            ("x.hs", "main = putStrLn \"hi\" -- c", 21, "comment"),
            #[cfg(feature = "lang-scala")]
            ("x.scala", "object A { val s = \"hi\" }", 19, "string"),
            #[cfg(feature = "lang-dart")]
            ("x.dart", "void main() { var s = \"hi\"; }", 22, "string"),
            #[cfg(feature = "lang-r")]
            (
                "x.R",
                "f <- function(x) { \"hi\" } # c",
                5,
                "keyword.function",
            ),
            #[cfg(feature = "lang-vue")]
            (
                "x.vue",
                "<template><div class=\"a\">hi</div></template>",
                15,
                "tag.attribute",
            ),
            // its <script> is JavaScript
            #[cfg(all(feature = "lang-svelte", feature = "lang-javascript"))]
            (
                "x.svelte",
                "<script>let a = 1;</script><p>{a}</p>",
                8,
                "keyword",
            ),
            #[cfg(feature = "lang-graphql")]
            (
                "x.graphql",
                "query Q { user(id: \"1\") { name } }",
                0,
                "keyword",
            ),
            #[cfg(feature = "lang-terraform")]
            (
                "x.tf",
                "resource \"aws_s3_bucket\" \"b\" { bucket = \"hi\" }",
                0,
                "keyword",
            ),
            #[cfg(feature = "lang-terraform")]
            ("x.hcl", "a = \"hi\" # c", 4, "string"),
            #[cfg(feature = "lang-nix")]
            ("x.nix", "{ a = \"hi\"; } # c", 6, "string"),
            #[cfg(feature = "lang-xml")]
            ("x.xml", "<a href=\"hi\">t</a>", 3, "tag.attribute"),
            #[cfg(feature = "lang-diff")]
            ("x.diff", "+added", 1, "diff.plus"),
            #[cfg(feature = "lang-protobuf")]
            (
                "x.proto",
                "syntax = \"proto3\"; message A {}",
                19,
                "keyword.type",
            ),
            #[cfg(feature = "lang-gotmpl")]
            ("x.tmpl", "{{ if .A }}hi{{ end }}", 3, "keyword.conditional"),
            #[cfg(feature = "lang-jinja")]
            (
                "x.j2",
                "{% if a %}{{ b }}{% endif %}",
                3,
                "keyword.conditional",
            ),
            #[cfg(feature = "lang-ini")]
            ("x.ini", "[section]", 1, "markup.heading"),
            #[cfg(feature = "lang-properties")]
            ("x.properties", "a = hi", 0, "property"),
            #[cfg(feature = "lang-sshconfig")]
            ("ssh_config", "Host example", 0, "keyword"),
            #[cfg(feature = "lang-git")]
            (".gitconfig", "[user]", 1, "markup.heading"),
            #[cfg(feature = "lang-git")]
            ("COMMIT_EDITMSG", "fix: a thing", 5, "markup.heading"),
            #[cfg(feature = "lang-git")]
            (".gitignore", "*.o", 1, "string.special.path"),
            #[cfg(feature = "lang-git")]
            (".gitattributes", "*.png binary", 6, "variable.builtin"),
            #[cfg(feature = "lang-git")]
            ("git-rebase-todo", "pick abc123 msg", 0, "keyword"),
            #[cfg(feature = "lang-nginx")]
            ("nginx.conf", "server {\n    listen 80;\n}\n", 0, "keyword"),
            #[cfg(feature = "lang-starlark")]
            ("BUILD.bazel", "load(\"//a:b.bzl\", \"c\") # c", 5, "string"),
            #[cfg(feature = "lang-just")]
            ("justfile", "build: # c", 0, "function"),
            #[cfg(feature = "lang-hyprlang")]
            (
                "hyprland.conf",
                "monitor = DP-1, 1920x1080, 0x0, 1",
                0,
                "keyword",
            ),
            #[cfg(feature = "lang-editorconfig")]
            (".editorconfig", "root = true", 0, "property"),
            #[cfg(feature = "lang-jsonnet")]
            ("x.jsonnet", "local a = \"hi\"; a // c", 0, "keyword"),
            #[cfg(feature = "lang-json5")]
            ("x.json5", "{ a: \"hi\" } // c", 12, "comment"),
            #[cfg(feature = "lang-requirements")]
            ("requirements.txt", "requests==2.31.0 # c", 17, "comment"),
            #[cfg(feature = "lang-bash")]
            (".env", "A=hi # c", 5, "comment"),
        ];
        for &(file, text, column, name) in cases {
            let (buffer, syntax) = highlighted(file, text);
            let spans = syntax.highlights(&buffer, 0..1);
            assert_eq!(
                name_at(&spans, 0, column),
                Some(name),
                "{file}: {text:?} at {column}"
            );
        }
    }

    #[test]
    fn neovims_spell_and_private_captures_are_not_colours() {
        assert!(!draws("spell"));
        assert!(!draws("nospell"));
        assert!(!draws("_function"));
        assert!(draws("comment"));
        assert!(draws("keyword.function"));
    }

    #[test]
    #[cfg(feature = "lang-javascript")]
    fn strings_in_strings_are_noted_once_a_line() {
        let text = format!("x = {}`\n\n\n\n`{}", "`${".repeat(200), "}`".repeat(200));
        let lines = highlight_text(Path::new("x.js"), &text);
        assert!(lines[2].len() < 10, "{}", lines[2].len());
    }

    #[test]
    #[cfg(feature = "lang-json")]
    fn a_text_object_is_looked_for_in_a_deep_tree() {
        let text = format!("{}0{}", "[".repeat(100_000), "]".repeat(100_000));
        let (buffer, syntax) = highlighted("x.json", &text);
        let found = syntax.object(
            &buffer,
            SyntaxObject::Function,
            Position::new(0, 0),
            true,
            1,
        );
        assert_eq!(found, None);
        let inner = Position::new(0, 100_000);
        let found = syntax.object(&buffer, SyntaxObject::Function, inner, true, 1);
        assert_eq!(found, None);
    }

    #[test]
    #[cfg(feature = "lang-gotmpl")]
    fn a_long_helm_file_is_coloured_in_time() {
        let text: String = (0..6000)
            .map(|n| format!("key{n}: \"{{{{ .Values.value }}}}\"\n"))
            .collect();
        let dir = crate::testing::TempDir::new("helm-long");
        let is_in_time = |_| {
            let start = std::time::Instant::now();
            let lines = highlight_text(&dir.join("helmfile.yaml"), &text);
            let took = start.elapsed();
            assert!(lines[5999].iter().any(|(_, name)| name == "property"));
            took.as_secs() < 5
        };
        // a busy machine can make one try slow, not each of them
        assert!((0..3).any(is_in_time));
    }

    #[test]
    #[cfg(feature = "lang-html")]
    fn a_language_in_another_is_read_once_until_the_text_changes() {
        let (mut buffer, mut syntax) = highlighted("x.html", "<script>let a = 1;</script>");
        for _ in 0..3 {
            let spans = syntax.highlights(&buffer, 0..1);
            assert_eq!(name_at(&spans, 0, 8), Some("keyword"));
        }
        assert_eq!(syntax.trees.borrow().len(), 1);
        buffer.insert(Position::new(0, 8), "// ");
        let changes = buffer.take_changes();
        syntax.update(&buffer, &changes);
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 11), Some("comment"));
    }
}
