//! The Find in Files popup: the query with its Cc / W / .* toggles, the
//! matching lines (file and line number on the right), and a preview of the selected match.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::{Found, SEARCH_MATCH_STYLE, SELECTION_STYLE, line_styles, scrolled_to, visible_line};
use crate::find_in_files::{Field, FindInFiles, TextMatch};
use crate::text::Position;

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x6f, 0x73, 0x7a));
const ERROR_STYLE: Style = Style::new().fg(Color::Rgb(0xff, 0x6b, 0x68));
const TOGGLE_ON_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xdf, 0xe1, 0xe5))
    .bg(Color::Rgb(0x35, 0x74, 0xf0))
    .add_modifier(Modifier::BOLD);
const MATCH_LINE_STYLE: Style = Style::new().bg(Color::Rgb(0x32, 0x35, 0x38));
const KEY_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const TIP_STYLE: Style = Style::new().fg(Color::Rgb(0x9a, 0x9e, 0xa6));
const TIPS_TITLE_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xcc, 0x78, 0x32))
    .add_modifier(Modifier::BOLD);
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its result rows and the first shown.
pub fn render(frame: &mut Frame, find: &FindInFiles, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(
            if find.replacement().is_some() {
                " Replace in Files "
            } else {
                " Find in Files "
            },
            Style::new().add_modifier(Modifier::BOLD),
        ))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let replace_rows = u16::from(find.replacement().is_some());
    let rest = inner.height.saturating_sub(4 + replace_rows);
    let [header, input, replace, rule, results, file_rule, preview] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(replace_rows),
        Constraint::Length(1),
        Constraint::Length(rest / 2),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);

    render_header(frame, find, header);
    render_input(frame, find, input, replace);
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(BORDER_STYLE),
        rule,
    );
    if shows_tips(find) {
        // nothing to list or preview yet: the tips take both places
        let both = Rect::new(
            results.x,
            results.y,
            results.width,
            preview.bottom() - results.y,
        );
        render_tips(frame, find, both);
        return (results, 0);
    }
    let shown = render_results(frame, find, results);
    let path = find
        .selected_match()
        .map_or("", |found| found.relative.as_str());
    let label = format!("─ {path} ");
    let line = format!(
        "{label}{}",
        "─".repeat(usize::from(file_rule.width).saturating_sub(label.chars().count()))
    );
    frame.render_widget(Paragraph::new(line).style(BORDER_STYLE), file_rule);
    render_preview(frame, find, preview);
    (results, shown)
}

/// Most of the screen.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 4 / 5).clamp(60, 160).min(screen.width);
    let height = (screen.height * 4 / 5).clamp(14, 50).min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height - height) / 2;
    Rect::new(x, y, width, height)
}

fn render_header(frame: &mut Frame, find: &FindInFiles, area: Rect) {
    let options = find.options();
    let toggle = |label: &'static str, is_on: bool| {
        let style = if is_on { TOGGLE_ON_STYLE } else { HINT_STYLE };
        Span::styled(format!(" {label} "), style)
    };
    let toggles = Line::from(vec![
        toggle("Cc", options.match_case),
        Span::raw(" "),
        toggle("W", options.whole_words),
        Span::raw(" "),
        toggle(".*", options.regex),
        Span::raw(" "),
    ])
    .right_aligned();
    // the scope, as "In Project | Directory" chips; Ctrl+D switches
    let directory = find.directory_scope();
    let mut scope = vec![Span::raw(" "), toggle("In Project", directory.is_none())];
    if find.has_directory() {
        let label = directory.map_or_else(
            || "Directory".to_string(),
            |folder| format!("Directory: {folder}"),
        );
        let style = if find.directory_scope().is_some() {
            TOGGLE_ON_STYLE
        } else {
            HINT_STYLE
        };
        scope.push(Span::raw(" "));
        scope.push(Span::styled(format!(" {label} "), style));
        scope.push(Span::styled("  Ctrl+D", HINT_STYLE));
    }
    frame.render_widget(Paragraph::new(Line::from(scope)), area);
    frame.render_widget(Paragraph::new(toggles), area);
}

/// The query, and in Replace in Files the replacement below it; the cursor goes to the one
/// keys reach.
fn render_input(frame: &mut Frame, find: &FindInFiles, area: Rect, replace_area: Rect) {
    let prompt = format!(" {SEARCH_ICON} ");
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt.clone(), HINT_STYLE),
            Span::raw(find.query()),
        ])),
        area,
    );
    frame.render_widget(
        Paragraph::new(Line::from(status(find)).right_aligned()),
        area,
    );
    let (row, text) = match find.replacement() {
        Some(replacement) => {
            let hint = "Tab field   Ctrl+R replace   Ctrl+A replace all ";
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(" ↳ ", HINT_STYLE),
                    Span::raw(replacement),
                ])),
                replace_area,
            );
            let room =
                usize::from(replace_area.width).saturating_sub(4 + replacement.chars().count());
            if hint.chars().count() <= room {
                frame.render_widget(
                    Paragraph::new(Line::styled(hint, HINT_STYLE).right_aligned()),
                    replace_area,
                );
            }
            match find.field() {
                Field::Query => (area, find.query()),
                Field::Replacement => (replace_area, replacement),
            }
        }
        None => (area, find.query()),
    };
    let typed = prompt.chars().count() + text.chars().count();
    frame.set_cursor_position((
        row.x + (typed as u16).min(row.width.saturating_sub(1)),
        row.y,
    ));
}

/// "Searching…", "12 matches in 3 files", or why the pattern is wrong.
pub(super) fn status(find: &FindInFiles) -> Span<'static> {
    if let Some(error) = find.error() {
        Span::styled(format!("{error} "), ERROR_STYLE)
    } else if find.is_searching() {
        Span::styled("Searching… ", HINT_STYLE)
    } else if find.query().is_empty() {
        Span::raw("")
    } else {
        let files = find.files_with_matches();
        let count = find.matches().len();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let label = format!(
            "{count} match{} in {files} file{} ",
            if count == 1 { "" } else { "es" },
            plural(files)
        );
        Span::styled(label, HINT_STYLE)
    }
}

/// Whether the results' place shows the tips: before anything is typed, or while the
/// pattern is wrong.
pub(super) fn shows_tips(find: &FindInFiles) -> bool {
    find.query().is_empty() || find.error().is_some()
}

/// How the search can be changed: each toggle with its key and whether it is on, regex
/// examples and, in Replace in Files, how replacing works.
pub(super) fn render_tips(frame: &mut Frame, find: &FindInFiles, area: Rect) {
    let options = find.options();
    let toggle = |key: &'static str, label: &'static str, is_on: bool, what: &'static str| {
        let style = if is_on { TOGGLE_ON_STYLE } else { HINT_STYLE };
        let state = if is_on { "on " } else { "off" };
        Line::from(vec![
            Span::styled(format!("  {key:<8}"), KEY_STYLE),
            Span::styled(format!(" {label:<2} "), style),
            Span::styled(format!(" {state}  "), HINT_STYLE),
            Span::styled(what, TIP_STYLE),
        ])
    };
    let mut lines = vec![
        Line::styled(" Tips", TIPS_TITLE_STYLE),
        toggle(
            "Ctrl+T",
            "Cc",
            options.match_case,
            "match case; off: lowercase ignores case, a capital makes it exact",
        ),
        toggle(
            "Ctrl+E",
            "W",
            options.whole_words,
            "whole words: id finds `let id`, not idle or uid",
        ),
        toggle(
            "Ctrl+G",
            ".*",
            options.regex,
            "regex; off, everything is searched as typed (a.b( finds just that)",
        ),
    ];
    if find.has_directory() {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<8}", "Ctrl+D"), KEY_STYLE),
            Span::styled(
                "          the whole project or only this file's folder",
                TIP_STYLE,
            ),
        ]));
    }
    let filter = find.filter();
    lines.extend([
        toggle(
            "H",
            "",
            filter.shows_hidden,
            "hidden files (.env, .config/); H / I in the Project tree",
        ),
        toggle(
            "I",
            "",
            filter.shows_ignored,
            "files git ignores (target/, *.log)",
        ),
    ]);
    let example = |text: &'static str| Line::styled(text, TIP_STYLE);
    lines.extend([
        Line::raw(""),
        Line::styled(
            " Regex examples (Rust syntax; no lookarounds or \\1)",
            TIPS_TITLE_STYLE,
        ),
        example(r"  fn \w+         a function name       ^\s*//          a line that is a comment"),
        example(r"  colou?r        color or colour       \d{3,}          three digits or more"),
        example(r"  (foo|bar)Id    fooId or barId        \.unwrap\(\)    every .unwrap()"),
    ]);
    if find.replacement().is_some() {
        lines.extend([
            Line::raw(""),
            Line::styled(" Replacing", TIPS_TITLE_STYLE),
            example(
                "  Tab moves to the replacement; Ctrl+R replaces the selected match, Ctrl+A all.",
            ),
            example(
                "  With regex: $1 $2 the groups, ${name}, $0 the whole match, $$ a dollar sign.",
            ),
            example(r"  search (\w+)=(\w+)  replace $2=$1  turns a=b into b=a"),
            example("  Write ${1}x, not $1x, when a letter, digit or _ follows the group."),
        ]);
    }
    frame.render_widget(Paragraph::new(lines), area);
}

/// The result rows; returns the first one shown.
pub(super) fn render_results(frame: &mut Frame, find: &FindInFiles, area: Rect) -> usize {
    let height: usize = area.height.into();
    let top = scrolled_to(find.scroll.get(), find.selected(), height);
    find.scroll.set(top);
    let width: usize = area.width.into();
    let lines: Vec<Line> = find
        .matches()
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(row, found)| {
            let line = result_line(found, width);
            if row == find.selected() {
                line.patch_style(SELECTION_STYLE)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
    top
}

/// ` the matching line…   file.rs 42`, the match picked out, its indent left off.
fn result_line(found: &TextMatch, width: usize) -> Line<'static> {
    let name = found.relative.rsplit('/').next().unwrap_or(&found.relative);
    let location = format!(" {name} {} ", found.line + 1);
    let chars: Vec<char> = found.text.chars().collect();
    let indent = chars
        .iter()
        .take_while(|c| c.is_whitespace())
        .count()
        .min(found.start);
    let room = width.saturating_sub(location.chars().count() + 1);
    let mut spans = vec![Span::raw(" ")];
    let mut used = 1;
    for (index, &c) in chars.iter().enumerate().skip(indent) {
        if used >= room {
            break;
        }
        let shown = if c == '\t' { ' ' } else { c };
        let style = if (found.start..found.end).contains(&index) {
            SEARCH_MATCH_STYLE
        } else {
            Style::new()
        };
        spans.push(Span::styled(shown.to_string(), style));
        used += 1;
    }
    spans.push(Span::raw(
        " ".repeat(width.saturating_sub(used + location.chars().count())),
    ));
    spans.push(Span::styled(location, HINT_STYLE));
    Line::from(spans)
}

/// The code around the selected match, as the editor draws it, the match's line marked.
fn render_preview(frame: &mut Frame, find: &FindInFiles, area: Rect) {
    let (Some(found), Some(preview)) = (find.selected_match(), find.preview()) else {
        return;
    };
    let buffer = &preview.buffer;
    let height: usize = area.height.into();
    let top = found.line.saturating_sub(height / 2);
    let visible = top..buffer.line_count().min(top + height);
    let highlights = preview.syntax.as_ref().map_or_else(Vec::new, |syntax| {
        syntax.highlights(buffer, visible.clone())
    });
    let matched = [(
        Position::new(found.line, found.start),
        Position::new(found.line, found.end),
    )];
    let marks = Found {
        matches: &matched,
        current: None,
    };
    let gutter = buffer.line_count().to_string().len() + 2;
    let text_width = usize::from(area.width).saturating_sub(gutter);
    let lines: Vec<Line> = visible
        .map(|line| {
            let styles = line_styles(line, buffer.line_len(line), &highlights, &marks, None);
            let mut spans = vec![Span::styled(
                format!("{:>width$}  ", line + 1, width = gutter - 2),
                HINT_STYLE,
            )];
            spans.extend(visible_line(buffer.line(line), 0, text_width, &styles).spans);
            let shown = Line::from(spans);
            if line == found.line {
                shown.patch_style(MATCH_LINE_STYLE)
            } else {
                shown
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_lines_leave_off_the_indent_and_end_with_the_location() {
        let found = TextMatch {
            path: "/p/src/main.rs".into(),
            relative: "src/main.rs".to_string(),
            line: 41,
            start: 8,
            end: 11,
            text: "    let sum = 1;".to_string(),
        };
        let line = result_line(&found, 40);
        let text: String = line
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(text.starts_with(" let sum = 1;"), "{text:?}");
        assert!(text.ends_with(" main.rs 42 "), "{text:?}");
        assert_eq!(text.chars().count(), 40);
        let marked: String = line
            .spans
            .iter()
            .filter(|span| span.style == SEARCH_MATCH_STYLE)
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(marked, "sum");
    }
}
