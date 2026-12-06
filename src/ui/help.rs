//! The `:help` popup: the sections listed on the left (the one shown marked, with how many
//! keys each has), and on the right each section's title with the modes its keys work in,
//! a short explanation, then its keys and what they do. Keys are coloured by kind (leader,
//! Ctrl / Alt, `:` command, plain); what the filter matched is highlighted.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;
use super::theme::{border_style, dim_hint_style as hint_style};
use crate::help::{self, Example, Help, Row};
use crate::popup::QueryInput;
use crate::vim::Mode;

fn title_style() -> Style {
    Style::new()
        .fg(theme::active().keyword)
        .add_modifier(Modifier::BOLD)
}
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
/// What the filter matched, as the search results draw it.
fn match_style() -> Style {
    let p = theme::active();
    Style::new().bg(p.search_match_background).fg(p.on_accent)
}
fn list_style() -> Style {
    Style::new().fg(theme::active().foreground)
}
fn current_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.on_accent)
        .bg(p.list_selected_background)
        .add_modifier(Modifier::BOLD)
}
fn count_style() -> Style {
    Style::new().fg(theme::active().muted_dim)
}
fn example_bar_style() -> Style {
    Style::new().fg(theme::active().border)
}
fn why_style() -> Style {
    Style::new()
        .fg(theme::active().text_dim)
        .add_modifier(Modifier::ITALIC)
}
fn label_style() -> Style {
    Style::new().fg(theme::active().muted_dim)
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

/// Columns the keys take before their description; longer keys go on more lines.
const KEYS_WIDTH: usize = 24;
/// Columns of the list of sections; a narrower popup leaves the list out.
const LIST_WIDTH: u16 = 28;
const LIST_FROM_WIDTH: u16 = 90;
const INDENT: &str = "   ";
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its rows and the first shown.
pub fn render(frame: &mut Frame, help: &Help, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame(frame, area, " Help: keys and commands ");
    let [input, rule, body, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let has_list = inner.width >= LIST_FROM_WIDTH;
    let [list, divider, rows] = Layout::horizontal([
        Constraint::Length(if has_list { LIST_WIDTH } else { 0 }),
        Constraint::Length(u16::from(has_list)),
        Constraint::Fill(1),
    ])
    .areas(body);

    render_input(frame, help, input);
    let mut ruled = "─".repeat(rule.width.into());
    if has_list {
        let at = usize::from(LIST_WIDTH);
        if let Some((byte, c)) = ruled.char_indices().nth(at) {
            ruled.replace_range(byte..byte + c.len_utf8(), "┬");
        }
    }
    frame.render_widget(Paragraph::new(ruled).style(border_style()), rule);
    if has_list {
        frame.render_widget(Paragraph::new(list_lines(help, list.height)), list);
        let bar = vec![Line::raw("│"); divider.height.into()];
        frame.render_widget(Paragraph::new(bar).style(border_style()), divider);
    }
    let lines = content_lines(help, rows.width.into(), rows.height.into());
    frame.render_widget(Paragraph::new(lines), rows);
    let examples = if help.shows_examples() {
        "Ctrl+X hide examples"
    } else {
        "Ctrl+X examples"
    };
    let keys =
        format!(" <Tab> next section   ↑↓ scroll   {examples}   type to filter   <Esc> close");
    frame.render_widget(Paragraph::new(Span::styled(keys, hint_style())), hint);
    (rows, help.top())
}

/// The filter, with how many keys it leaves on the right.
fn render_input(frame: &mut Frame, help: &Help, input: Rect) {
    let prompt = format!(" {SEARCH_ICON} ");
    let (shown_prompt, shown_text, column) = super::input_window(
        usize::from(input.width),
        &prompt,
        help.query(),
        help.cursor(),
    );
    let mut spans = vec![
        Span::styled(shown_prompt, hint_style()),
        Span::raw(shown_text),
    ];
    if help.query().is_empty() {
        spans.push(Span::styled(
            "filter: a key like Ctrl+R, or a word like delete",
            hint_style(),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), input);
    frame.set_cursor_position((input.x + column, input.y));
    let shown: usize = help.sections().iter().map(|listed| listed.entries).sum();
    let all: usize = help::SECTIONS
        .iter()
        .map(|section| section.entries.len())
        .sum();
    let count = if help.pattern().is_empty() {
        format!("{all} keys ")
    } else {
        format!("{shown} of {all} keys ")
    };
    frame.render_widget(
        Paragraph::new(Line::styled(count, hint_style()).right_aligned()),
        input,
    );
}

/// Nearly the whole screen: there is a lot to read.
fn popup_area(screen: Rect) -> Rect {
    let width = screen.width.saturating_sub(4).clamp(60, 150);
    let height = (screen.height * 9 / 10).clamp(12, 60);
    super::popup_area(screen, width, height, |free| free / 2)
}

/// The sections, the one at the top of the keys marked, scrolled to keep it in sight.
fn list_lines(help: &Help, height: u16) -> Vec<Line<'static>> {
    let sections = help.sections();
    let current = help.current_section();
    let top = super::scrolled_to(0, current, height.into());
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
            // " ▸ " + title + " " + count + " "
            let room = width - 3 - 1 - count.len() - 1;
            let title = fitted(listed.title, room);
            let gap = room - title.chars().count();
            if index == current {
                Line::from(vec![Span::styled(
                    format!(" ▸ {title}{} {count} ", " ".repeat(gap)),
                    current_style(),
                )])
            } else {
                Line::from(vec![
                    Span::styled(format!("   {title}{} ", " ".repeat(gap)), list_style()),
                    Span::styled(format!("{count} "), count_style()),
                ])
            }
        })
        .collect()
}

/// `text` in `width` chars, cut short with `…` when longer.
fn fitted(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(width.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The rows from the first shown, as many screen lines as fit in `height`; a long row takes
/// more than one.
fn content_lines(help: &Help, width: usize, height: usize) -> Vec<Line<'static>> {
    let pattern = help.pattern();
    let mut lines = Vec::new();
    let mut rows = help.rows().iter().skip(help.top()).peekable();
    while let Some(row) = rows.next() {
        if lines.len() >= height {
            break;
        }
        // an explanation was broken into lines by hand: its sentences flow again
        if let Row::Text(text) = row
            && is_prose(text)
        {
            let mut paragraph = text.to_string();
            while let Some(Row::Text(next)) = rows.peek()
                && is_prose(next)
            {
                paragraph.push(' ');
                paragraph.push_str(next);
                rows.next();
            }
            lines.extend(text_lines(&paragraph, width));
            continue;
        }
        lines.extend(row_lines(row, width, &pattern));
    }
    lines.truncate(height);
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

/// The screen lines of one row in `width` columns, with what `pattern` matches highlighted.
fn row_lines(row: &Row, width: usize, pattern: &str) -> Vec<Line<'static>> {
    match row {
        Row::Title(title) => vec![title_line(title, width)],
        Row::Text(text) => text_lines(text, width),
        Row::Entry { keys, what } => entry_lines(keys, what, width, pattern),
        Row::Example(example) => example_lines(example, width),
        Row::Blank => vec![Line::raw("")],
    }
}

/// An entry's use and example, under its description: what it is for, then the text before,
/// the keys typed and the text after (the cursor a lit cell), or the steps to take.
fn example_lines(example: &Example, width: usize) -> Vec<Line<'static>> {
    let margin = format!("{INDENT}{} ", " ".repeat(KEYS_WIDTH));
    let room = width.saturating_sub(margin.len() + 2).max(10);
    let mut lines = Vec::new();
    let mut push = |spans: Vec<Span<'static>>| {
        let mut line = vec![
            Span::raw(margin.clone()),
            Span::styled("▏ ", example_bar_style()),
        ];
        line.extend(spans);
        lines.push(Line::from(line));
    };
    let why = match example {
        Example::Text { why, .. } | Example::Steps { why, .. } => why,
    };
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
                Span::styled(format!("{:<LABEL_WIDTH$}", "type"), label_style()),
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
            label_style(),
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
    for (label, color) in badges {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!(" {label} "),
            Style::new()
                .fg(theme::active().on_badge)
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

/// The modes a section's keys work in, as the badges after its title: Visual, V-Line and
/// V-Block are all VISUAL, and so on. A section for nearly every mode gets none.
fn badges(modes: &[Mode]) -> Vec<(&'static str, Color)> {
    let mut badges: Vec<(&'static str, Color)> = Vec::new();
    for &mode in modes {
        let badge = match mode {
            Mode::Normal => ("NORMAL", Color::Rgb(0x6a, 0x9f, 0xd8)),
            Mode::Insert | Mode::Replace => ("INSERT", Color::Rgb(0x8f, 0xbf, 0x7f)),
            Mode::Visual | Mode::VisualLine | Mode::VisualBlock => {
                ("VISUAL", Color::Rgb(0xc7, 0x9b, 0xd8))
            }
            Mode::Command => ("COMMAND", Color::Rgb(0xe0, 0xb3, 0x6a)),
            // keys after an operator: the motions and text objects say so themselves
            Mode::OperatorPending => continue,
            other => (other.label(), Color::Rgb(0xa9, 0xb7, 0xc6)),
        };
        if !badges.contains(&badge) {
            badges.push(badge);
        }
    }
    if badges.len() > 3 { Vec::new() } else { badges }
}

/// An entry: its keys in a column on the left (more lines when they don't fit), what they do
/// wrapped on the right.
fn entry_lines(
    keys: &[&'static str],
    what: &str,
    width: usize,
    pattern: &str,
) -> Vec<Line<'static>> {
    let what_width = width.saturating_sub(INDENT.len() + KEYS_WIDTH + 1).max(10);
    let key_lines = packed(keys, KEYS_WIDTH);
    let what_lines = wrapped(what, what_width);
    (0..key_lines.len().max(what_lines.len()))
        .map(|index| {
            let mut spans = vec![Span::raw(INDENT)];
            let mut used = 0;
            if let Some(line) = key_lines.get(index) {
                for (at, keys) in line.iter().enumerate() {
                    if at > 0 {
                        spans.push(Span::raw("  "));
                        used += 2;
                    }
                    spans.extend(highlighted(keys, key_style(keys), pattern));
                    used += keys.chars().count();
                }
            }
            spans.push(Span::raw(" ".repeat(KEYS_WIDTH.saturating_sub(used) + 1)));
            if let Some(line) = what_lines.get(index) {
                spans.extend(highlighted(line, Style::new(), pattern));
            }
            Line::from(spans)
        })
        .collect()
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
fn wrapped(text: &str, width: usize) -> Vec<String> {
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
            style.patch(match_style()),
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
    fn entries_line_up_their_descriptions() {
        let short = entry_lines(&["u"], "undo", 80, "");
        let long = entry_lines(&["<Space>e", "Alt+1"], "tree", 80, "");
        let start = |lines: &[Line]| text(&lines[0]).find(|c: char| c.is_lowercase() && c != 'u');
        assert_eq!(text(&short[0]).find("undo"), text(&long[0]).find("tree"));
        assert!(start(&short).is_some());
        assert_eq!(short[0].spans[1].style, keys_style());
    }

    #[test]
    fn long_keys_and_descriptions_take_more_lines() {
        let what = "move the window to the far left / bottom / top / far right, full size";
        let keys = ["Ctrl+W H", "Ctrl+W J", "Ctrl+W K", "Ctrl+W L"];
        let lines = entry_lines(&keys, what, 60, "");
        let shown: Vec<String> = lines.iter().map(text).collect();
        assert!(shown.len() >= 2, "{shown:#?}");
        assert!(
            shown.iter().all(|line| line.chars().count() <= 60),
            "{shown:#?}"
        );
        assert!(shown[0].starts_with("   Ctrl+W H  Ctrl+W J"), "{shown:#?}");
        assert!(shown[1].starts_with("   Ctrl+W K  Ctrl+W L"), "{shown:#?}");
        let what_column = shown[0].find("move").unwrap();
        assert_eq!(shown[1].chars().nth(what_column - 1), Some(' '));
        let joined: Vec<&str> = shown
            .iter()
            .map(|line| line[what_column..].trim())
            .collect();
        assert_eq!(joined.join(" "), what);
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
        assert_eq!(spans[0].style, match_style());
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
