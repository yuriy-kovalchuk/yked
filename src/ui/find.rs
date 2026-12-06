//! The Find in Files popup: the query with its Cc / W / .* toggles, the
//! matching lines (file and line number on the right), and a preview of the selected match.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;
use super::theme::{border_style, dim_hint_style as hint_style};
use super::{Found, line_styles, scrolled_to, search_match_style, selection_style, visible_line};
use crate::find_in_files::{Field, FindInFiles, TextMatch};
use crate::popup::QueryInput;
use crate::text::Position;
use crate::text::counted;

fn error_style() -> Style {
    Style::new().fg(theme::active().error)
}
fn toggle_on_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.text_bright)
        .bg(p.toggle_on_background)
        .add_modifier(Modifier::BOLD)
}
fn match_line_style() -> Style {
    Style::new().bg(theme::active().dim_row_background)
}
fn key_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
fn tip_style() -> Style {
    Style::new().fg(theme::active().text_dim)
}
fn tips_title_style() -> Style {
    Style::new()
        .fg(theme::active().keyword)
        .add_modifier(Modifier::BOLD)
}
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its result rows and the first shown.
pub fn render(frame: &mut Frame, find: &FindInFiles, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame(
        frame,
        area,
        if find.replacement().is_some() {
            " Replace in Files "
        } else {
            " Find in Files "
        },
    );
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
        Paragraph::new("─".repeat(rule.width.into())).style(border_style()),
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
    frame.render_widget(Paragraph::new(line).style(border_style()), file_rule);
    render_preview(frame, find, preview);
    (results, shown)
}

/// Most of the screen.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 4 / 5).clamp(60, 160);
    let height = (screen.height * 4 / 5).clamp(14, 50);
    super::popup_area(screen, width, height, |free| free / 2)
}

fn render_header(frame: &mut Frame, find: &FindInFiles, area: Rect) {
    let options = find.options();
    let toggle = |label: &'static str, is_on: bool| {
        let style = if is_on {
            toggle_on_style()
        } else {
            hint_style()
        };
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
        let kind = if find.scope_is_file() {
            "File"
        } else {
            "Directory"
        };
        let label = directory.map_or_else(|| kind.to_string(), |path| format!("{kind}: {path}"));
        let style = if find.directory_scope().is_some() {
            toggle_on_style()
        } else {
            hint_style()
        };
        scope.push(Span::raw(" "));
        scope.push(Span::styled(format!(" {label} "), style));
        scope.push(Span::styled("  Ctrl+D", hint_style()));
    }
    frame.render_widget(Paragraph::new(Line::from(scope)), area);
    frame.render_widget(Paragraph::new(toggles), area);
}

/// The query, and in Replace in Files the replacement below it; the cursor goes to the one
/// keys reach.
fn render_input(frame: &mut Frame, find: &FindInFiles, area: Rect, replace_area: Rect) {
    let prompt = format!(" {SEARCH_ICON} ");
    let field = find.field();
    // the query line, the window keeping the cursor in sight while the query is the field
    let (shown_prompt, shown_text, column) = super::input_window(
        usize::from(area.width),
        &prompt,
        find.query(),
        if field == Field::Query {
            find.cursor()
        } else {
            0
        },
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(shown_prompt, hint_style()),
            Span::raw(shown_text),
        ])),
        area,
    );
    frame.render_widget(
        Paragraph::new(Line::from(status(find)).right_aligned()),
        area,
    );
    let (mut row, mut cursor_column) = (area, column);
    if let Some(replacement) = find.replacement() {
        let (shown_prefix, shown_replacement, column) = super::input_window(
            usize::from(replace_area.width),
            " ↳ ",
            replacement,
            if field == Field::Replacement {
                find.cursor()
            } else {
                0
            },
        );
        let room =
            usize::from(replace_area.width).saturating_sub(4 + shown_replacement.chars().count());
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(shown_prefix, hint_style()),
                Span::raw(shown_replacement),
            ])),
            replace_area,
        );
        let hint = "Tab field   Ctrl+R replace   Ctrl+A replace all ";
        if hint.chars().count() <= room {
            frame.render_widget(
                Paragraph::new(Line::styled(hint, hint_style()).right_aligned()),
                replace_area,
            );
        }
        if field == Field::Replacement {
            row = replace_area;
            cursor_column = column;
        }
    }
    frame.set_cursor_position((row.x + cursor_column, row.y));
}

/// "Searching…", "12 matches in 3 files", or why the pattern is wrong.
pub(super) fn status(find: &FindInFiles) -> Span<'static> {
    if let Some(error) = find.error() {
        Span::styled(format!("{error} "), error_style())
    } else if find.is_searching() {
        Span::styled("Searching… ", hint_style())
    } else if find.query().is_empty() {
        Span::raw("")
    } else {
        let files = find.files_with_matches();
        let count = find.matches().len();
        let label = format!(
            "{count} match{} in {} ",
            if count == 1 { "" } else { "es" },
            counted(files, "file")
        );
        Span::styled(label, hint_style())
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
        let style = if is_on {
            toggle_on_style()
        } else {
            hint_style()
        };
        let state = if is_on { "on " } else { "off" };
        Line::from(vec![
            Span::styled(format!("  {key:<8}"), key_style()),
            Span::styled(format!(" {label:<2} "), style),
            Span::styled(format!(" {state}  "), hint_style()),
            Span::styled(what, tip_style()),
        ])
    };
    let mut lines = vec![
        Line::styled(" Tips", tips_title_style()),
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
            Span::styled(format!("  {:<8}", "Ctrl+D"), key_style()),
            Span::styled(
                "          the whole project or only this file's folder",
                tip_style(),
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
    let example = |text: &'static str| Line::styled(text, tip_style());
    lines.extend([
        Line::raw(""),
        Line::styled(
            " Regex examples (Rust syntax; no lookarounds or \\1)",
            tips_title_style(),
        ),
        example(r"  fn \w+         a function name       ^\s*//          a line that is a comment"),
        example(r"  colou?r        color or colour       \d{3,}          three digits or more"),
        example(r"  (foo|bar)Id    fooId or barId        \.unwrap\(\)    every .unwrap()"),
    ]);
    if find.replacement().is_some() {
        lines.extend([
            Line::raw(""),
            Line::styled(" Replacing", tips_title_style()),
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
                line.patch_style(selection_style())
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
            search_match_style()
        } else {
            Style::new()
        };
        spans.push(Span::styled(shown.to_string(), style));
        used += 1;
    }
    spans.push(Span::raw(
        " ".repeat(width.saturating_sub(used + location.chars().count())),
    ));
    spans.push(Span::styled(location, hint_style()));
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
                hint_style(),
            )];
            spans.extend(visible_line(buffer.line(line), 0, text_width, &styles).spans);
            let shown = Line::from(spans);
            if line == found.line {
                shown.patch_style(match_line_style())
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
            .filter(|span| span.style == search_match_style())
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(marked, "sum");
    }
}
