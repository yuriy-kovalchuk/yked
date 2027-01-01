//! The `:help` popup, drawn as Search Everywhere is: the sections listed on the left (the one
//! shown marked, with how many keys each has); on the right each section's title with the modes
//! its keys work in, a short explanation and its keys, and under them the selected key's use
//! with an example. Keys are coloured by kind (leader, Ctrl / Alt, `:` command, plain).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::search::{
    CLOSE, KeyHint, NOTHING, ROOMY_HEIGHT, SELECT, SELECTED_BAR, accent_style, found_of,
    render_keys, render_nothing, render_query, tab_style, title_style,
};
use super::text_line::{scrolled_to, search_match_style, selection_style};
use super::theme::{self, border_style, dim_hint_style};
use crate::help::{self, Entry, Example, Help, Row};
use crate::vim::Mode;

fn text_style() -> Style {
    Style::new().fg(theme::active().text_dim)
}
/// Plain keys (`dd`, `<Esc>`).
fn keys_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
/// Leader keys (`<Space>e`).
fn leader_style() -> Style {
    Style::new()
        .fg(theme::active().leader)
        .add_modifier(Modifier::BOLD)
}
/// Keys held with Ctrl or Alt.
fn modifier_style() -> Style {
    Style::new()
        .fg(theme::active().number)
        .add_modifier(Modifier::BOLD)
}
/// `:` commands.
fn command_style() -> Style {
    Style::new()
        .fg(theme::active().command)
        .add_modifier(Modifier::BOLD)
}
fn why_style() -> Style {
    Style::new()
        .fg(theme::active().text_dim)
        .add_modifier(Modifier::ITALIC)
}
fn example_text_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.foreground).bg(p.example_background)
}
/// The cursor in an example's text.
fn cursor_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.on_badge).bg(p.cursor_background)
}

/// Columns the keys take before their description.
const KEYS_WIDTH: usize = 24;
/// Columns of the list of sections; a narrower popup leaves the list out.
const LIST_WIDTH: u16 = 28;
const LIST_FROM_WIDTH: u16 = 90;
const INDENT: &str = "  ";
/// Rows the keys need for the selected one's use and example below them.
const DETAIL_FROM_HEIGHT: u16 = 13;
const KEYS: [KeyHint; 3] = [("Tab", "next section"), SELECT, CLOSE];

/// Draws the popup over `screen`; returns the area of its rows (their lines count from its top).
pub fn render(frame: &mut Frame, help: &Help, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, input, rule, body, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let name = Span::styled(" Help ", tab_style());
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::raw(" "), name])),
        title,
    );
    let shown: usize = help.sections().iter().map(|listed| listed.entries).sum();
    let all = help::SECTIONS.iter().map(|section| section.entries.len());
    let status = found_of(shown, all.sum(), "key", !help.pattern().is_empty());
    let hint = "Type a key like Ctrl+R, or a word like delete";
    render_query(frame, help, hint, status, input);
    render_keys(frame, &KEYS, keys);

    let has_list = inner.width >= LIST_FROM_WIDTH && shown > 0;
    let mut ruled = "─".repeat(rule.width.into());
    if has_list {
        let at = usize::from(LIST_WIDTH);
        if let Some((byte, c)) = ruled.char_indices().nth(at) {
            ruled.replace_range(byte..byte + c.len_utf8(), "┬");
        }
    }
    frame.render_widget(Paragraph::new(ruled).style(border_style()), rule);
    if shown == 0 {
        help.drawn.borrow_mut().clear();
        render_nothing(frame, NOTHING, "Ctrl+U clears what you typed", body);
        return (body, 0);
    }
    let [list, divider, page] = Layout::horizontal([
        Constraint::Length(if has_list { LIST_WIDTH } else { 0 }),
        Constraint::Length(u16::from(has_list)),
        Constraint::Fill(1),
    ])
    .areas(body);
    if has_list {
        frame.render_widget(Paragraph::new(list_lines(help, list.height)), list);
        let bar = vec![Line::raw("│"); divider.height.into()];
        frame.render_widget(Paragraph::new(bar).style(border_style()), divider);
    }
    let rows = match help.selected_entry() {
        Some(entry) if page.height >= DETAIL_FROM_HEIGHT => {
            let [rows, rule, detail] = Layout::vertical([
                Constraint::Fill(1),
                Constraint::Length(1),
                Constraint::Length((page.height * 2 / 5).clamp(6, 14)),
            ])
            .areas(page);
            let ruled = "─".repeat(rule.width.into());
            frame.render_widget(Paragraph::new(ruled).style(border_style()), rule);
            let lines = detail_lines(entry, detail.width.into(), detail.height.into());
            frame.render_widget(Paragraph::new(lines), detail);
            rows
        }
        // a section read from its title has the whole height
        _ => page,
    };
    render_rows(frame, help, rows);
    (rows, 0)
}

/// The sections with their keys, scrolled to the selected one.
fn render_rows(frame: &mut Frame, help: &Help, area: Rect) {
    let lines = content_lines(help, area.width.into());
    let line_of = |row: usize| lines.iter().position(|(of, _)| *of == row).unwrap_or(0);
    let title = help.sections()[help.current_section()].row;
    let is_first = help.current_section() == 0 && help.selected() == title + 1;
    let top = if help.is_section_top.take() || is_first {
        line_of(title)
    } else {
        help.scroll.get()
    };
    let top = scrolled_to(top, line_of(help.selected()), area.height.into());
    help.scroll.set(top);
    let shown = lines.into_iter().skip(top).take(area.height.into());
    let (rows, lines): (Vec<usize>, Vec<Line>) = shown.unzip();
    help.drawn.replace(rows);
    frame.render_widget(Paragraph::new(lines), area);
}

/// Nearly the whole screen: there is a lot to read.
fn popup_area(screen: Rect) -> Rect {
    let width = screen.width.saturating_sub(4).clamp(60, 150);
    let height = (screen.height * 9 / 10).clamp(12, 60);
    super::popup_frame::popup_area(screen, width, height, |free| free / 2)
}

/// The sections, the selected key's marked, scrolled to keep it in sight.
fn list_lines(help: &Help, height: u16) -> Vec<Line<'static>> {
    let sections = help.sections();
    let current = help.current_section();
    let top = scrolled_to(0, current, height.into());
    let width = usize::from(LIST_WIDTH);
    sections
        .iter()
        .enumerate()
        .skip(top)
        .take(height.into())
        .map(|(index, listed)| {
            // a section of explanations only has no count
            let count = match listed.entries {
                0 => String::new(),
                entries => entries.to_string(),
            };
            // the bar and a space, title, space, count, space
            let room = width - 2 - 1 - count.len() - 1;
            let title = fitted(listed.title, room);
            let gap = " ".repeat(room - title.chars().count());
            let is_current = index == current;
            let line = Line::from(vec![
                Span::styled(if is_current { SELECTED_BAR } else { " " }, accent_style()),
                Span::raw(format!(" {title}{gap} ")),
                Span::styled(format!("{count} "), dim_hint_style()),
            ]);
            if is_current {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect()
}

/// `text` in `width` chars, cut short with `…` when longer.
pub(super) fn fitted(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(width.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// Every row's screen lines, each with the row's index; only explanations take more than one.
fn content_lines(help: &Help, width: usize) -> Vec<(usize, Line<'static>)> {
    let pattern = help.pattern();
    let mut lines = Vec::new();
    let mut rows = help.rows().iter().enumerate().peekable();
    while let Some((index, row)) = rows.next() {
        match row {
            Row::Title(title) => lines.push((index, title_line(title, width))),
            Row::Text(text) => {
                // an explanation was broken into lines by hand: its sentences flow again
                let mut paragraph = text.to_string();
                while is_prose(text)
                    && let Some((_, Row::Text(next))) = rows.peek()
                    && is_prose(next)
                {
                    paragraph.push(' ');
                    paragraph.push_str(next);
                    rows.next();
                }
                let text = text_lines(&paragraph, width);
                lines.extend(text.into_iter().map(|line| (index, line)));
            }
            Row::Entry(entry) => {
                let is_selected = index == help.selected();
                lines.push((index, entry_line(entry, is_selected, width, &pattern)));
            }
            Row::Blank => lines.push((index, Line::raw(""))),
        }
    }
    lines
}

/// A line of running text, not a heading-less example lined up in columns.
fn is_prose(text: &str) -> bool {
    !text.is_empty() && !text.starts_with(' ')
}

fn text_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    wrapped(text, width.saturating_sub(INDENT.len()).max(10))
        .into_iter()
        .map(|line| Line::styled(format!("{INDENT}{line}"), text_style()))
        .collect()
}

/// The selected entry in full: its keys, what they do, what it is for, then the text before, the
/// keys typed and the text after (the cursor a lit cell), or the steps to take.
fn detail_lines(entry: &Entry, width: usize, height: usize) -> Vec<Line<'static>> {
    let room = width.saturating_sub(INDENT.len() + 1).max(10);
    let mut lines = Vec::new();
    for keys in packed(entry.keys, room) {
        let mut spans = Vec::new();
        for key in keys {
            spans.push(Span::raw(INDENT));
            spans.push(Span::styled(key, key_style(key)));
        }
        lines.push(Line::from(spans));
    }
    let mut push = |spans: Vec<Span<'static>>| {
        let mut line = vec![Span::raw(INDENT)];
        line.extend(spans);
        lines.push(Line::from(line));
    };
    for line in wrapped(entry.what, room) {
        push(vec![Span::raw(line)]);
    }
    let Some(example) = &entry.example else {
        return lines;
    };
    push(Vec::new());
    let (Example::Text { why, .. } | Example::Steps { why, .. }) = example;
    for line in wrapped(why, room) {
        push(vec![Span::styled(line, why_style())]);
    }
    match example {
        Example::Text {
            before,
            keys,
            after,
            ..
        } => {
            push_text(&mut push, "before", before);
            push(vec![
                Span::styled(format!("{:<LABEL_WIDTH$}", "type"), dim_hint_style()),
                Span::styled(shown_keys(keys), keys_style()),
            ]);
            push_text(&mut push, "after", after);
        }
        Example::Steps { steps, .. } => {
            for line in wrapped(steps, room) {
                push(vec![Span::raw(line)]);
            }
        }
    }
    if lines.len() > height {
        // the blank line is the first to go
        lines.retain(|line| line.width() > INDENT.len());
    }
    lines
}

/// Columns the labels `before`, `type` and `after` take.
const LABEL_WIDTH: usize = 8;

/// A marked text's lines after `label`, its `|` drawn as a lit cell.
fn push_text(push: &mut impl FnMut(Vec<Span<'static>>), label: &str, marked: &str) {
    let cursor = marked.find('|');
    let text = marked.replacen('|', "", 1);
    let mut offset = 0;
    for (index, line) in text.split('\n').enumerate() {
        let label = if index == 0 { label } else { "" };
        let mut spans = vec![Span::styled(
            format!("{label:<LABEL_WIDTH$}"),
            dim_hint_style(),
        )];
        let at = cursor
            .filter(|&at| at >= offset && at <= offset + line.len())
            .map(|at| at - offset);
        match at {
            Some(at) => {
                let rest = &line[at..];
                // the char under the cursor; past the line's end, a space
                let (under, after) = match rest.chars().next() {
                    Some(c) => (c.to_string(), &rest[c.len_utf8()..]),
                    None => (" ".to_string(), ""),
                };
                spans.push(Span::styled(line[..at].to_string(), example_text_style()));
                spans.push(Span::styled(under, cursor_style()));
                spans.push(Span::styled(after.to_string(), example_text_style()));
            }
            None => spans.push(Span::styled(line.to_string(), example_text_style())),
        }
        push(spans);
        offset += line.len() + 1;
    }
}

/// Keys as tests type them, the way the help writes keys: `<C-v>` is `Ctrl+V`, a space `␣`.
fn shown_keys(keys: &str) -> String {
    let mut shown = String::new();
    let mut rest = keys;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
        {
            let name = &rest[1..end];
            let held = |prefix: &str, word: &str| {
                name.strip_prefix(prefix)
                    .filter(|key| key.chars().count() == 1)
                    .map(|key| format!(" {word}+{} ", key.to_uppercase()))
            };
            let written = held("C-", "Ctrl")
                .or_else(|| held("M-", "Alt"))
                .unwrap_or_else(|| match name {
                    "lt" => "<".to_string(),
                    _ => format!("<{name}>"),
                });
            shown.push_str(&written);
            rest = &rest[end + 1..];
            continue;
        }
        shown.push(if c == ' ' { '␣' } else { c });
        rest = &rest[c.len_utf8()..];
    }
    shown.trim().replace("  ", " ")
}

/// A section's title, with the modes its keys work in on the right.
fn title_line(title: &'static str, width: usize) -> Line<'static> {
    let mut spans = vec![Span::styled(format!(" {title}"), title_style())];
    let badges = help::section(title).map_or_else(Vec::new, |section| badges(section.modes));
    let badges_width: usize = badges.iter().map(|(label, _)| label.len() + 3).sum();
    let gap = width.saturating_sub(title.chars().count() + 1 + badges_width + 1);
    spans.push(Span::raw(" ".repeat(gap)));
    for (label, mode) in badges {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!(" {label} "),
            super::status::mode_style(theme::active(), mode),
        ));
    }
    Line::from(spans)
}

/// The modes a section's keys work in, as the badges after its title: Visual, V-Line and
/// V-Block are all VISUAL, and so on. A section for nearly every mode gets none.
fn badges(modes: &[Mode]) -> Vec<(&'static str, Mode)> {
    let mut badges: Vec<(&'static str, Mode)> = Vec::new();
    for &mode in modes {
        let badge = match mode {
            Mode::Insert | Mode::Replace => ("INSERT", Mode::Insert),
            Mode::Visual | Mode::VisualLine | Mode::VisualBlock => ("VISUAL", Mode::Visual),
            // keys after an operator: the motions and text objects say so themselves
            Mode::OperatorPending => continue,
            other => (other.label(), other),
        };
        if !badges.contains(&badge) {
            badges.push(badge);
        }
    }
    if badges.len() > 3 { Vec::new() } else { badges }
}

/// An entry on one line: its keys in a column, then what they do; `…` stands for what doesn't
/// fit, which the selected entry shows in full below.
fn entry_line(entry: &Entry, is_selected: bool, width: usize, pattern: &str) -> Line<'static> {
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut spans = vec![Span::styled(bar, accent_style()), Span::raw(" ")];
    let mut used = 0;
    for (index, keys) in entry.keys.iter().enumerate() {
        let gap = if index == 0 { 0 } else { 2 };
        let is_last = index + 1 == entry.keys.len();
        // room is kept for the mark that more keys follow
        let more = if is_last { 0 } else { 3 };
        let length = keys.chars().count();
        if index > 0 && used + gap + length + more > KEYS_WIDTH {
            spans.push(Span::styled("  …", dim_hint_style()));
            used += 3;
            break;
        }
        let keys = fitted(keys, KEYS_WIDTH - used - gap - more);
        used += gap + keys.chars().count();
        spans.push(Span::raw(" ".repeat(gap)));
        spans.extend(highlighted(&keys, key_style(&keys), pattern));
    }
    spans.push(Span::raw(" ".repeat(KEYS_WIDTH.saturating_sub(used) + 1)));
    // the bar's two columns, the keys' and the space after them, and one free at the edge
    let room = width.saturating_sub(2 + KEYS_WIDTH + 1 + 1);
    let what = fitted(entry.what, room);
    let padding = room + 1 - what.chars().count().min(room + 1);
    spans.extend(highlighted(&what, Style::new(), pattern));
    spans.push(Span::raw(" ".repeat(padding)));
    let line = Line::from(spans);
    if is_selected {
        line.patch_style(selection_style())
    } else {
        line
    }
}

/// How a key is coloured: by what starts it.
fn key_style(keys: &str) -> Style {
    if keys.starts_with("<Space>") {
        leader_style()
    } else if keys.starts_with(':') {
        command_style()
    } else if keys.contains("Ctrl+") || keys.contains("Alt+") {
        modifier_style()
    } else {
        keys_style()
    }
}

/// `keys` (each kept whole) on lines of at most `width` chars, two spaces apart; a key
/// longer than that has a line of its own.
fn packed(keys: &[&'static str], width: usize) -> Vec<Vec<&'static str>> {
    let mut lines: Vec<Vec<&'static str>> = Vec::new();
    let mut used = 0;
    for &key in keys {
        let len = key.chars().count();
        match lines.last_mut() {
            Some(line) if used + 2 + len <= width => {
                line.push(key);
                used += 2 + len;
            }
            _ => {
                lines.push(vec![key]);
                used = len;
            }
        }
    }
    lines
}

/// `text` wrapped at spaces into lines of at most `width` chars (a longer word stays whole).
/// Its leading spaces start every line, so an indented example stays indented; the spaces
/// inside it (lining up columns) stay as they are.
pub(super) fn wrapped(text: &str, width: usize) -> Vec<String> {
    let indent_len = text.len() - text.trim_start_matches(' ').len();
    let (indent, body) = text.split_at(indent_len);
    let mut lines: Vec<String> = Vec::new();
    let mut line = indent.to_string();
    let mut words = 0;
    let mut pending = String::new();
    for word in body.split(' ') {
        if word.is_empty() {
            // a run of spaces in the text
            pending.push(' ');
            continue;
        }
        let gap = if words == 0 {
            String::new()
        } else {
            format!("{pending} ")
        };
        pending.clear();
        if words > 0 && line.chars().count() + gap.len() + word.chars().count() > width {
            lines.push(std::mem::replace(&mut line, indent.to_string()));
            words = 0;
        } else {
            line.push_str(&gap);
        }
        line.push_str(word);
        words += 1;
    }
    lines.push(line);
    lines
}

/// `text` in `style`, with each place `pattern` (lowercase) matches it highlighted.
fn highlighted(text: &str, style: Style, pattern: &str) -> Vec<Span<'static>> {
    let lower = text.to_lowercase();
    // lowercasing can change a text's length; then only plain colours
    if pattern.is_empty() || lower.len() != text.len() {
        return vec![Span::styled(text.to_string(), style)];
    }
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(found) = lower[from..].find(pattern) {
        let start = from + found;
        let end = start + pattern.len();
        if start > from {
            spans.push(Span::styled(text[from..start].to_string(), style));
        }
        spans.push(Span::styled(
            text[start..end].to_string(),
            style.patch(search_match_style()),
        ));
        from = end;
    }
    if from < text.len() {
        spans.push(Span::styled(text[from..].to_string(), style));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &Line) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn entries_take_one_line_and_line_up_their_descriptions() {
        let entries = || help::SECTIONS.iter().flat_map(|section| section.entries);
        for width in [60, 100] {
            for entry in entries() {
                let line = text(&entry_line(entry, false, width, ""));
                assert_eq!(line.chars().count(), width, "{line:?}");
                let start: String = entry.what.chars().take(10).collect();
                let column = line.find(&start).map(|at| line[..at].chars().count());
                assert_eq!(column, Some(2 + KEYS_WIDTH + 1), "{line:?}");
            }
        }
        let many = entries().find(|entry| entry.keys.starts_with(&["<Down>", "<Up>", "Ctrl+N"]));
        let line = text(&entry_line(many.unwrap(), true, 100, ""));
        assert!(line.starts_with("▌ <Down>  <Up>  "), "{line:?}");
        assert!(line[..KEYS_WIDTH + 8].contains('…'), "{line:?}");
    }

    #[test]
    fn the_selected_entry_shows_in_full_with_its_use_and_example() {
        for entry in help::SECTIONS.iter().flat_map(|section| section.entries) {
            let lines: Vec<String> = detail_lines(entry, 80, 12).iter().map(text).collect();
            assert!(lines.len() <= 12, "{lines:#?}");
            assert!(
                lines.iter().all(|line| line.chars().count() <= 80),
                "{lines:#?}"
            );
            let joined: Vec<&str> = lines.iter().map(|line| line.trim()).collect();
            let joined = joined.join(" ");
            for keys in entry.keys {
                assert!(joined.contains(keys), "{keys}: {lines:#?}");
            }
            assert!(joined.contains(entry.what), "{lines:#?}");
        }
    }

    #[test]
    fn explanations_wrap_keeping_their_indent_and_columns() {
        assert_eq!(wrapped("one two three", 9), ["one two", "three"]);
        assert_eq!(
            wrapped("    <CR>     Enter    and more", 22),
            ["    <CR>     Enter", "    and more"]
        );
        assert_eq!(wrapped("", 10), [""]);
    }

    #[test]
    fn keys_are_coloured_by_kind_and_matches_highlighted() {
        assert_eq!(key_style("<Space>e"), leader_style());
        assert_eq!(key_style("Ctrl+R"), modifier_style());
        assert_eq!(key_style(":w<CR>"), command_style());
        assert_eq!(key_style("dd"), keys_style());
        let spans = highlighted("Redo the change", Style::new(), "redo");
        assert_eq!(spans[0].content, "Redo");
        assert_eq!(spans[0].style, search_match_style());
        assert_eq!(spans[1].content, " the change");
    }

    #[test]
    fn badges_name_the_modes_once_each() {
        let labels = |modes: &[Mode]| -> Vec<&str> {
            badges(modes).into_iter().map(|(label, _)| label).collect()
        };
        assert_eq!(
            labels(&[
                Mode::Normal,
                Mode::Visual,
                Mode::VisualLine,
                Mode::OperatorPending
            ]),
            ["NORMAL", "VISUAL"]
        );
        assert_eq!(labels(&[Mode::ProjectTree]), ["PROJECT"]);
        let many = [Mode::Normal, Mode::Insert, Mode::Visual, Mode::ProjectTree];
        assert!(labels(&many).is_empty());
    }

    /// `tutorial/keys.js`, the tutorial page's list: every help entry, under its section.
    fn tutorial_keys() -> String {
        fn quoted(text: &str) -> String {
            let mut out = String::from("\"");
            for c in text.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '<' => out.push_str("\\u003c"),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        let list = |items: &[&str]| {
            let items: Vec<String> = items.iter().map(|item| quoted(item)).collect();
            format!("[{}]", items.join(", "))
        };
        let mut out = String::from(
            "// Made from src/help.rs by `make tutorial-keys`; a test fails when it is stale.\n\
             const HELP = [\n",
        );
        for section in crate::help::SECTIONS {
            let modes: Vec<&str> = badges(section.modes)
                .iter()
                .map(|(name, _)| *name)
                .collect();
            out += &format!(
                "  {{\"title\": {}, \"modes\": {}, \"intro\": {}, \"entries\": [\n",
                quoted(section.title),
                list(&modes),
                list(section.intro),
            );
            for entry in section.entries {
                let example = match entry.example {
                    Some(Example::Text {
                        why,
                        before,
                        keys,
                        after,
                    }) => format!(
                        "\"why\": {}, \"before\": {}, \"typed\": {}, \"after\": {}",
                        quoted(why),
                        quoted(before),
                        quoted(keys),
                        quoted(after)
                    ),
                    Some(Example::Steps { why, steps }) => {
                        format!("\"why\": {}, \"steps\": {}", quoted(why), quoted(steps))
                    }
                    None => String::new(),
                };
                out += &format!(
                    "    {{\"keys\": {}, \"what\": {}, {example}}},\n",
                    list(entry.keys),
                    quoted(entry.what)
                );
            }
            out += "  ]},\n";
        }
        out + "];\n"
    }

    /// The tutorial lists what the help lists; `make tutorial-keys` writes it again.
    #[test]
    fn the_tutorial_lists_every_help_entry() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tutorial/keys.js");
        let fresh = tutorial_keys();
        if std::env::var_os("YKED_WRITE_TUTORIAL").is_some() {
            std::fs::write(&path, &fresh).unwrap();
        }
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            written == fresh,
            "tutorial/keys.js is out of date with src/help.rs: run `make tutorial-keys`"
        );
    }
}
