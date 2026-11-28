//! The Markdown preview, shown beside the text: headings,
//! lists, quotes, tables and code blocks drawn in terminal text, wrapped to the width.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::diff::code_line;
use crate::syntax;
use crate::text::Buffer;

const HEADING_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xcc, 0x78, 0x32))
    .add_modifier(Modifier::BOLD);
const QUIET_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const LINK_STYLE: Style = Style::new()
    .fg(Color::Rgb(0x58, 0x9d, 0xf6))
    .add_modifier(Modifier::UNDERLINED);
const CODE_STYLE: Style = Style::new().bg(Color::Rgb(0x3c, 0x3f, 0x41));
const CODE_BLOCK_STYLE: Style = Style::new().bg(Color::Rgb(0x31, 0x33, 0x35));
const BULLET: &str = "• ";
const QUOTE_BAR: &str = "│ ";
const COLUMN_GAP: &str = " │ ";

/// A rendered page, shared between drawing and the cache.
type Page = Rc<Vec<Line<'static>>>;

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
pub fn render(text: &str, width: usize) -> Vec<Line<'static>> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut renderer = Renderer {
        width,
        ..Renderer::default()
    };
    for event in Parser::new_ext(text, options) {
        renderer.event(event);
    }
    renderer.flush();
    let mut lines = renderer.lines;
    if lines.last().is_some_and(|line| line.width() == 0) {
        lines.pop();
    }
    lines
}

/// A table being read: its rows of cells, the first row the header.
#[derive(Default)]
struct Table {
    rows: Vec<Vec<Vec<Span<'static>>>>,
}

#[derive(Default)]
struct Renderer {
    width: usize,
    lines: Vec<Line<'static>>,
    /// The block being read: its text, still to wrap.
    inline: Vec<Span<'static>>,
    /// Inline styles open (bold, a link ...), innermost last.
    styles: Vec<Style>,
    /// Open lists: the next number of an ordered one, None for bullets.
    lists: Vec<Option<u64>>,
    /// The width of each open list item's marker, which its other lines are indented by.
    items: Vec<usize>,
    /// The marker of an item whose first line isn't out yet.
    marker: Option<String>,
    quotes: usize,
    /// A code block being read: its language and text.
    code: Option<(String, String)>,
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
                None => self.push(text.to_string(), Style::new()),
            },
            Event::Code(code) => self.push(code.to_string(), CODE_STYLE),
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                self.push(math.to_string(), CODE_STYLE)
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                self.push(html.trim_end().to_string(), QUIET_STYLE)
            }
            Event::FootnoteReference(name) => self.push(format!("[^{name}]"), QUIET_STYLE),
            Event::SoftBreak => self.push(" ".to_string(), Style::new()),
            Event::HardBreak => self.inline.push(Span::raw("\n")),
            Event::Rule => {
                self.flush();
                let rule = "─".repeat(self.room());
                self.emit(vec![Span::styled(rule, QUIET_STYLE)]);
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
            Tag::Heading { .. } => Some(HEADING_STYLE),
            _ => None,
        };
        if let Some(style) = style {
            self.styles.push(style);
            if matches!(tag, Tag::Image { .. }) {
                self.push("[image: ".to_string(), Style::new());
            }
            if !matches!(tag, Tag::Heading { .. }) {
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
            Tag::BlockQuote(_) => self.quotes += 1,
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::Table(_) => self.table = Some(Table::default()),
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                }
            }
            Tag::MetadataBlock(_) => self.is_metadata = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                self.styles.pop();
            }
            TagEnd::Image => {
                self.push("]".to_string(), Style::new());
                self.styles.pop();
            }
            TagEnd::Heading(level) => {
                self.styles.pop();
                let lines = self.wrap_inline();
                let underline = match level {
                    HeadingLevel::H1 => Some("═"),
                    HeadingLevel::H2 => Some("─"),
                    _ => None,
                };
                let longest = lines.iter().map(Line::width).max().unwrap_or(0);
                for line in lines {
                    self.emit(line.spans);
                }
                if let Some(underline) = underline {
                    let rule = underline.repeat(longest.saturating_sub(self.indent_width()));
                    self.emit(vec![Span::styled(rule, HEADING_STYLE)]);
                }
                self.blank();
            }
            TagEnd::Paragraph => {
                self.flush();
                if self.items.is_empty() {
                    self.blank();
                }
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
                self.quotes -= 1;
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
        self.inline.push(Span::styled(text, style));
    }

    /// The block read so far, wrapped and put out.
    fn flush(&mut self) {
        if self.inline.is_empty() {
            return;
        }
        for line in self.wrap_inline() {
            self.emit(line.spans);
        }
    }

    fn wrap_inline(&mut self) -> Vec<Line<'static>> {
        let spans = std::mem::take(&mut self.inline);
        wrap(&spans, self.room())
    }

    /// One line out, after the quote bars and the list indent (or the item's marker).
    fn emit(&mut self, spans: Vec<Span<'static>>) {
        let indent = self.indent_width();
        let mut line = vec![Span::styled(QUOTE_BAR.repeat(self.quotes), QUIET_STYLE)];
        match self.marker.take() {
            Some(marker) => {
                line.push(Span::raw(" ".repeat(indent - marker.width())));
                line.push(Span::styled(marker, QUIET_STYLE));
            }
            None => line.push(Span::raw(" ".repeat(indent))),
        }
        line.retain(|span| !span.content.is_empty());
        line.extend(spans);
        self.lines.push(Line::from(line));
    }

    /// An empty line between blocks, never two in a row.
    fn blank(&mut self) {
        let is_after_blank = self.lines.last().is_none_or(|line| line.width() == 0);
        if !is_after_blank {
            self.lines.push(Line::default());
        }
    }

    fn indent_width(&self) -> usize {
        self.items.iter().sum()
    }

    /// The columns left for text after the quote bars and the list indent.
    fn room(&self) -> usize {
        let used = self.quotes * QUOTE_BAR.width() + self.indent_width();
        self.width.saturating_sub(used).max(1)
    }

    /// The code in its language's colours, on a darker background across the width.
    fn end_code_block(&mut self) {
        let Some((language, code)) = self.code.take() else {
            return;
        };
        let highlights = syntax::highlight_code(&language, &code);
        let width = self.room().saturating_sub(1);
        for (index, text) in code.lines().enumerate() {
            let colours = highlights.get(index).map_or(&[][..], Vec::as_slice);
            let line = code_line(text, colours, CODE_BLOCK_STYLE, &[], width);
            let mut spans = vec![Span::styled(" ", CODE_BLOCK_STYLE)];
            spans.extend(line.spans);
            self.emit(spans);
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
                let width = cell.iter().map(Span::width).sum();
                widths[column] = widths[column].max(width);
            }
        }
        let gaps = COLUMN_GAP.width() * columns.saturating_sub(1);
        let room = self.room().saturating_sub(gaps);
        if widths.iter().sum::<usize>() > room {
            let share = (room / columns.max(1)).max(1);
            widths
                .iter_mut()
                .for_each(|width| *width = (*width).min(share));
        }
        for (index, row) in table.rows.iter().enumerate() {
            let mut spans = Vec::new();
            for (column, width) in widths.iter().enumerate() {
                if column > 0 {
                    spans.push(Span::styled(COLUMN_GAP, QUIET_STYLE));
                }
                let cell = row.get(column).map_or(&[][..], Vec::as_slice);
                let mut cell = fit(cell, *width);
                if index == 0 {
                    cell = cell
                        .into_iter()
                        .map(|span| span.patch_style(Modifier::BOLD))
                        .collect();
                }
                spans.extend(cell);
            }
            self.emit(spans);
            if index == 0 {
                let rule: Vec<String> = widths.iter().map(|width| "─".repeat(*width)).collect();
                self.emit(vec![Span::styled(rule.join("─┼─"), QUIET_STYLE)]);
            }
        }
        self.blank();
    }
}

/// `spans` cut or padded to exactly `width` columns.
fn fit(spans: &[Span<'static>], width: usize) -> Vec<Span<'static>> {
    let mut fitted = Vec::new();
    let mut used = 0;
    for span in spans {
        let mut text = String::new();
        for c in span.content.chars() {
            let c_width = c.to_string().width();
            if used + c_width > width {
                break;
            }
            used += c_width;
            text.push(c);
        }
        fitted.push(Span::styled(text, span.style));
    }
    fitted.push(Span::raw(" ".repeat(width - used)));
    fitted
}

/// `spans` broken into lines of at most `width` columns, between words where it can; a
/// `"\n"` span breaks the line.
fn wrap(spans: &[Span<'static>], width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![Vec::new()];
    let mut used = 0;
    for span in spans {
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
                line.push(Span::styled(rest[..split].to_string(), span.style));
                lines.push(Vec::new());
                used = 0;
                rest = &rest[split..];
            }
            let line = lines.last_mut().expect("there is a line");
            line.push(Span::styled(rest.to_string(), span.style));
            used += rest.width();
        }
    }
    lines.into_iter().map(Line::from).collect()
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
        render(text, width)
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
            page.iter()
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
        assert_eq!(text_of(&lines[2]), " fn main() {}");
        assert_eq!(text_of(&lines[3]), " let x = 1;");
        assert_eq!(lines[2].spans[0].style.bg, CODE_BLOCK_STYLE.bg);
        #[cfg(feature = "lang-rust")]
        assert!(
            lines[2].spans.iter().any(|span| span.content == "fn"
                && span.style.fg == crate::ui::theme::style_for("keyword").fg),
            "coloured as Rust"
        );
    }

    #[test]
    fn tables_line_up_their_columns() {
        let text = "| Name | Size |\n|---|---|\n| yked | 9 MB |\n| a | 1 |\n";
        assert_eq!(
            rendered(text, 40),
            ["Name │ Size", "─────┼─────", "yked │ 9 MB", "a    │ 1"]
        );
    }
}
