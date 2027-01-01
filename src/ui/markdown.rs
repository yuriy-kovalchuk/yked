//! The Markdown preview, shown beside the text: headings,
//! lists, quotes, tables and code blocks drawn in terminal text, wrapped to the width.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use regex::Regex;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::diff::code_line;
use super::{diagram, theme};
use crate::editor::{CodeBlock, PageImage, PageLink};
use crate::graphics::Picture;
use crate::graphics::payload::Stamp;
use crate::syntax;
use crate::text::Buffer;

fn main_heading_style() -> Style {
    Style::new()
        .fg(theme::active().keyword)
        .add_modifier(Modifier::BOLD)
}
/// Headings 4 to 6 step down from the others: lighter, then plain, then grey.
fn heading_4_style() -> Style {
    Style::new()
        .fg(theme::active().tag)
        .add_modifier(Modifier::BOLD)
}
const HEADING_5_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
fn heading_6_style() -> Style {
    Style::new()
        .fg(theme::active().muted)
        .add_modifier(Modifier::BOLD)
}
fn quiet_style() -> Style {
    Style::new().fg(theme::active().muted)
}
fn link_style() -> Style {
    Style::new()
        .fg(theme::active().link)
        .add_modifier(Modifier::UNDERLINED)
}
fn code_style() -> Style {
    Style::new().bg(theme::active().background)
}
fn code_block_style() -> Style {
    Style::new().bg(theme::active().code_block_background)
}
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
    /// Tells it from every other page.
    pub id: u64,
    pub lines: Vec<Line<'static>>,
    /// For each line, the line of the Markdown text it comes from.
    pub sources: Vec<usize>,
    pub links: Vec<PageLink>,
    pub code_blocks: Vec<CodeBlock>,
    /// Each heading's anchor, as links name it (`#getting-started`), and its line.
    pub anchors: Vec<(String, usize)>,
    /// The images the terminal can show, where on the page they go and how big in cells.
    pub images: Vec<PageImage>,
    /// The files it asks for as images: when one changes, the page is laid out again.
    files: Vec<ImageFile>,
}

/// A file as it was when a page was laid out; no stamp when it was not there.
#[derive(PartialEq)]
struct ImageFile {
    path: PathBuf,
    stamp: Option<Stamp>,
}

impl ImageFile {
    fn at(path: PathBuf) -> Self {
        let stamp = Picture::File(path.clone()).stamp();
        Self { path, stamp }
    }

    fn is_as_it_was(&self) -> bool {
        Picture::File(self.path.clone()).stamp() == self.stamp
    }
}

/// The most rows an image takes, and all images of a page: what is taller stays text. A file
/// can claim any height.
const MAX_IMAGE_ROWS: usize = 2000;
const MAX_ROWS_OF_ALL: usize = 50_000;

/// The char that stands for an image's cells in the text being laid out.
const IMAGE: char = '\u{fffc}';

/// A rendered page, shared between drawing and the cache.
type Page = Rc<Rendered>;

/// Text on its way to the page, with the target of the link it is in, if any.
type Piece = (Span<'static>, Option<Rc<str>>);

thread_local! {
    /// Each previewed file's page as last rendered, with the buffer revision and width it was
    /// rendered for: a long file takes a while, and the page only changes with those (and the
    /// theme).
    static PAGES: RefCell<PageCache> = RefCell::default();
}

/// More rendered pages than this are not kept: opening more files evicts the least recently
/// used one, so the cache cannot grow through a whole session.
const MAX_CACHED_PAGES: usize = 8;

/// A longer text is not laid out: every edit lays the whole page out again, which takes about
/// a second for this much and the memory of many times the text.
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Default)]
struct PageCache {
    /// By file and width: two windows can show one file.
    pages: HashMap<(PathBuf, usize), PageEntry>,
    stamp: u64,
}

struct PageEntry {
    revision: usize,
    /// The theme its colours are from.
    theme: &'static str,
    /// The cell size its images were measured in.
    cell: (u32, u32),
    /// When it was last drawn; the lowest is evicted when the cache is full.
    stamp: u64,
    page: Page,
}

/// `buffer`'s page at `width` columns, rendered again only when the text, width, theme or cell
/// size changed; images the terminal can show, confined to the project at `root`.
pub fn page(buffer: &Buffer, width: usize, root: Option<&Path>) -> Page {
    page_with(buffer, width, root, crate::graphics::enabled())
}

/// The same, showing `images` or not.
fn page_with(buffer: &Buffer, width: usize, root: Option<&Path>, images: bool) -> Page {
    let path = buffer.path().map(Path::to_path_buf).unwrap_or_default();
    let revision = buffer.revision();
    let cell = crate::graphics::cell_size::get();
    let theme = theme::active().name;
    let key = (path, width);
    PAGES.with_borrow_mut(|cache| {
        if let Some(entry) = cache.pages.get_mut(&key)
            && entry.revision == revision
            && entry.theme == theme
            && entry.cell == cell
            && entry.page.files.iter().all(ImageFile::is_as_it_was)
        {
            cache.stamp += 1;
            entry.stamp = cache.stamp;
            return Rc::clone(&entry.page);
        }
        let base = buffer.path().map(crate::graphics::folder_of);
        cache.stamp += 1;
        let id = cache.stamp;
        let rendered = if buffer.len_bytes() > MAX_PAGE_BYTES {
            too_large(buffer.len_bytes())
        } else {
            render_with(root, base, images, &buffer.text(), width)
        };
        let page = Rc::new(Rendered { id, ..rendered });
        cache.stamp += 1;
        cache.pages.insert(
            key,
            PageEntry {
                revision,
                theme,
                cell,
                stamp: cache.stamp,
                page: Rc::clone(&page),
            },
        );
        if cache.pages.len() > MAX_CACHED_PAGES
            && let Some(oldest) = cache
                .pages
                .iter()
                .min_by_key(|(_, entry)| entry.stamp)
                .map(|(key, _)| key.clone())
        {
            cache.pages.remove(&oldest);
        }
        page
    })
}

/// What stands in for the page of a text of `bytes` bytes, which is too long to lay out.
fn too_large(bytes: usize) -> Rendered {
    const MB: f64 = 1024.0 * 1024.0;
    let size = format!("{:.1} MB", bytes as f64 / MB);
    let limit = MAX_PAGE_BYTES as f64 / MB;
    let lines = [
        format!("Too large to preview: {size} (more than {limit} MB)."),
        "Tab shows the text.".to_string(),
    ];
    Rendered {
        lines: lines.map(|line| Line::styled(line, quiet_style())).into(),
        sources: vec![0; 2],
        ..Rendered::default()
    }
}

/// `text` rendered to `width` columns, without images; for tests.
#[cfg(test)]
pub fn render(text: &str, width: usize) -> Rendered {
    render_with(None, None, false, text, width)
}

/// `text` rendered for a file at `base`, showing images the terminal can, confined to the
/// project at `root`.
fn render_with(
    root: Option<&Path>,
    base: Option<&Path>,
    images: bool,
    text: &str,
    width: usize,
) -> Rendered {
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
        root,
        base,
        images,
        ..Renderer::default()
    };
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let events = Parser::new_ext(text, options).into_offset_iter().collect();
    for (event, range) in plain_definitions(text, events) {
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

/// The parser takes any line starting with `:` under a paragraph for a definition, so in a
/// vim editor's notes `:qa` on a line of its own became one. A definition starts with `:`
/// and a space (as in Pandoc); a list with any other is put back as the paragraphs a browser,
/// which knows no definition lists, shows: a definition right under its line joins it, one
/// after a blank line is a paragraph of its own, both with their `:` again.
fn plain_definitions<'a>(
    text: &str,
    events: Vec<(Event<'a>, Range<usize>)>,
) -> Vec<(Event<'a>, Range<usize>)> {
    let is_definition = |range: &Range<usize>| {
        let source = text[range.clone()].trim_start();
        source.starts_with(": ") || source.starts_with(":\t")
    };
    let mut out = Vec::with_capacity(events.len());
    let mut events = events.into_iter().peekable();
    while let Some((event, range)) = events.next() {
        if !matches!(event, Event::Start(Tag::DefinitionList)) {
            out.push((event, range));
            continue;
        }
        let mut list = vec![(event, range)];
        let mut depth = 1;
        while depth > 0
            && let Some((event, range)) = events.next()
        {
            match event {
                Event::Start(Tag::DefinitionList) => depth += 1,
                Event::End(TagEnd::DefinitionList) => depth -= 1,
                _ => {}
            }
            list.push((event, range));
        }
        let whole = list[0].1.clone();
        let keeps = list.iter().all(|(event, range)| {
            !matches!(event, Event::Start(Tag::DefinitionListDefinition)) || is_definition(range)
        });
        if keeps {
            out.extend(list);
            continue;
        }
        // the list's own tags go; its terms and definitions become paragraphs
        let mut open = false;
        let mut list = list.into_iter().peekable();
        while let Some((event, range)) = list.next() {
            let at = range.clone();
            match event {
                Event::Start(Tag::DefinitionList) | Event::End(TagEnd::DefinitionList) => {}
                Event::Start(Tag::DefinitionListTitle) => {
                    if open {
                        out.push((Event::End(TagEnd::Paragraph), at.clone()));
                    }
                    out.push((Event::Start(Tag::Paragraph), at));
                    open = true;
                }
                Event::End(TagEnd::DefinitionListTitle | TagEnd::DefinitionListDefinition) => {}
                Event::Start(Tag::DefinitionListDefinition) => {
                    let colon = Event::Text(":".into());
                    if matches!(list.peek(), Some((Event::Start(Tag::Paragraph), _))) {
                        // after a blank line: its own paragraph, the colon first in it
                        if open {
                            out.push((Event::End(TagEnd::Paragraph), at.clone()));
                            open = false;
                        }
                        out.extend(list.next());
                        out.push((colon, at));
                    } else {
                        // right under a line: the same paragraph, on the next line
                        if open {
                            out.push((Event::SoftBreak, at.clone()));
                        } else {
                            out.push((Event::Start(Tag::Paragraph), at.clone()));
                            open = true;
                        }
                        out.push((colon, at));
                    }
                }
                event => out.push((event, range)),
            }
        }
        if open {
            out.push((Event::End(TagEnd::Paragraph), whole));
        }
    }
    out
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
struct Renderer<'a> {
    width: usize,
    /// The project images are confined to; `None` shows no images.
    root: Option<&'a Path>,
    /// The Markdown file's folder, which relative image paths start from.
    base: Option<&'a Path>,
    /// Whether the terminal can show images.
    images: bool,
    /// The image whose alt text is being skipped, because a slot was reserved for it.
    skip_image: bool,
    /// The images in `inline`, in order, waiting for their place on the page.
    flowing: Vec<PageImage>,
    page: Rendered,
    /// The line of the text the event being read starts on.
    source: usize,
    /// The line of the text the lines being put out come from.
    block_source: usize,
    /// The target of the link being read.
    link: Option<Rc<str>>,
    /// The rows of all images so far.
    image_rows: usize,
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

impl Renderer<'_> {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) if self.is_metadata || self.skip_image => drop(text),
            Event::Text(text) => match &mut self.code {
                Some((_, code)) => code.push_str(&text),
                None => self.text(&text),
            },
            Event::Code(code) => self.push(code.to_string(), code_style()),
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                self.push(math.to_string(), code_style())
            }
            Event::Html(html) | Event::InlineHtml(html) => self.html(&html),
            Event::FootnoteReference(name) => {
                let number = self.footnote(&name);
                let mark = superscript(&number.to_string()).unwrap_or_default();
                self.link = Some(format!("#^{}", name.to_lowercase()).into());
                self.push(mark, link_style());
                self.link = None;
            }
            Event::SoftBreak => self.push(" ".to_string(), Style::new()),
            Event::HardBreak => self.inline.push((Span::raw("\n"), None)),
            Event::Rule => {
                self.flush();
                self.block_source = self.source;
                let rule = "─".repeat(self.room());
                self.emit(plain(vec![Span::styled(rule, quiet_style())]));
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
        if let Tag::Image { dest_url, .. } = &tag
            && let Some(slot) = self.image_slot(dest_url, None, None)
        {
            // the terminal draws the image in its cells; its alt text is not shown
            self.push_image(slot);
            self.skip_image = true;
            return;
        }
        let style = match &tag {
            Tag::Emphasis => Some(Style::new().add_modifier(Modifier::ITALIC)),
            Tag::Strong => Some(Style::new().add_modifier(Modifier::BOLD)),
            Tag::Strikethrough => Some(Style::new().add_modifier(Modifier::CROSSED_OUT)),
            Tag::Link { .. } => Some(link_style()),
            Tag::Image { .. } => Some(quiet_style()),
            Tag::Heading { level, .. } => Some(heading_style(*level)),
            Tag::DefinitionListTitle => Some(Style::new().add_modifier(Modifier::BOLD)),
            Tag::Superscript | Tag::Subscript => {
                self.script = Some(matches!(tag, Tag::Superscript));
                return;
            }
            _ => None,
        };
        if let Tag::Link { dest_url, .. } = &tag {
            self.link = Some(dest_url.to_string().into());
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
                if self.skip_image {
                    self.skip_image = false;
                } else {
                    self.push("]".to_string(), Style::new());
                    self.styles.pop();
                }
            }
            TagEnd::Heading(level) => {
                self.styles.pop();
                let title: String = self
                    .inline
                    .iter()
                    .map(|(span, _)| span.content.as_ref())
                    .collect();
                let title = title.replace(IMAGE, "");
                self.page
                    .anchors
                    .push((anchor(title.trim()), self.page.lines.len()));
                let lines = self.wrap_inline();
                let underline = match level {
                    HeadingLevel::H1 => Some("═"),
                    HeadingLevel::H2 => Some("─"),
                    _ => None,
                };
                let longest = lines.iter().map(|line| width(line)).max().unwrap_or(0);
                for line in lines {
                    self.emit_flow(line);
                }
                if let Some(underline) = underline {
                    let rule = underline.repeat(longest.saturating_sub(self.indent_width()));
                    self.emit(plain(vec![Span::styled(rule, main_heading_style())]));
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
    fn push(&mut self, mut text: String, style: Style) {
        // the char marks an image's cells: in the text it would be taken for one
        if text.contains(IMAGE) {
            text = text.replace(IMAGE, "");
        }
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
            self.link = Some(found.as_str().into());
            self.push(found.as_str().to_string(), link_style());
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
            "code" | "kbd" | "tt" => Some(code_style()),
            "a" => Some(link_style()),
            "summary" => Some(Style::new().add_modifier(Modifier::BOLD)),
            _ => None,
        };
        match (name.as_str(), is_closing, style) {
            ("br", ..) => self.html_break(),
            ("img", false, _) => {
                let slot = attribute(tag, "src").and_then(|src| {
                    let size = |name| attribute(tag, name);
                    self.image_slot(&src, size("width"), size("height"))
                });
                match slot {
                    Some(slot) => self.push_image(slot),
                    None => {
                        let alt = attribute(tag, "alt").unwrap_or_default();
                        self.push(format!("[image: {alt}]"), quiet_style());
                    }
                }
            }
            ("summary", false, Some(style)) => {
                self.html_break();
                self.push("▸ ".to_string(), quiet_style());
                self.open_html(&name, style);
            }
            ("summary", true, _) => {
                self.close_html_tag(&name);
                self.html_break();
            }
            ("a", false, Some(style)) => {
                self.link = attribute(tag, "href").map(Rc::from);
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
            self.emit_flow(line);
        }
    }

    /// The image as a slot on the page, when the terminal can show it: its file inside the
    /// project and its size in cells, at its own size or the one HTML's `width` and `height`
    /// give, as a browser shows it. `None` keeps the `[image: alt]` text.
    fn image_slot(
        &mut self,
        src: &str,
        width: Option<String>,
        height: Option<String>,
    ) -> Option<PageImage> {
        // a table's cells are laid out as text
        if !self.images || self.table.is_some() {
            return None;
        }
        let src = src.trim().trim_start_matches('<').trim_end_matches('>');
        if src.is_empty() || src.contains("://") {
            // remote images are not fetched
            return None;
        }
        let path = self.base?.join(src);
        let file = ImageFile::at(path.clone());
        if !self.page.files.contains(&file) {
            self.page.files.push(file);
        }
        let full = path.canonicalize().ok()?;
        // like preview links: only the project's files are shown; alone, a file shows only
        // images from its own folder
        let root = self.root.or(self.base)?.canonicalize().ok()?;
        if !full.starts_with(root) {
            return None;
        }
        let payload = crate::graphics::payload::info(&full)?;
        let room_px = self.room() as u64 * u64::from(crate::graphics::cell_size::get().0);
        let (natural_w, natural_h) = (u64::from(payload.width), u64::from(payload.height));
        // a side the HTML leaves out keeps the image's proportions
        let (shown_w, shown_h) = match (
            width.and_then(|value| html_pixels(&value, room_px)),
            height.and_then(|value| html_pixels(&value, 0)),
        ) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, natural_h.saturating_mul(w) / natural_w),
            (None, Some(h)) => (natural_w.saturating_mul(h) / natural_h, h),
            // an SVG with a shape but no size fills the room, as a browser shows it
            (None, None) if !payload.sized => (room_px, natural_h * room_px / natural_w),
            (None, None) => (natural_w, natural_h),
        };
        let (shown_w, shown_h) = (
            u32::try_from(shown_w).ok()?.max(1),
            u32::try_from(shown_h).ok()?.max(1),
        );
        // at its own size when it fits; scaled by the HTML or to the room, over whole cells
        let (width, height, natural) = if (shown_w, shown_h) == (payload.width, payload.height) {
            crate::graphics::fit(shown_w, shown_h, self.room(), None)
        } else {
            let (width, height) = crate::graphics::cells(shown_w, shown_h, self.room(), None);
            (width, height, false)
        };
        if height > MAX_IMAGE_ROWS || self.image_rows + height > MAX_ROWS_OF_ALL {
            return None;
        }
        self.image_rows += height;
        Some(PageImage {
            picture: full.into(),
            line: 0,
            col: 0,
            width,
            height,
            skip: 0..0,
            natural,
        })
    }

    /// An image into the text being read, as one unbreakable word as wide as the image, so
    /// it flows with the words around it as in a browser; `emit_flow` gives it its place.
    fn push_image(&mut self, image: PageImage) {
        if self.inline.is_empty() {
            self.block_source = self.source;
        }
        let cells = IMAGE.to_string().repeat(image.width);
        self.inline.push((Span::raw(cells), self.link.clone()));
        self.flowing.push(image);
    }

    /// One wrapped line out. A line with images is as tall as its tallest, as in a browser:
    /// the images stand on its last row, beside its text, and rows above it are left blank
    /// for them to cover.
    fn emit_flow(&mut self, pieces: Vec<Piece>) {
        let count = pieces
            .iter()
            .map(|(span, _)| span.content.matches(IMAGE).count())
            .sum::<usize>();
        if count == 0 {
            self.emit(pieces);
            return;
        }
        let mut images: Vec<PageImage> = Vec::new();
        let mut cells = count;
        while cells > 0 && !self.flowing.is_empty() {
            let image = self.flowing.remove(0);
            cells = cells.saturating_sub(image.width);
            images.push(image);
        }
        let has_text = pieces.iter().any(|(span, _)| {
            span.content
                .chars()
                .any(|c| c != IMAGE && !c.is_whitespace())
        });
        let tallest = images.iter().map(|image| image.height).max().unwrap_or(1);
        // the rows above the text; a list item's marker waits for the text's row
        let marker = self.marker.take();
        for _ in 1..tallest {
            self.emit(Vec::new());
        }
        self.marker = marker;
        let row = self.page.lines.len();
        self.emit(pieces);
        // the cursor passes over the rows without text
        let skip = row + 1 - tallest..if has_text { row } else { row + 1 };
        let mut images = images.into_iter();
        let mut left = 0;
        let mut col = 0;
        for span in &mut self.page.lines[row].spans {
            if !span.content.contains(IMAGE) {
                col += span.content.width();
                continue;
            }
            for c in span.content.chars() {
                if c == IMAGE {
                    if left == 0
                        && let Some(mut image) = images.next()
                    {
                        // standing on the text's row
                        image.line = row + 1 - image.height;
                        image.col = col;
                        image.skip = skip.clone();
                        left = image.width;
                        self.page.images.push(image);
                    }
                    left = left.saturating_sub(1);
                }
                col += c.width().unwrap_or(0);
            }
            // the image covers its cells: under it they are blank
            span.content = span.content.replace(IMAGE, " ").into();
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
                line.push(Span::styled(marker, quiet_style()));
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
        let mistake = match self.diagram(&language, &code) {
            Ok(drawing) => return self.push_diagram(drawing, code),
            Err(mistake) => mistake,
        };
        let highlights = syntax::highlight_code(&language, &code);
        let width = self.room().saturating_sub(1).max(1);
        let more = code_block_style().patch(quiet_style());
        let first = self.page.lines.len();
        let mut rows = Vec::new();
        for (index, text) in code.lines().enumerate() {
            let colours = highlights.get(index).map_or(&[][..], Vec::as_slice);
            // wide enough for every char (a tab is at most 8 columns); its padding goes
            let room = text.chars().count() * 8 + 1;
            let mut spans = code_line(text, colours, code_block_style(), &[], 0, room).spans;
            spans.pop();
            // nor the cell the line break is drawn as
            if let Some(last) = spans.last_mut() {
                last.content.to_mut().pop();
            }
            self.block_source = self.code_start + index;
            for (part, piece) in cut(&spans, width).into_iter().enumerate() {
                let lead = if part == 0 { " " } else { "↪" };
                let mut line = vec![Span::styled(lead, more)];
                let length: usize = piece.iter().map(|span| span.content.chars().count()).sum();
                // a char wider than the whole width leaves none
                let mut padding =
                    width.saturating_sub(piece.iter().map(Span::width).sum::<usize>());
                line.extend(piece);
                let label = (index == 0 && part == 0 && !language.is_empty())
                    .then(|| format!("{language} "))
                    .filter(|label| label.width() < padding);
                if let Some(label) = &label {
                    padding -= label.width();
                }
                line.push(Span::styled(" ".repeat(padding), code_block_style()));
                line.extend(label.map(|label| Span::styled(label, more)));
                let drawn: usize = line.iter().map(|span| span.content.chars().count()).sum();
                self.emit(plain(line));
                // the quote bars and the list's indent come before the block's own margin
                let row = self.page.lines.last().map_or(0, |line| {
                    line.spans
                        .iter()
                        .map(|span| span.content.chars().count())
                        .sum()
                });
                let start = row - drawn + 1;
                rows.push((index, start..start + length));
            }
        }
        self.page.code_blocks.push(CodeBlock { first, rows, code });
        if let Some(mistake) = mistake {
            let style = Style::new().fg(theme::active().error);
            self.push(format!("Not drawn: {mistake}"), style);
            self.flush();
        }
        self.blank();
    }

    /// A code block as the diagram it describes, where the terminal shows pictures. What is
    /// wrong with it comes back when it is one with a mistake.
    fn diagram(&self, language: &str, code: &str) -> Result<Picture, Option<String>> {
        if !self.images || language != "mermaid" {
            return Err(None);
        }
        let (cell_width, cell_height) = crate::graphics::cell_size::get();
        diagram::draw(code, self.room() as u32 * cell_width, cell_height)
    }

    /// A diagram in its block's place. The cursor goes over its rows, as through the code it
    /// was drawn from: a tall one scrolls by, and `y` copies the code.
    fn push_diagram(&mut self, picture: Picture, code: String) {
        let Some(info) = crate::graphics::payload::info(&picture) else {
            return;
        };
        let (width, height, natural) =
            crate::graphics::fit(info.width, info.height, self.room(), None);
        let first = self.page.lines.len();
        self.push_image(PageImage {
            picture,
            line: 0,
            col: 0,
            width,
            height,
            skip: 0..0,
            natural,
        });
        self.block_source = self.code_start;
        self.flush();
        if let Some(image) = self.page.images.last_mut() {
            image.skip = 0..0;
        }
        let (count, last) = (
            self.page.lines.len() - first,
            code.lines().count().max(1) - 1,
        );
        let line_of = |row| if row + 1 == count { last } else { 0 };
        let rows = (0..count).map(|row| (line_of(row), 0..0)).collect();
        self.page.code_blocks.push(CodeBlock { first, rows, code });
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
                        spans.push((Span::styled(COLUMN_GAP, quiet_style()), None));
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
                self.emit(plain(vec![Span::styled(rule.join("─┼─"), quiet_style())]));
            }
        }
        self.blank();
    }
}

/// How heading `level` looks: levels 1 to 3 in orange (1 and 2 underlined too), then
/// lighter, plain and grey.
fn heading_style(level: HeadingLevel) -> Style {
    match level {
        HeadingLevel::H1 | HeadingLevel::H2 | HeadingLevel::H3 => main_heading_style(),
        HeadingLevel::H4 => heading_4_style(),
        HeadingLevel::H5 => HEADING_5_STYLE,
        HeadingLevel::H6 => heading_6_style(),
    }
}

/// A quote's bar, and for a GitHub alert (`> [!NOTE]`) its colour and title line.
fn quote_look(kind: Option<BlockQuoteKind>) -> (Style, Option<&'static str>) {
    let alert = |r, g, b, title| (Style::new().fg(Color::Rgb(r, g, b)), Some(title));
    match kind {
        None => (quiet_style(), None),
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

/// The value of attribute `name` in an HTML tag's text: `href="x"`, `href='x'` or `href=x`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let is_space = |c: char| c.is_whitespace() || c == '/';
    // past the tag's own name
    let mut rest = &tag[tag.find(char::is_whitespace)?..];
    loop {
        rest = rest.trim_start_matches(is_space);
        let end = rest.find(|c: char| is_space(c) || matches!(c, '=' | '>'));
        let (own, after) = rest.split_at(end?);
        let Some(value) = after.trim_start().strip_prefix('=') else {
            if own.is_empty() {
                return None;
            }
            rest = after;
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (value, after) = match quote {
            Some(quote) => value[1..].split_once(quote)?,
            None => value.split_at(value.find(|c: char| c.is_whitespace() || c == '>')?),
        };
        if own.eq_ignore_ascii_case(name) {
            return Some(decode_entities(value));
        }
        rest = after;
    }
}

/// An HTML `width` or `height` in pixels: `300`, `300px`, or `50%` of `whole` pixels (a
/// height's percent is of nothing a page knows, so `whole` is 0 and it is left out).
fn html_pixels(value: &str, whole: u64) -> Option<u64> {
    let value = value.trim();
    let pixels = match value.strip_suffix('%') {
        Some(percent) => whole.saturating_mul(percent.trim().parse().ok()?) / 100,
        None => value.trim_end_matches("px").trim().parse().ok()?,
    };
    (pixels > 0).then_some(pixels)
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
    let mut before = None;
    for span in spans {
        let mut text = String::new();
        for c in span.content.chars() {
            // what it adds after the char before: an emoji's variation selector widens it
            let c_width = match before.replace(c) {
                Some(before) => String::from_iter([before, c])
                    .width()
                    .saturating_sub(before.to_string().width()),
                None => c.to_string().width(),
            };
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
        // an image is never cut: it goes to the next line whole
        if span.content.starts_with(IMAGE) {
            let image_width = span.content.width();
            if used > 0 && used + image_width > width {
                lines.push(Vec::new());
                used = 0;
            }
            lines
                .last_mut()
                .expect("there is a line")
                .push((span.clone(), link.clone()));
            used += image_width;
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
    use crate::graphics::payload::png_bytes;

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
    fn the_page_cache_stays_bounded() {
        let dir = crate::testing::TempDir::new("md-cache");
        let path = |n: usize| dir.join(format!("{n}.md"));
        for n in 0..(MAX_CACHED_PAGES + 2) {
            std::fs::write(path(n), format!("# page {n}\n")).unwrap();
        }
        for n in 0..(MAX_CACHED_PAGES + 2) {
            page(&Buffer::open(&path(n)).unwrap(), 40, None);
        }
        let cached = PAGES.with_borrow(|cache| cache.pages.keys().cloned().collect::<Vec<_>>());
        assert_eq!(cached.len(), MAX_CACHED_PAGES);
        // the least recently used pages went first, the newest stayed
        assert!(cached.contains(&(path(MAX_CACHED_PAGES + 1), 40)));
        assert!(!cached.contains(&(path(0), 40)));
    }

    #[test]
    fn an_image_the_terminal_can_show_reserves_its_room() {
        let dir = crate::testing::TempDir::new("md-image");
        std::fs::write(dir.join("logo.png"), png_bytes(80, 40)).unwrap();
        let page = render_with(Some(&dir), Some(&dir), true, "![logo](logo.png)\n", 40);
        assert_eq!(page.images.len(), 1);
        let slot = &page.images[0];
        let file = dir.join("logo.png").canonicalize().unwrap();
        assert_eq!(slot.picture, file.into());
        // 80×40 px at the default 9×18 cells: at its own size, in the 9×3 cells that hold it
        assert_eq!((slot.width, slot.height, slot.natural), (9, 3, true));
        assert_eq!(page.lines.len(), 3);
        assert_eq!(page.sources, [0, 0, 0]);
    }

    /// An image's line, column, width and height on the page.
    type Placed = (usize, usize, usize, usize);

    /// `text` rendered with the images in `dir`: where each image went, and the lines,
    /// their trailing blanks cut.
    fn flowed(dir: &Path, text: &str, width: usize) -> (Vec<Placed>, Vec<String>) {
        let page = render_with(Some(dir), Some(dir), true, text, width);
        let images = page
            .images
            .iter()
            .map(|image| (image.line, image.col, image.width, image.height))
            .collect();
        let lines = page
            .lines
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect();
        (images, lines)
    }

    /// A temp folder with `a.png` (72×36 px: 8×2 cells of 9×18) and `tall.png` (72×72 px:
    /// 8×4), sizes that fill their cells.
    fn image_folder(name: &str) -> crate::testing::TempDir {
        let dir = crate::testing::TempDir::new(name);
        std::fs::write(dir.join("a.png"), png_bytes(72, 36)).unwrap();
        std::fs::write(dir.join("tall.png"), png_bytes(72, 72)).unwrap();
        dir
    }

    #[test]
    fn images_flow_with_the_text_as_in_a_browser() {
        let dir = image_folder("md-image-flow");
        // the line break between two images is a space: side by side, on one row of text
        let (images, lines) = flowed(&dir, "![a](a.png)\n![b](a.png)\n", 40);
        assert_eq!(images, [(0, 0, 8, 2), (0, 9, 8, 2)]);
        assert_eq!(lines, ["", ""]);
        // text after an image goes beside it, on its last row
        let (images, lines) = flowed(&dir, "![a](a.png)\nbeside it\n", 40);
        assert_eq!(images, [(0, 0, 8, 2)]);
        assert_eq!(lines, ["", "         beside it"]);
        // and so does text before it
        let (images, lines) = flowed(&dir, "before ![a](a.png) after\n", 40);
        assert_eq!(images, [(0, 7, 8, 2)]);
        assert_eq!(lines, ["", "before          after"]);
        // a hard break puts what follows on the next line
        let (images, lines) = flowed(&dir, "![a](a.png)\\\nunder it\n", 40);
        assert_eq!(images, [(0, 0, 8, 2)]);
        assert_eq!(lines, ["", "", "under it"]);
    }

    #[test]
    fn images_side_by_side_stand_on_one_line() {
        let dir = image_folder("md-image-baseline");
        // the line is as tall as its tallest image; the shorter one stands on the same row
        let (images, lines) = flowed(&dir, "![t](tall.png) ![a](a.png) text\n", 40);
        assert_eq!(images, [(0, 0, 8, 4), (2, 9, 8, 2)]);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3], "                  text");
        let page = render_with(Some(&dir), Some(&dir), true, "![t](tall.png) text\n", 40);
        assert_eq!(
            page.images[0].skip,
            0..3,
            "the text's row is not passed over"
        );
        let page = render_with(Some(&dir), Some(&dir), true, "![t](tall.png)\n", 40);
        assert_eq!(page.images[0].skip, 0..4, "an image alone has no text row");
    }

    #[test]
    fn an_image_that_does_not_fit_goes_to_the_next_line_whole() {
        let dir = image_folder("md-image-wrap");
        let (images, lines) = flowed(&dir, "some words ![a](a.png)\n", 14);
        assert_eq!(images, [(1, 0, 8, 2)]);
        assert_eq!(lines, ["some words", "", ""]);
    }

    #[test]
    fn an_image_in_a_list_or_a_link_keeps_its_marker_and_its_target() {
        let dir = image_folder("md-image-item");
        let (images, lines) = flowed(&dir, "- ![a](a.png) item\n", 40);
        assert_eq!(images, [(0, 2, 8, 2)]);
        assert_eq!(lines, ["", "•          item"]);
        let page = render_with(
            Some(&dir),
            Some(&dir),
            true,
            "[![a](a.png)](https://x.dev)\n",
            40,
        );
        let link = &page.links[0];
        assert_eq!(
            (link.line, link.cols.clone()),
            (1, 0..8),
            "the image's cells follow it"
        );
    }

    #[test]
    fn an_html_image_is_shown_at_the_size_it_asks_for() {
        let dir = image_folder("md-image-html");
        // 40 px wide keeps the proportions: 40×20 px is 4×1 cells, 36×18 px
        let (images, _) = flowed(&dir, "<img src=\"a.png\" width=\"40\">\n", 40);
        assert_eq!(images, [(0, 0, 4, 1)]);
        // a percent is of the room: 50% of 40 cells is 180 px, 20 cells
        let (images, _) = flowed(&dir, "<img src=\"a.png\" width=\"50%\" alt=\"a\">\n", 40);
        assert_eq!(images[0].2, 20);
        // with nothing to show, its alt text
        let (images, lines) = flowed(&dir, "<img src=\"gone.png\" alt=\"logo\">\n", 40);
        assert!(images.is_empty());
        assert_eq!(lines, ["[image: logo]"]);
        assert_eq!(html_pixels("300px", 0), Some(300));
        assert_eq!(html_pixels("50%", 0), None);
    }

    #[test]
    fn a_heading_with_an_image_keeps_its_anchor() {
        let dir = image_folder("md-image-heading");
        let page = render_with(Some(&dir), Some(&dir), true, "# ![a](a.png) Project\n", 40);
        assert_eq!(page.images.len(), 1);
        assert_eq!(page.anchors[0].0, "project");
    }

    #[test]
    fn laying_out_a_page_encodes_none_of_its_images() {
        let dir = image_folder("md-image-lazy");
        let page = render_with(Some(&dir), Some(&dir), true, "![a](a.png)\n", 40);
        assert_eq!(page.images.len(), 1);
        // its size came from its first bytes; the image goes out only when it is shown
        assert!(!crate::graphics::payload::is_encoded(
            &page.images[0].picture
        ));
    }

    #[test]
    fn images_that_cannot_be_shown_stay_text() {
        let dir = crate::testing::TempDir::new("md-image-text");
        // the file is missing, it is remote, and it is outside the project
        for text in [
            "![logo](missing.png)\n",
            "![logo](https://example.com/a.png)\n",
            "![logo](/etc/hostname)\n",
        ] {
            let page = render_with(Some(&dir), Some(&dir), true, text, 40);
            assert!(page.images.is_empty(), "{text}");
            assert!(
                page.lines
                    .iter()
                    .any(|line| line.to_string().contains("[image: logo]"))
            );
        }
        // and without a terminal that can show images, every image is text
        let page = render_with(Some(&dir), Some(&dir), false, "![logo](missing.png)\n", 40);
        assert!(page.images.is_empty());
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_that_could_only_be_drawn_partly_stays_text() {
        let dir = crate::testing::TempDir::new("md-svg-part");
        // the drawing asks for a picture outside its folder, which yked will not read
        std::fs::write(
            dir.join("hole.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="36">
                    <image href="../secret.png" width="72" height="36"/></svg>"##,
        )
        .unwrap();
        // no cells are reserved for it, so the page has no blank where it should be
        let page = render_with(Some(&dir), Some(&dir), true, "![hole](hole.svg)\n", 40);
        assert!(page.images.is_empty(), "cells were reserved it cannot fill");
        assert!(
            page.lines
                .iter()
                .any(|line| line.to_string().contains("[image: hole]")),
            "the text is not there: {} lines",
            page.lines.len()
        );
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_with_a_shape_but_no_size_fills_the_width_as_in_a_browser() {
        let dir = crate::testing::TempDir::new("md-svg-fill");
        let shape = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"/>"#;
        std::fs::write(dir.join("shape.svg"), shape).unwrap();
        let sized = r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="24"/>"#;
        std::fs::write(dir.join("sized.svg"), sized).unwrap();
        let text = "![a](shape.svg)\n\n![b](sized.svg)\n";
        let page = render_with(Some(&dir), Some(&dir), true, text, 40);
        let widths: Vec<_> = page.images.iter().map(|image| image.width).collect();
        // the room is 40 columns; 48 px at 9 px a cell is 6
        assert_eq!(widths, [40, 6]);
    }

    #[test]
    fn a_file_read_again_from_disk_shows_its_new_text() {
        let dir = crate::testing::TempDir::new("md-reload");
        let path = dir.join("notes.md");
        let text = |page: &Page| {
            page.lines
                .iter()
                .map(Line::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        };
        std::fs::write(&path, "first\n").unwrap();
        let before = page(&Buffer::open(&path).unwrap(), 40, None);
        std::fs::write(&path, "second\n").unwrap();
        let after = page(&Buffer::open(&path).unwrap(), 40, None);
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
        assert_eq!(code.style.bg, code_style().bg);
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
        assert_eq!(line.spans.last().unwrap().style, link_style());
        assert_eq!(
            rendered("---\ntitle: x\n---\n\nbody\n", 30),
            ["body"],
            "front matter"
        );
    }

    /// `text` on a page where images show.
    #[cfg(feature = "mermaid")]
    fn with_images(text: &str) -> Rendered {
        render_with(None, None, true, text, 60)
    }

    #[test]
    #[cfg(feature = "mermaid")]
    fn a_mermaid_block_is_drawn_as_a_picture() {
        let text = "above\n\n```mermaid\ngraph TD\na --> b\n```\n\nbelow";
        let page = with_images(text);
        let [image] = &page.images[..] else {
            panic!("expected one picture, got {:?}", page.images)
        };
        assert!(matches!(&image.picture, Picture::Drawing(d) if d.svg.starts_with("<svg")));
        assert!(image.height > 3 && image.width <= 60);
        assert!(image.skip.is_empty(), "the cursor goes over it row by row");
        let lines: Vec<String> = page.lines.iter().map(Line::to_string).collect();
        assert_eq!(lines[0].trim(), "above");
        let under = &lines[image.line..image.line + image.height];
        assert!(under.iter().all(|line| line.trim().is_empty()), "{under:?}");
        assert_eq!(lines[image.line + image.height + 1].trim(), "below");
        // its rows copy the text it was drawn from
        let [block] = &page.code_blocks[..] else {
            panic!("expected one block")
        };
        assert_eq!((block.first, block.rows.len()), (image.line, image.height));
        assert_eq!(block.code, "graph TD\na --> b\n");
    }

    #[test]
    #[cfg(feature = "mermaid")]
    fn a_wide_diagram_shrinks_to_the_page() {
        let chain: Vec<String> = (0..40).map(|n| format!("node{n}")).collect();
        let text = format!("```mermaid\ngraph LR\n{}\n```", chain.join(" --> "));
        let page = with_images(&text);
        assert!(page.images[0].width <= 60);
    }

    #[test]
    #[cfg(feature = "mermaid")]
    fn a_diagram_that_is_not_drawn_stays_code() {
        let lines = |page: &Rendered| -> Vec<String> {
            page.lines
                .iter()
                .map(|line| line.to_string().trim().to_string())
                .collect()
        };
        // a mistake is named under the code
        let page = with_images("```mermaid\ngraph TD\na --> \n```");
        assert!(page.images.is_empty());
        let shown = lines(&page);
        assert!(shown[1].contains("a -->"), "{shown:?}");
        let mistake = "Not drawn: line 2: something is missing at the end of the line";
        // it wraps as other text does
        assert_eq!(shown[2..].join(" "), mistake);
        // a type yked does not know is no mistake
        let page = with_images("```mermaid\nnotadiagram\na\n```");
        assert!(page.images.is_empty());
        assert_eq!(lines(&page).len(), 2);
        // and without images the code is all there is
        let page = render("```mermaid\ngraph TD\na --> b\n```", 60);
        assert!(page.images.is_empty());
        assert!(lines(&page)[1].contains("a --> b"));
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
        assert_eq!(lines[2].spans[0].style.bg, code_block_style().bg);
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
            target: target.into(),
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
    fn a_colon_line_without_a_space_is_text_as_in_a_browser() {
        // a vim command on a line of its own defines nothing: only ": " starts a definition
        assert_eq!(rendered("Quit with\n\n:qa\n", 30), ["Quit with", "", ":qa"]);
        assert_eq!(
            rendered("![a](a.jpeg)\n\n:qa\n", 30),
            ["[image: a]", "", ":qa"]
        );
        // right under a line, it is part of that paragraph
        assert_eq!(rendered("term\n:qa\n:wq\n", 30), ["term :qa :wq"]);
        // what follows is untouched
        assert_eq!(rendered("a\n\n:qa\n\nb\n", 30), ["a", "", ":qa", "", "b"]);
        // and a real definition still is one
        assert_eq!(
            rendered("Term\n: what it means\n", 30),
            ["Term", "  → what it means"]
        );
    }

    #[test]
    fn footnotes_definitions_and_raised_or_lowered_text() {
        let page = render("Said[^note].\n\n[^note]: Where.\n", 30);
        let lines: Vec<String> = page.lines.iter().map(Line::to_string).collect();
        assert_eq!(lines, ["Said¹.", "", "¹ Where."]);
        assert_eq!(
            &*page.links[0].target, "#^note",
            "the mark goes to its note"
        );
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
        assert_eq!(&*page.links[0].target, "https://x.dev");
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
            &*page.links[0].target, "https://x.dev/a",
            "the comma ends the sentence"
        );
        assert_eq!(page.links[0].cols, 4..19);
    }

    #[test]
    fn headings_step_down_and_loose_lists_are_spaced() {
        let lines = all("### three\n#### four\n###### six\n", 20);
        let colour = |line: &Line| line.spans[0].style.fg;
        assert_eq!(colour(&lines[0]), main_heading_style().fg);
        assert_eq!(colour(&lines[2]), heading_4_style().fg);
        assert_eq!(colour(&lines[4]), heading_6_style().fg);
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

    #[test]
    fn another_theme_renders_the_page_again() {
        let dir = crate::testing::TempDir::new("markdown-theme");
        let path = dir.join("a.md");
        std::fs::write(&path, "# Title\n").unwrap();
        let buffer = Buffer::open(&path).unwrap();
        let before = page(&buffer, 40, None);
        assert!(Rc::ptr_eq(&before, &page(&buffer, 40, None)));
        theme::set(theme::named_or_default("nord"));
        assert!(!Rc::ptr_eq(&before, &page(&buffer, 40, None)));
    }

    #[test]
    fn a_long_code_line_with_an_emoji_wraps() {
        // the emoji is two columns wide, but its first char alone is one
        let text = format!("```\n\u{26a0}\u{fe0f} {}\n```\n", "x".repeat(60));
        for line in all(&text, 30) {
            assert!(line.width() <= 30, "{line}");
        }
        // a char wider than the whole page
        all("```\n\u{65e5}\u{65e5}\n```\n", 2);
    }

    #[test]
    fn attributes_are_read_whatever_is_before_them() {
        let page = render("<a title=\"İİİİİİİİ\" href=\"x\">link</a>", 40);
        assert_eq!(&*page.links[0].target, "x");
        let page = render("<img alt=\"İİ\" src=\"é.png\">", 40);
        assert_eq!(page.lines[0].to_string(), "[image: İİ]");
        for tag in [
            "<a data-href=\"no\" href=\"yes\">",
            "<a title=\"href='no'\" HREF = 'yes'>",
            "<a title='a > b' href=\"yes\"/>",
        ] {
            assert_eq!(attribute(tag, "href").as_deref(), Some("yes"), "{tag}");
        }
        assert_eq!(attribute("<a title=\"href\">", "href"), None);
    }

    #[test]
    fn an_image_of_millions_of_rows_is_not_laid_out() {
        let dir = image_folder("md-image-tall");
        for text in [
            "<img src=\"a.png\" width=\"1\" height=\"900000\">",
            "<img src=\"a.png\" height=\"18446744073709551615\" width=\"2\">",
            "<img src=\"a.png\" width=\"18446744073709551615%\">",
        ] {
            let (images, lines) = flowed(&dir, text, 40);
            assert!(images.is_empty() || lines.len() < 100, "{text}");
        }
        // nor many tall ones
        let many = "<img src=\"a.png\" width=\"1\" height=\"30000\">\n\n".repeat(200);
        let (_, lines) = flowed(&dir, &many, 40);
        assert!(lines.len() < 100_000, "{}", lines.len());
    }

    #[test]
    fn a_long_target_is_not_copied_for_each_word() {
        let text = format!("<a href=\"{}\">{}</a>", "x".repeat(100), "x ".repeat(500));
        let page = render(&text, 20);
        let first = &page.links[0].target;
        assert!(page.links.len() > 1);
        for link in &page.links {
            assert!(std::ptr::eq(first.as_ptr(), link.target.as_ptr()));
        }
    }

    #[test]
    fn a_page_is_laid_out_again_when_an_image_on_it_changes() {
        let dir = image_folder("md-image-changed");
        let file = dir.join("a.md");
        std::fs::write(&file, "![a](a.png)\n\n![b](b.png)\n").unwrap();
        let buffer = Buffer::open(&file).unwrap();
        let page = || page_with(&buffer, 40, Some(&dir), true);
        let before = page();
        assert!(Rc::ptr_eq(&before, &page()));
        std::fs::copy(dir.join("a.png"), dir.join("b.png")).unwrap();
        let after = page();
        assert_eq!((before.images.len(), after.images.len()), (1, 2));
    }

    #[test]
    fn two_widths_of_a_page_are_kept() {
        let buffer = Buffer::from_text("# two widths\n");
        let (wide, narrow) = (page(&buffer, 40, None), page(&buffer, 20, None));
        assert!(Rc::ptr_eq(&wide, &page(&buffer, 40, None)));
        assert!(Rc::ptr_eq(&narrow, &page(&buffer, 20, None)));
    }

    #[test]
    fn a_very_large_file_gets_a_message_instead_of_a_page() {
        let paragraph = "words that go on\n\n";
        let shown = |bytes: usize| {
            let text = paragraph.repeat(bytes / paragraph.len());
            let page = page_with(&Buffer::from_text(&text), 80, None, false);
            assert_eq!(page.lines.len(), page.sources.len());
            page.lines.iter().map(Line::to_string).collect::<Vec<_>>()
        };
        let lines = shown(MAX_PAGE_BYTES + 2 * paragraph.len());
        assert_eq!(lines.len(), 2, "no line of the text is laid out");
        assert!(lines[0].contains("Too large to preview"), "{lines:?}");
        assert!(lines[0].contains("2.0 MB"), "{lines:?}");
        // a file of an ordinary size is a page as ever
        assert_eq!(shown(10 * paragraph.len()).len(), 19);
    }
}
