//! Syntax highlighting with tree-sitter. The tree is kept in step with every edit and parsed
//! again incrementally; only the visible lines are queried for highlights. Parts written in
//! another language (Markdown code fences, HTML `<script>`) are parsed on demand and drawn on top.

mod language;

pub use language::Language;

use std::cell::OnceCell;
use std::cmp::Reverse;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use streaming_iterator::StreamingIterator;
use tree_sitter::{InputEdit, Node, Parser, Point, Query, QueryCursor, Tree};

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
            lines[line].push((from..to, span.name.to_string()));
        }
    }
    lines
}

/// How deep injected parts may nest (HTML in Markdown's inline text is two levels).
const MAX_INJECTION_DEPTH: usize = 3;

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
            Query::new(&grammar, rules)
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

/// A capture found while highlighting, before it becomes a span.
struct Found<'a> {
    bytes: Range<usize>,
    depth: usize,
    pattern: usize,
    name: &'a str,
}

pub struct Syntax {
    root: Arc<Grammar>,
    parser: Parser,
    tree: Option<Tree>,
    /// Every language a part could be written in, compiled the first time one is needed.
    injected: Vec<(Language, OnceCell<Option<Arc<Grammar>>>)>,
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
        };
        syntax.tree = syntax.parse(buffer);
        Ok(syntax)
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
            &mut found,
        );
        found.sort_by_key(|found| {
            (
                found.depth,
                Reverse(found.bytes.len()),
                Reverse(found.pattern),
            )
        });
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
    /// are in other languages.
    fn collect<'a>(
        &'a self,
        grammar: &'a Grammar,
        root: Node,
        bytes: Range<usize>,
        buffer: &Buffer,
        depth: usize,
        found: &mut Vec<Found<'a>>,
    ) {
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(bytes.clone());
        let text = |node: Node| buffer.byte_chunks(node.byte_range());
        let names = grammar.highlights.capture_names();
        let mut matches = cursor.matches(&grammar.highlights, root, text);
        while let Some(found_match) = matches.next() {
            for capture in found_match.captures() {
                // sorting puts lower pattern numbers on top, so flip them when later rules win
                let pattern = if grammar.language.later_rules_win {
                    usize::MAX - found_match.pattern_index
                } else {
                    found_match.pattern_index
                };
                found.push(Found {
                    bytes: capture.node.byte_range(),
                    depth,
                    pattern,
                    name: names[capture.index as usize],
                });
            }
        }
        if depth >= MAX_INJECTION_DEPTH {
            return;
        }
        for (name, range) in injections(grammar, root, bytes.clone(), buffer) {
            let Some(injected) = self.injected_grammar(&name) else {
                continue;
            };
            let mut parser = Parser::new();
            if parser.set_language(&injected.grammar).is_err()
                || parser.set_included_ranges(&[range]).is_err()
            {
                continue;
            }
            let mut read = |byte: usize, _: Point| buffer.bytes_at(byte);
            if let Some(tree) = parser.parse_with_options(&mut read, None, None) {
                self.collect(
                    injected,
                    tree.root_node(),
                    bytes.clone(),
                    buffer,
                    depth + 1,
                    found,
                );
            }
        }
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
fn injections(
    grammar: &Grammar,
    root: Node,
    bytes: Range<usize>,
    buffer: &Buffer,
) -> Vec<(String, tree_sitter::Range)> {
    let Some(query) = &grammar.injections else {
        return Vec::new();
    };
    let content = query.capture_index_for_name("injection.content");
    let language = query.capture_index_for_name("injection.language");
    let mut cursor = QueryCursor::new();
    cursor.set_byte_range(bytes);
    let text = |node: Node| buffer.byte_chunks(node.byte_range());
    let mut matches = cursor.matches(query, root, text);
    let mut parts = Vec::new();
    while let Some(found_match) = matches.next() {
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
            parts.push((name, capture.node.range()));
        }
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
        assert_eq!(name_at(&spans, 0, 0), Some("keyword"));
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
    fn markdown_blocks_inline_text_and_code_fences() {
        let text = "# Title\n\nSome **bold** and `code`.\n\n```rust\nfn main() {}\n```";
        let (buffer, syntax) = highlighted("x.md", text);
        let spans = syntax.highlights(&buffer, 0..buffer.line_count());
        assert_eq!(name_at(&spans, 0, 2), Some("text.title"));
        assert_eq!(name_at(&spans, 2, 7), Some("text.strong"));
        assert_eq!(name_at(&spans, 2, 19), Some("text.literal"));
        assert_eq!(name_at(&spans, 5, 0), Some("keyword"));
        assert_eq!(name_at(&spans, 5, 3), Some("function"));
        assert_eq!(name_at(&spans, 5, 2), Some("none"));
    }

    #[test]
    fn html_script_and_style_use_their_languages() {
        let text =
            "<p class=\"a\">hi</p>\n<script>let a = 1;</script>\n<style>p { color: red; }</style>";
        let (buffer, syntax) = highlighted("x.html", text);
        let spans = syntax.highlights(&buffer, 0..3);
        assert_eq!(name_at(&spans, 0, 1), Some("tag"));
        assert_eq!(name_at(&spans, 0, 3), Some("attribute"));
        assert_eq!(name_at(&spans, 1, 8), Some("keyword"));
        assert_eq!(name_at(&spans, 2, 11), Some("property"));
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
    fn json_keys_are_not_plain_strings() {
        let (buffer, syntax) = highlighted("x.json", "{\"a\": \"b\"}");
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 1), Some("string.special.key"));
        assert_eq!(name_at(&spans, 0, 7), Some("string"));
    }

    #[test]
    fn css_properties_and_at_rules() {
        let (buffer, syntax) = highlighted("x.css", "@media screen { a { color: red; } }");
        let spans = syntax.highlights(&buffer, 0..1);
        assert_eq!(name_at(&spans, 0, 0), Some("keyword"));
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
                .any(|(cols, name)| *cols == (5..7) && name == "keyword")
        );
        assert!(highlight_text(Path::new("notes.txt"), "fn")[0].is_empty());
    }

    #[test]
    fn unknown_extensions_have_no_language() {
        assert!(Language::for_path(std::path::Path::new("notes.txt")).is_none());
        assert!(Language::for_path(std::path::Path::new("Makefile")).is_none());
    }
}
