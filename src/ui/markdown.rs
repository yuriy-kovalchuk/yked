//! The Markdown preview, shown beside the text: headings,
//! lists, quotes, tables and code blocks drawn in terminal text, wrapped to the width.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use regex::Regex;
use unicode_width::UnicodeWidthStr;

use super::diff::code_line;
use crate::editor::PageLink;
use crate::syntax;
use crate::text::Buffer;

const HEADING_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xcc, 0x78, 0x32))
    .add_modifier(Modifier::BOLD);
/// Headings 4 to 6 step down from the others: lighter, then plain, then grey.
const HEADING_4_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xe8, 0xbf, 0x6a))
    .add_modifier(Modifier::BOLD);
const HEADING_5_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const HEADING_6_STYLE: Style = Style::new()
    .fg(Color::Rgb(0x80, 0x80, 0x80))
    .add_modifier(Modifier::BOLD);
const QUIET_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const LINK_STYLE: Style = Style::new()
    .fg(Color::Rgb(0x58, 0x9d, 0xf6))
    .add_modifier(Modifier::UNDERLINED);
const CODE_STYLE: Style = Style::new().bg(Color::Rgb(0x3c, 0x3f, 0x41));
const CODE_BLOCK_STYLE: Style = Style::new().bg(Color::Rgb(0x31, 0x33, 0x35));
const BULLET: &str = "• ";
const QUOTE_BAR: &str = "│ ";
/// A definition under its term (`Term` then `: what it means`), indented.
const DEFINITION_MARKER: &str = "  → ";
/// A web address in plain text, which becomes a link: up to a space or angle bracket, and
/// not ending in punctuation that more likely ends the sentence.
static BARE_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"https?://[^\s<>]*[^\s<>.,;:!?'")\]]"#).expect("the pattern compiles")
});
const COLUMN_GAP: &str = " │ ";

/// A rendered page: its lines and, for the preview's cursor, where each line came from, its
/// links and its headings' anchors.
#[derive(Default)]
pub struct Rendered {
    pub lines: Vec<Line<'static>>,
    /// For each line, the line of the Markdown text it comes from.
    pub sources: Vec<usize>,
    pub links: Vec<PageLink>,
    /// Each heading's anchor, as links name it (`#getting-started`), and its line.
    pub anchors: Vec<(String, usize)>,
}

/// A rendered page, shared between drawing and the cache.
type Page = Rc<Rendered>;

/// Text on its way to the page, with the target of the link it is in, if any.
type Piece = (Span<'static>, Option<String>);

thread_local! {
    /// Each previewed file's page as last rendered, with the buffer revision and width it was
    /// rendered for: a long file takes a while, and the page only changes with those.
    static PAGES: RefCell<HashMap<PathBuf, (usize, usize, Page)>> = RefCell::default();
}

/// `buffer`'s page at `width` columns, rendered again only when the text or width changed.
pub fn page(buffer: &Buffer, width: usize) -> Page {
    let path = buffer.path().map(Path::to_path_buf).unwrap_or_default();
    let revision = buffer.revision();
    PAGES.with_borrow_mut(|pages| {
        if let Some((at, at_width, lines)) = pages.get(&path)
            && (*at, *at_width) == (revision, width)
        {
            return Rc::clone(lines);
        }
        let lines = Rc::new(render(&buffer.text(), width));
        pages.insert(path, (revision, width, Rc::clone(&lines)));
        lines
    })
}

/// `text` rendered to `width` columns.
pub fn render(text: &str, width: usize) -> Rendered {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_GFM
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_DEFINITION_LIST
        | Options::ENABLE_SUPERSCRIPT
        | Options::ENABLE_SUBSCRIPT
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_MATH;
    let mut renderer = Renderer {
        width,
        ..Renderer::default()
    };
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        renderer.source = line_starts.partition_point(|&start| start <= range.start) - 1;
        renderer.event(event);
    }
    renderer.flush();
    let ends_blank = renderer.is_after_blank() && !renderer.page.lines.is_empty();
    let mut page = renderer.page;
    if ends_blank {
        page.lines.pop();
        page.sources.pop();
    }
    page
}

/// A table being read: its rows of cells, the first row the header, and each column's
/// alignment (`:--`, `:-:`, `--:`).
#[derive(Default)]
struct Table {
    rows: Vec<Vec<Vec<Piece>>>,
    /// The line of the text each row is on.
    sources: Vec<usize>,
    alignments: Vec<Alignment>,
}

#[derive(Default)]
struct Renderer {
    width: usize,
    page: Rendered,
    /// The line of the text the event being read starts on.
    source: usize,
    /// The line of the text the lines being put out come from.
    block_source: usize,
    /// The target of the link being read.
    link: Option<String>,
    /// The block being read: its text, still to wrap.
    inline: Vec<Piece>,
    /// Inline styles open (bold, a link ...), innermost last.
    styles: Vec<Style>,
    /// Open lists: the next number of an ordered one, None for bullets.
    lists: Vec<Option<u64>>,
    /// The width of each open list item's marker, which its other lines are indented by.
    items: Vec<usize>,
    /// The marker of an item whose first line isn't out yet.
    marker: Option<String>,
    /// The open quotes' bars, outermost first: grey, or an alert's colour.
    quotes: Vec<Style>,
    /// The line last put out was a blank one (with only quote bars, if any).
    blank_at: Option<usize>,
    /// Footnotes by name, numbered as they are first met.
    footnotes: HashMap<String, usize>,
    /// Inside `^...^` (true) or `~...~` (false).
    script: Option<bool>,
    /// HTML tags open whose style is on `styles`, innermost last.
    html_open: Vec<String>,
    /// A code block being read: its language and text.
    code: Option<(String, String)>,
    /// The line of the text a code block's first line of code is on.
    code_start: usize,
    table: Option<Table>,
    /// Inside front matter, which isn't shown.
    is_metadata: bool,
}

impl Renderer {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) if self.is_metadata => drop(text),
            Event::Text(text) => match &mut self.code {
                Some((_, code)) => code.push_str(&text),
                None => self.text(&text),
            },
            Event::Code(code) => self.push(code.to_string(), CODE_STYLE),
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                self.push(math.to_string(), CODE_STYLE)
            }
            Event::Html(html) | Event::InlineHtml(html) => self.html(&html),
            Event::FootnoteReference(name) => {
                let number = self.footnote(&name);
                let mark = superscript(&number.to_string()).unwrap_or_default();
                self.link = Some(format!("#^{}", name.to_lowercase()));
                self.push(mark, LINK_STYLE);
                self.link = None;
            }
            Event::SoftBreak => self.push(" ".to_string(), Style::new()),
            Event::HardBreak => self.inline.push((Span::raw("\n"), None)),
            Event::Rule => {
                self.flush();
                self.block_source = self.source;
                let rule = "─".repeat(self.room());
                self.emit(plain(vec![Span::styled(rule, QUIET_STYLE)]));
                self.blank();
            }
            Event::TaskListMarker(is_done) => {
                let mark = if is_done { "☑ " } else { "☐ " };
                match &mut self.marker {
                    Some(marker) => *marker = mark.to_string(),
                    None => self.push(mark.to_string(), Style::new()),
                }
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        let style = match &tag {
            Tag::Emphasis => Some(Style::new().add_modifier(Modifier::ITALIC)),
            Tag::Strong => Some(Style::new().add_modifier(Modifier::BOLD)),
            Tag::Strikethrough => Some(Style::new().add_modifier(Modifier::CROSSED_OUT)),
            Tag::Link { .. } => Some(LINK_STYLE),
            Tag::Image { .. } => Some(QUIET_STYLE),
            Tag::Heading { level, .. } => Some(heading_style(*level)),
            Tag::DefinitionListTitle => Some(Style::new().add_modifier(Modifier::BOLD)),
            Tag::Superscript | Tag::Subscript => {
                self.script = Some(matches!(tag, Tag::Superscript));
                return;
            }
            _ => None,
        };
        if let Tag::Link { dest_url, .. } = &tag {
            self.link = Some(dest_url.to_string());
        }
        if let Some(style) = style {
            self.styles.push(style);
            if matches!(tag, Tag::Image { .. }) {
                self.push("[image: ".to_string(), Style::new());
            }
            if !matches!(tag, Tag::Heading { .. } | Tag::DefinitionListTitle) {
                return;
            }
        }
        if !matches!(tag, Tag::TableCell | Tag::TableHead | Tag::TableRow) {
            // a block starts: what came before it (an item's text in a tight list) goes out
            self.flush();
        }
        match tag {
            Tag::List(first) => self.lists.push(first),
            Tag::Item => {
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}. ", *number - 1)
                    }
                    _ => BULLET.to_string(),
                };
                self.items.push(marker.width());
                self.marker = Some(marker);
            }
            Tag::BlockQuote(kind) => {
                let (bar, title) = quote_look(kind);
                self.quotes.push(bar);
                if let Some(title) = title {
                    self.block_source = self.source;
                    let title = Span::styled(title, bar.add_modifier(Modifier::BOLD));
                    self.emit(plain(vec![title]));
                }
            }
            Tag::FootnoteDefinition(name) => {
                let number = self.footnote(&name);
                let anchor = format!("^{}", name.to_lowercase());
                self.page.anchors.push((anchor, self.page.lines.len()));
                let marker = format!("{} ", superscript(&number.to_string()).unwrap_or_default());
                self.items.push(marker.width());
                self.marker = Some(marker);
            }
            Tag::DefinitionListDefinition => {
                self.items.push(DEFINITION_MARKER.width());
                self.marker = Some(DEFINITION_MARKER.to_string());
            }
            Tag::CodeBlock(kind) => {
                let is_fenced = matches!(kind, CodeBlockKind::Fenced(_));
                self.code_start = self.source + usize::from(is_fenced);
                let language = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::Table(alignments) => {
                self.table = Some(Table {
                    rows: Vec::new(),
                    sources: Vec::new(),
                    alignments,
                })
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                    table.sources.push(self.source);
                }
            }
            Tag::MetadataBlock(_) => self.is_metadata = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                self.styles.pop();
            }
            TagEnd::Superscript | TagEnd::Subscript => self.script = None,
            TagEnd::DefinitionListTitle => {
                self.styles.pop();
                self.flush();
            }
            TagEnd::DefinitionListDefinition | TagEnd::FootnoteDefinition => {
                self.flush();
                self.items.pop();
                self.marker = None;
            }
            TagEnd::DefinitionList => self.blank(),
            TagEnd::HtmlBlock => {
                self.close_html();
                self.flush();
                self.blank();
            }
            TagEnd::Link => {
                self.styles.pop();
                self.link = None;
            }
            TagEnd::Image => {
                self.push("]".to_string(), Style::new());
                self.styles.pop();
            }
            TagEnd::Heading(level) => {
                self.styles.pop();
                let title: String = self
                    .inline
                    .iter()
                    .map(|(span, _)| span.content.as_ref())
                    .collect();
                self.page
                    .anchors
                    .push((anchor(&title), self.page.lines.len()));
                let lines = self.wrap_inline();
                let underline = match level {
                    HeadingLevel::H1 => Some("═"),
                    HeadingLevel::H2 => Some("─"),
                    _ => None,
                };
                let longest = lines.iter().map(|line| width(line)).max().unwrap_or(0);
                for line in lines {
                    self.emit(line);
                }
                if let Some(underline) = underline {
                    let rule = underline.repeat(longest.saturating_sub(self.indent_width()));
                    self.emit(plain(vec![Span::styled(rule, HEADING_STYLE)]));
                }
                self.blank();
            }
            // a tight list's items have no paragraphs; a loose one's are spaced out, as on GitHub
            TagEnd::Paragraph => {
                self.close_html();
                self.flush();
                self.blank();
            }
            TagEnd::Item => {
                self.flush();
                self.items.pop();
                self.marker = None;
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                if self.lists.is_empty() {
                    self.blank();
                }
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes.pop();
                // a blank line the quote ended with keeps only the bars still open
                if let Some(blank) = self.blank_at.filter(|_| self.is_after_blank()) {
                    self.page.lines[blank] = self.bars();
                }
                self.blank();
            }
            TagEnd::CodeBlock => self.end_code_block(),
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inline);
                if let Some(row) = self.table.as_mut().and_then(|table| table.rows.last_mut()) {
                    row.push(cell);
                }
            }
            TagEnd::Table => self.end_table(),
            TagEnd::MetadataBlock(_) => self.is_metadata = false,
            _ => {}
        }
    }

    /// Text in the open styles plus `style`.
    fn push(&mut self, text: String, style: Style) {
        let style = self
            .styles
            .iter()
            .fold(Style::new(), |all, open| all.patch(*open))
            .patch(style);
        if self.inline.is_empty() {
            self.block_source = self.source;
        }
        self.inline
            .push((Span::styled(text, style), self.link.clone()));
    }

    /// Plain text: `^...^` and `~...~` as small raised or lowered chars where Unicode has
    /// them, and web addresses as links.
    fn text(&mut self, text: &str) {
        if let Some(is_super) = self.script {
            let small = if is_super {
                superscript(text)
            } else {
                subscript(text)
            };
            let mark = if is_super { "^" } else { "_" };
            self.push(
                small.unwrap_or_else(|| format!("{mark}{text}")),
                Style::new(),
            );
            return;
        }
        if self.link.is_some() {
            return self.push(text.to_string(), Style::new());
        }
        let mut done = 0;
        for found in BARE_URL.find_iter(text) {
            if found.start() > done {
                self.push(text[done..found.start()].to_string(), Style::new());
            }
            self.link = Some(found.as_str().to_string());
            self.push(found.as_str().to_string(), LINK_STYLE);
            self.link = None;
            done = found.end();
        }
        if done < text.len() {
            self.push(text[done..].to_string(), Style::new());
        }
    }

    /// The number of footnote `name`: the next one when it is new.
    fn footnote(&mut self, name: &str) -> usize {
        let next = self.footnotes.len() + 1;
        *self.footnotes.entry(name.to_string()).or_insert(next)
    }

    /// Raw HTML: the common tags (`<br>`, `<b>`, `<i>`, `<kbd>`, `<a href>`, `<img alt>`,
    /// `<details>` / `<summary>`, blocks) as the page would show them; others and comments
    /// are left out.
    fn html(&mut self, html: &str) {
        let mut rest = html;
        while let Some(open) = rest.find('<') {
            self.html_text(&rest[..open]);
            rest = &rest[open..];
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
                continue;
            }
            let Some(close) = rest.find('>') else {
                break;
            };
            self.html_tag(&rest[1..close]);
            rest = &rest[close + 1..];
        }
        self.html_text(rest);
    }

    /// Text between HTML tags: runs of spaces and line breaks are one space, as in a browser.
    fn html_text(&mut self, text: &str) {
        let words = decode_entities(&text.split_whitespace().collect::<Vec<_>>().join(" "));
        let is_line_start = self
            .inline
            .last()
            .is_none_or(|(span, _)| span.content == "\n");
        let mut shown = String::new();
        if text.starts_with(char::is_whitespace) && !is_line_start {
            shown.push(' ');
        }
        shown.push_str(&words);
        if text.ends_with(char::is_whitespace) && !words.is_empty() {
            shown.push(' ');
        }
        if !shown.is_empty() {
            self.push(shown, Style::new());
        }
    }

    fn html_tag(&mut self, tag: &str) {
        let tag = tag.trim().trim_end_matches('/').trim();
        let (is_closing, tag) = match tag.strip_prefix('/') {
            Some(name) => (true, name),
            None => (false, tag),
        };
        let name = tag
            .split(char::is_whitespace)
            .next()
            .unwrap_or("")
            .to_lowercase();
        let style = match name.as_str() {
            "b" | "strong" => Some(Style::new().add_modifier(Modifier::BOLD)),
            "i" | "em" => Some(Style::new().add_modifier(Modifier::ITALIC)),
            "s" | "del" | "strike" => Some(Style::new().add_modifier(Modifier::CROSSED_OUT)),
            "u" | "ins" => Some(Style::new().add_modifier(Modifier::UNDERLINED)),
            "code" | "kbd" | "tt" => Some(CODE_STYLE),
            "a" => Some(LINK_STYLE),
            "summary" => Some(Style::new().add_modifier(Modifier::BOLD)),
            _ => None,
        };
        match (name.as_str(), is_closing, style) {
            ("br", ..) => self.html_break(),
            ("img", false, _) => {
                let alt = attribute(tag, "alt").unwrap_or_default();
                self.push(format!("[image: {alt}]"), QUIET_STYLE);
            }
            ("summary", false, Some(style)) => {
                self.html_break();
                self.push("▸ ".to_string(), QUIET_STYLE);
                self.open_html(&name, style);
            }
            ("summary", true, _) => {
                self.close_html_tag(&name);
                self.html_break();
            }
            ("a", false, Some(style)) => {
                self.link = attribute(tag, "href");
                self.open_html(&name, style);
            }
            ("a", true, _) => {
                self.close_html_tag(&name);
                self.link = None;
            }
            (_, false, Some(style)) => self.open_html(&name, style),
            (_, true, Some(_)) => self.close_html_tag(&name),
            ("p" | "div" | "details" | "ul" | "ol" | "li" | "table" | "tr" | "blockquote", ..)
            | ("pre" | "hr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6", ..) => self.html_break(),
            _ => {}
        }
    }

    /// A new line in HTML, unless one was just started.
    fn html_break(&mut self) {
        if self
            .inline
            .last()
            .is_some_and(|(span, _)| span.content != "\n")
        {
            self.inline.push((Span::raw("\n"), None));
        }
    }

    fn open_html(&mut self, name: &str, style: Style) {
        self.styles.push(style);
        self.html_open.push(name.to_string());
    }

    /// `</name>`: its style ends, if it is the innermost tag open.
    fn close_html_tag(&mut self, name: &str) {
        if self.html_open.last().is_some_and(|open| open == name) {
            self.html_open.pop();
            self.styles.pop();
        }
    }

    /// At the end of a block, HTML tags left open end too.
    fn close_html(&mut self) {
        while self.html_open.pop().is_some() {
            self.styles.pop();
        }
        self.link = None;
    }

    /// The block read so far, wrapped and put out.
    fn flush(&mut self) {
        if self.inline.is_empty() {
            return;
        }
        for line in self.wrap_inline() {
            self.emit(line);
        }
    }

    fn wrap_inline(&mut self) -> Vec<Vec<Piece>> {
        let mut pieces = std::mem::take(&mut self.inline);
        // a break at the very end (a closing HTML block tag) makes no empty line
        while pieces.last().is_some_and(|(span, _)| span.content == "\n") {
            pieces.pop();
        }
        wrap(&pieces, self.room())
    }

    /// One line out, after the quote bars and the list indent (or the item's marker); where
    /// its links are is noted.
    fn emit(&mut self, pieces: Vec<Piece>) {
        let indent = self.indent_width();
        let mut line: Vec<Span> = self
            .quotes
            .iter()
            .map(|bar| Span::styled(QUOTE_BAR, *bar))
            .collect();
        match self.marker.take() {
            Some(marker) => {
                line.push(Span::raw(" ".repeat(indent - marker.width())));
                line.push(Span::styled(marker, QUIET_STYLE));
            }
            None => line.push(Span::raw(" ".repeat(indent))),
        }
        line.retain(|span| !span.content.is_empty());
        let row = self.page.lines.len();
        let mut col: usize = line.iter().map(|span| span.content.chars().count()).sum();
        for (span, link) in pieces {
            let length = span.content.chars().count();
            if let Some(target) = link {
                match self.page.links.last_mut() {
                    // a link's words wrapped as one piece each, joined again
                    Some(last)
                        if last.line == row && last.cols.end == col && last.target == target =>
                    {
                        last.cols.end += length;
                    }
                    _ => self.page.links.push(PageLink {
                        line: row,
                        cols: col..col + length,
                        target,
                    }),
                }
            }
            col += length;
            line.push(span);
        }
        self.page.lines.push(Line::from(line));
        self.page.sources.push(self.block_source);
    }

    /// An empty line between blocks (inside a quote, with its bars), never two in a row.
    fn blank(&mut self) {
        if self.is_after_blank() {
            return;
        }
        self.blank_at = Some(self.page.lines.len());
        let bars = self.bars();
        self.page.lines.push(bars);
        self.page.sources.push(self.block_source);
    }

    /// A blank line's quote bars, one per quote open.
    fn bars(&self) -> Line<'static> {
        let mut bars = Vec::new();
        for (depth, bar) in self.quotes.iter().enumerate() {
            if depth > 0 {
                bars.push(Span::raw(" "));
            }
            bars.push(Span::styled(QUOTE_BAR.trim_end(), *bar));
        }
        Line::from(bars)
    }

    /// Whether the page is empty or ends in a blank line.
    fn is_after_blank(&self) -> bool {
        self.page.lines.is_empty() || self.blank_at == Some(self.page.lines.len() - 1)
    }

    fn indent_width(&self) -> usize {
        self.items.iter().sum()
    }

    /// The columns left for text after the quote bars and the list indent.
    fn room(&self) -> usize {
        let used = self.quotes.len() * QUOTE_BAR.width() + self.indent_width();
        self.width.saturating_sub(used).max(1)
    }

    /// The code in its language's colours, on a darker background across the width, its
    /// language at the right of the first line; a line too long goes on below, after `↪`.
    fn end_code_block(&mut self) {
        let Some((language, code)) = self.code.take() else {
            return;
        };
        let highlights = syntax::highlight_code(&language, &code);
        let width = self.room().saturating_sub(1).max(1);
        let more = CODE_BLOCK_STYLE.patch(QUIET_STYLE);
        for (index, text) in code.lines().enumerate() {
            let colours = highlights.get(index).map_or(&[][..], Vec::as_slice);
            // wide enough for every char (a tab is at most 8 columns); its padding goes
            let room = text.chars().count() * 8 + 1;
            let mut spans = code_line(text, colours, CODE_BLOCK_STYLE, &[], room).spans;
            spans.pop();
            self.block_source = self.code_start + index;
            for (part, piece) in cut(&spans, width).into_iter().enumerate() {
                let lead = if part == 0 { " " } else { "↪" };
                let mut line = vec![Span::styled(lead, more)];
                let mut padding = width - piece.iter().map(Span::width).sum::<usize>();
                line.extend(piece);
                let label = (index == 0 && part == 0 && !language.is_empty())
                    .then(|| format!("{language} "))
                    .filter(|label| label.width() < padding);
                if let Some(label) = &label {
                    padding -= label.width();
                }
                line.push(Span::styled(" ".repeat(padding), CODE_BLOCK_STYLE));
                line.extend(label.map(|label| Span::styled(label, more)));
                self.emit(plain(line));
            }
        }
        self.blank();
    }

    /// The cells lined up in columns, the header bold and ruled off; columns too wide for
    /// the room share it.
    fn end_table(&mut self) {
        let Some(table) = self.table.take() else {
            return;
        };
        let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0; columns];
        for row in &table.rows {
            for (column, cell) in row.iter().enumerate() {
                widths[column] = widths[column].max(width(cell));
            }
        }
        let gaps = COLUMN_GAP.width() * columns.saturating_sub(1);
        let room = self.room().saturating_sub(gaps);
        if widths.iter().sum::<usize>() > room {
            widths = share_out(&widths, room);
        }
        for (index, row) in table.rows.iter().enumerate() {
            self.block_source = table.sources.get(index).copied().unwrap_or(self.source);
            // each cell wrapped in its column; the row is as tall as its tallest cell
            let cells: Vec<Vec<Vec<Piece>>> = widths
                .iter()
                .enumerate()
                .map(|(column, width)| match row.get(column) {
                    Some(cell) if !cell.is_empty() => wrap(cell, *width),
                    _ => vec![Vec::new()],
                })
                .collect();
            let height = cells.iter().map(Vec::len).max().unwrap_or(1);
            for line in 0..height {
                let mut spans = Vec::new();
                for (column, width) in widths.iter().enumerate() {
                    if column > 0 {
                        spans.push((Span::styled(COLUMN_GAP, QUIET_STYLE), None));
                    }
                    let part = cells[column].get(line).map_or(&[][..], Vec::as_slice);
                    let alignment = table.alignments.get(column).copied();
                    let mut cell = fit(part, *width, alignment.unwrap_or(Alignment::None));
                    if index == 0 {
                        cell = cell
                            .into_iter()
                            .map(|(span, link)| (span.patch_style(Modifier::BOLD), link))
                            .collect();
                    }
                    spans.extend(cell);
                }
                self.emit(spans);
            }
            if index == 0 {
                let rule: Vec<String> = widths.iter().map(|width| "─".repeat(*width)).collect();
                self.emit(plain(vec![Span::styled(rule.join("─┼─"), QUIET_STYLE)]));
            }
        }
        self.blank();
    }
}

/// How heading `level` looks: levels 1 to 3 in orange (1 and 2 underlined too), then
/// lighter, plain and grey.
fn heading_style(level: HeadingLevel) -> Style {
    match level {
        HeadingLevel::H1 | HeadingLevel::H2 | HeadingLevel::H3 => HEADING_STYLE,
        HeadingLevel::H4 => HEADING_4_STYLE,
        HeadingLevel::H5 => HEADING_5_STYLE,
        HeadingLevel::H6 => HEADING_6_STYLE,
    }
}

/// A quote's bar, and for a GitHub alert (`> [!NOTE]`) its colour and title line.
fn quote_look(kind: Option<BlockQuoteKind>) -> (Style, Option<&'static str>) {
    let alert = |r, g, b, title| (Style::new().fg(Color::Rgb(r, g, b)), Some(title));
    match kind {
        None => (QUIET_STYLE, None),
        Some(BlockQuoteKind::Note) => alert(0x44, 0x93, 0xf8, "ⓘ Note"),
        Some(BlockQuoteKind::Tip) => alert(0x3f, 0xb9, 0x50, "✦ Tip"),
        Some(BlockQuoteKind::Important) => alert(0xab, 0x7d, 0xf8, "‼ Important"),
        Some(BlockQuoteKind::Warning) => alert(0xd2, 0x99, 0x22, "⚠ Warning"),
        Some(BlockQuoteKind::Caution) => alert(0xf8, 0x51, 0x49, "✖ Caution"),
    }
}

/// `text` in raised chars (`x^2^`, footnote numbers), if Unicode has all of them.
fn superscript(text: &str) -> Option<String> {
    text.chars()
        .map(|c| match c {
            '0' => Some('⁰'),
            '1' => Some('¹'),
            '2' => Some('²'),
            '3' => Some('³'),
            '4' => Some('⁴'),
            '5' => Some('⁵'),
            '6' => Some('⁶'),
            '7' => Some('⁷'),
            '8' => Some('⁸'),
            '9' => Some('⁹'),
            '+' => Some('⁺'),
            '-' => Some('⁻'),
            '=' => Some('⁼'),
            '(' => Some('⁽'),
            ')' => Some('⁾'),
            'n' => Some('ⁿ'),
            'i' => Some('ⁱ'),
            _ => None,
        })
        .collect()
}

/// `text` in lowered chars (`H~2~O`), if Unicode has all of them.
fn subscript(text: &str) -> Option<String> {
    text.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x2080 + (c as u32 - '0' as u32)),
            '+' => Some('₊'),
            '-' => Some('₋'),
            '=' => Some('₌'),
            '(' => Some('₍'),
            ')' => Some('₎'),
            _ => None,
        })
        .collect()
}

/// The value of attribute `name` in an HTML tag's text: `href="x"` or `href='x'`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let at = lower.find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[at..];
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let value = &rest[1..];
    Some(decode_entities(&value[..value.find(quote)?]))
}

/// The few HTML entities raw HTML in Markdown uses.
fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// The columns of a table too wide for `room`: narrow columns keep their width, the others
/// share what is left equally, each at least 2 columns.
fn share_out(widths: &[usize], room: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..widths.len()).collect();
    order.sort_by_key(|&column| widths[column]);
    let mut shared = vec![0; widths.len()];
    let mut left = room;
    for (taken, &column) in order.iter().enumerate() {
        let share = left / (widths.len() - taken);
        // never below 2 columns, so a wide char (日) still fits
        shared[column] = widths[column].min(share.max(2));
        left = left.saturating_sub(shared[column]);
    }
    shared
}

/// `spans` cut into lines of at most `width` columns, wherever the width runs out; at least
/// one line, if empty.
fn cut(spans: &[Span<'static>], width: usize) -> Vec<Vec<Span<'static>>> {
    let mut lines = vec![Vec::new()];
    let mut used = 0;
    for span in spans {
        let mut text = String::new();
        for c in span.content.chars() {
            let c_width = c.to_string().width();
            if used + c_width > width && used > 0 {
                let line = lines.last_mut().expect("there is a line");
                line.push(Span::styled(std::mem::take(&mut text), span.style));
                lines.push(Vec::new());
                used = 0;
            }
            used += c_width;
            text.push(c);
        }
        lines
            .last_mut()
            .expect("there is a line")
            .push(Span::styled(text, span.style));
    }
    lines
}

/// Spans that are in no link.
fn plain(spans: Vec<Span<'static>>) -> Vec<Piece> {
    spans.into_iter().map(|span| (span, None)).collect()
}

/// The columns `pieces` take.
fn width(pieces: &[Piece]) -> usize {
    pieces.iter().map(|(span, _)| span.width()).sum()
}

/// A heading's anchor as GitHub makes it: lower case, spaces as `-`, other punctuation gone.
fn anchor(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// `pieces` cut or padded to exactly `width` columns, placed as `alignment` says.
fn fit(pieces: &[Piece], width: usize, alignment: Alignment) -> Vec<Piece> {
    let mut fitted = Vec::new();
    let mut used = 0;
    for (span, link) in pieces {
        let mut text = String::new();
        for c in span.content.chars() {
            let c_width = c.to_string().width();
            if used + c_width > width {
                break;
            }
            used += c_width;
            text.push(c);
        }
        fitted.push((Span::styled(text, span.style), link.clone()));
    }
    let room = width - used;
    let before = match alignment {
        Alignment::Right => room,
        Alignment::Center => room / 2,
        Alignment::None | Alignment::Left => 0,
    };
    fitted.insert(0, (Span::raw(" ".repeat(before)), None));
    fitted.push((Span::raw(" ".repeat(room - before)), None));
    fitted
}

/// `pieces` broken into lines of at most `width` columns, between words where it can; a
/// `"\n"` piece breaks the line.
fn wrap(pieces: &[Piece], width: usize) -> Vec<Vec<Piece>> {
    let mut lines = vec![Vec::new()];
    let mut used = 0;
    for (span, link) in pieces {
        if span.content == "\n" {
            lines.push(Vec::new());
            used = 0;
            continue;
        }
        for word in span.content.split_inclusive(' ') {
            let word_width = word.trim_end().width();
            if used > 0 && used + word_width > width {
                lines.push(Vec::new());
                used = 0;
            }
            // a word longer than the line is cut where the line ends
            let mut rest = word;
            while used + rest.trim_end().width() > width && rest.chars().count() > 1 {
                let split = split_at_width(rest, width - used);
                let line = lines.last_mut().expect("there is a line");
                line.push((
                    Span::styled(rest[..split].to_string(), span.style),
                    link.clone(),
                ));
                lines.push(Vec::new());
                used = 0;
                rest = &rest[split..];
            }
            let line = lines.last_mut().expect("there is a line");
            line.push((Span::styled(rest.to_string(), span.style), link.clone()));
            used += rest.width();
        }
    }
    lines
}

/// The byte index after the chars of `text` that fit in `width` columns (at least one).
fn split_at_width(text: &str, width: usize) -> usize {
    let mut used = 0;
    for (index, c) in text.char_indices() {
        used += c.to_string().width();
        if used > width && index > 0 {
            return index;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str, width: usize) -> Vec<Line<'static>> {
        render(text, width).lines
    }

    fn rendered(text: &str, width: usize) -> Vec<String> {
        all(text, width)
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect()
    }

    #[test]
    fn a_file_read_again_from_disk_shows_its_new_text() {
        let dir = std::env::temp_dir().join(format!("yked-md-reload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notes.md");
        let text = |page: &Page| {
            page.lines
                .iter()
                .map(Line::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        };
        std::fs::write(&path, "first\n").unwrap();
        let before = page(&Buffer::open(&path).unwrap(), 40);
        std::fs::write(&path, "second\n").unwrap();
        let after = page(&Buffer::open(&path).unwrap(), 40);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(text(&before).contains("first"));
        assert!(text(&after).contains("second"), "got {:?}", text(&after));
    }

    #[test]
    fn headings_paragraphs_and_emphasis() {
        let lines = rendered(
            "# Title\n\nSome **bold** and `code`.\n\n## Part\n\ntext\n",
            40,
        );
        assert_eq!(
            lines,
            [
                "Title",
                "═════",
                "",
                "Some bold and code.",
                "",
                "Part",
                "────",
                "",
                "text"
            ]
        );
        let line = &all("Some **bold** and `code`.", 40)[0];
        let bold = line
            .spans
            .iter()
            .find(|span| span.content == "bold")
            .unwrap();
        assert!(bold.style.add_modifier.contains(Modifier::BOLD));
        let code = line
            .spans
            .iter()
            .find(|span| span.content == "code")
            .unwrap();
        assert_eq!(code.style.bg, CODE_STYLE.bg);
    }

    #[test]
    fn paragraphs_wrap_between_words() {
        let lines = rendered("one two three four five\n", 10);
        assert_eq!(lines, ["one two", "three four", "five"]);
        assert_eq!(rendered("abcdefghij\n", 4), ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn lists_nest_number_and_tick() {
        let text = "- a\n- b\n  - inner\n\n1. one\n2. two\n\n- [x] done\n- [ ] to do\n";
        assert_eq!(
            rendered(text, 40),
            [
                "• a",
                "• b",
                "  • inner",
                "",
                "1. one",
                "2. two",
                "",
                "☑ done",
                "☐ to do"
            ]
        );
        assert_eq!(
            rendered("- one two three\n", 9),
            ["• one two", "  three"],
            "a wrapped item lines up after its marker"
        );
    }

    #[test]
    fn quotes_rules_images_and_links() {
        assert_eq!(rendered("> quoted\n", 20), ["│ quoted"]);
        assert_eq!(rendered("---\n", 5), ["─────"]);
        assert_eq!(rendered("![logo](x.png)\n", 30), ["[image: logo]"]);
        let line = &all("[site](https://x.dev)", 30)[0];
        assert_eq!(line.spans.last().unwrap().style, LINK_STYLE);
        assert_eq!(
            rendered("---\ntitle: x\n---\n\nbody\n", 30),
            ["body"],
            "front matter"
        );
    }

    #[test]
    fn code_blocks_are_coloured_in_their_language() {
        let text = "intro\n\n```rust\nfn main() {}\nlet x = 1;\n```\n";
        let lines = all(text, 30);
        let text_of = |line: &Line| line.to_string().trim_end().to_string();
        // the language at the right of the first line; the block as wide as the room
        assert_eq!(text_of(&lines[2]), " fn main() {}            rust");
        assert_eq!(text_of(&lines[3]), " let x = 1;");
        assert_eq!(lines[3].width(), 30);
        assert_eq!(lines[2].spans[0].style.bg, CODE_BLOCK_STYLE.bg);
        #[cfg(feature = "lang-rust")]
        assert!(
            lines[2].spans.iter().any(|span| span.content == "fn"
                && span.style.fg == crate::ui::theme::style_for("keyword").fg),
            "coloured as Rust"
        );
        // a line too long goes on below, after ↪
        let lines = all("```\nabcdefghij\n```\n", 6);
        assert_eq!(text_of(&lines[0]), " abcde");
        assert_eq!(text_of(&lines[1]), "↪fghij");
    }

    #[test]
    fn links_anchors_and_source_lines_are_recorded() {
        let text = "# Get Started!\n\nsee [the long guide](guide.md) or\n[site](https://x.dev)\n\n```\ncode\nmore\n```\n";
        let page = render(text, 12);
        let lines: Vec<String> = page
            .lines
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect();
        assert_eq!(
            lines,
            [
                "Get Started!",
                "════════════",
                "",
                "see the long",
                "guide or",
                "site",
                "",
                " code",
                " more"
            ]
        );
        // a link wrapped over two lines is two pieces, each where it was drawn
        let link = |line, cols: std::ops::Range<usize>, target: &str| PageLink {
            line,
            cols,
            target: target.to_string(),
        };
        assert_eq!(
            page.links,
            [
                link(3, 4..13, "guide.md"),
                link(4, 0..5, "guide.md"),
                link(5, 0..4, "https://x.dev")
            ]
        );
        assert_eq!(page.anchors, [("get-started".to_string(), 0)]);
        // the heading, the paragraph (from its first line), then each line of code
        assert_eq!(page.sources, [0, 0, 0, 2, 2, 2, 2, 6, 7]);
    }

    #[test]
    fn quotes_keep_their_bars_and_alerts_have_a_title() {
        assert_eq!(
            rendered("> a\n> > b\n>\n> c\n\nafter\n", 20),
            ["│ a", "│", "│ │ b", "│", "│ c", "", "after"]
        );
        let lines = all("> [!WARNING]\n> Careful\n", 20);
        assert_eq!(lines[0].to_string(), "│ ⚠ Warning");
        assert_eq!(lines[1].to_string(), "│ Careful");
        let yellow = Some(Color::Rgb(0xd2, 0x99, 0x22));
        assert_eq!(
            (lines[0].spans[0].style.fg, lines[1].spans[0].style.fg),
            (yellow, yellow)
        );
    }

    #[test]
    fn footnotes_definitions_and_raised_or_lowered_text() {
        let page = render("Said[^note].\n\n[^note]: Where.\n", 30);
        let lines: Vec<String> = page.lines.iter().map(Line::to_string).collect();
        assert_eq!(lines, ["Said¹.", "", "¹ Where."]);
        assert_eq!(page.links[0].target, "#^note", "the mark goes to its note");
        assert_eq!(page.anchors, [("^note".to_string(), 2)]);

        assert_eq!(
            rendered("Term\n: what it means\n", 30),
            ["Term", "  → what it means"]
        );
        assert_eq!(
            rendered("a ^2^ b ~2~ c ^up^\n", 30),
            ["a ² b ₂ c ^up"],
            "chars Unicode has no small form for keep a mark"
        );
    }

    #[test]
    fn common_html_tags_are_shown_as_a_browser_would() {
        let text = "<details><summary>More <b>here</b></summary>\ninside &amp; out<br>next\n</details>\n\nPress <kbd>Esc</kbd>, see <a href=\"https://x.dev\">site</a> <img alt=\"logo\"><!-- hidden -->\n";
        let page = render(text, 40);
        let lines: Vec<String> = page
            .lines
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect();
        assert_eq!(
            lines,
            [
                "▸ More here",
                "inside & out",
                "next",
                "",
                "Press Esc, see site [image: logo]"
            ]
        );
        assert_eq!(page.links[0].target, "https://x.dev");
        let bold = |line: &Line, text: &str| {
            let span = line.spans.iter().find(|span| span.content == text).unwrap();
            span.style.add_modifier.contains(Modifier::BOLD)
        };
        assert!(bold(&page.lines[0], "here"));
        assert!(
            !bold(&page.lines[4], "Press "),
            "a tag left open ends with its block"
        );
    }

    #[test]
    fn web_addresses_in_text_are_links() {
        let page = render("See https://x.dev/a, or not.\n", 40);
        assert_eq!(
            page.links[0].target, "https://x.dev/a",
            "the comma ends the sentence"
        );
        assert_eq!(page.links[0].cols, 4..19);
    }

    #[test]
    fn headings_step_down_and_loose_lists_are_spaced() {
        let lines = all("### three\n#### four\n###### six\n", 20);
        let colour = |line: &Line| line.spans[0].style.fg;
        assert_eq!(colour(&lines[0]), HEADING_STYLE.fg);
        assert_eq!(colour(&lines[2]), HEADING_4_STYLE.fg);
        assert_eq!(colour(&lines[4]), HEADING_6_STYLE.fg);
        assert_eq!(
            rendered("- one\n\n  more\n- two\n", 20),
            ["• one", "", "  more", "", "• two"]
        );
        assert_eq!(
            rendered("- one\n- two\n", 20),
            ["• one", "• two"],
            "a tight list"
        );
    }

    #[test]
    fn tables_line_up_their_columns() {
        let text = "| Name | Size |\n|---|---|\n| yked | 9 MB |\n| a | 1 |\n";
        assert_eq!(
            rendered(text, 40),
            ["Name │ Size", "─────┼─────", "yked │ 9 MB", "a    │ 1"]
        );
        // :-: centres a column, --: puts it on the right
        let text =
            "| Left | Mid | Right |\n|:--|:-:|--:|\n| a | b | c |\n| long | wide | 12345 |\n";
        assert_eq!(
            rendered(text, 40),
            [
                "Left │ Mid  │ Right",
                "─────┼──────┼──────",
                "a    │  b   │     c",
                "long │ wide │ 12345"
            ]
        );
        // squeezed hard, a column still has room for one wide char
        let text = "| 日本 | x |\n|---|---|\n";
        let lines = rendered(text, 4);
        assert!(lines[0].contains('日'), "{lines:?}");
        // too wide: narrow columns keep their width, the others wrap in what is left
        let text = "| id | text |\n|---|---|\n| 1 | one two three four |\n";
        assert_eq!(
            rendered(text, 15),
            [
                "id │ text",
                "───┼───────────",
                "1  │ one two",
                "   │ three four"
            ]
        );
    }
}
