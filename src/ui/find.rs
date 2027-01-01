//! The Replace in Files popup: the query with its Cc / W / .* toggles, the replacement, the
//! matching lines (file and line number on the right), the selected match's line before and
//! after, and the
//! popup's keys along the bottom.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::conflicts::Drawn;
use super::diff::{added_style, code_line, removed_style};
use super::search::{
    ClickableKey, NOTHING, PREVIEW_MIN_HEIGHT, ROOMY_HEIGHT, TOGGLES, accent_style, other_scope,
    render_clickable_keys, render_nothing, render_question, tab_style,
};
use super::text_line::{
    Found, line_styles, scrolled_to, search_match_style, selection_style, visible_line,
};
use super::theme::{self, border_style, dim_hint_style as hint_style};
use crate::find_in_files::{Field, FindInFiles, Options, Preview, TextMatch};
use crate::input::Key;
use crate::popup::QueryInput;
use crate::text::{Position, counted};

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
/// Chars shown after a match that is brought into view.
const MATCH_CONTEXT: usize = 8;
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns where its result rows and its keys are.
pub fn render(frame: &mut Frame, find: &FindInFiles, screen: Rect) -> Drawn {
    let area = popup_area(screen);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, query, replacement, rule, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let tab = Span::styled(" Replace in Files ", tab_style());
    let room = usize::from(title.width).saturating_sub(tab.width() + 2);
    frame.render_widget(Paragraph::new(Line::from(vec![Span::raw(" "), tab])), title);
    frame.render_widget(Paragraph::new(scope_and_toggles(find, room)), title);
    render_inputs(frame, find, query, replacement);
    super::search::render_rule(frame, rule);
    let keys = if find.is_confirming {
        let answers = [
            ("Enter", "replace", Key::plain(KeyCode::Enter)),
            ("Esc", "keep them", Key::plain(KeyCode::Esc)),
        ];
        let question = format!("Replace {}?", matches_in_files(find));
        render_question(frame, &question, &answers, footer)
    } else {
        render_clickable_keys(frame, &hints(find), footer)
    };
    if find.matches().is_empty() {
        let is_done = !find.query().is_empty() && find.error().is_none() && !find.is_searching();
        if is_done {
            render_nothing(frame, NOTHING, "There is nothing to replace", body);
        }
        return ((body, 0), keys);
    }
    if body.height < PREVIEW_MIN_HEIGHT {
        return ((body, render_results(frame, find, body)), keys);
    }
    let [results, file_rule, code] = Layout::vertical([
        Constraint::Length(body.height / 2),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(body);
    let top = render_results(frame, find, results);
    render_match(frame, find, file_rule, code);
    ((results, top), keys)
}

fn hints(find: &FindInFiles) -> Vec<ClickableKey> {
    let mut keys = vec![
        ("Tab", "field", Key::plain(KeyCode::Tab)),
        ("Ctrl+R", "replace", Key::ctrl('r')),
        ("Ctrl+A", "all", Key::ctrl('a')),
        ("Enter", "open", Key::plain(KeyCode::Enter)),
    ];
    if let Some(scope) = other_scope(find) {
        keys.push(("Ctrl+D", scope, Key::ctrl('d')));
    }
    for ((name, does), key) in TOGGLES.into_iter().zip(['t', 'e', 'g']) {
        keys.push((name, does, Key::ctrl(key)));
    }
    keys.push(("Esc", "close", Key::plain(KeyCode::Esc)));
    keys
}

/// The selected match's path on `rule`, and the code around it in `area`.
pub(super) fn render_match(frame: &mut Frame, find: &FindInFiles, rule: Rect, area: Rect) {
    let path = find
        .selected_match()
        .map_or("", |found| found.relative.as_str());
    let label = format!("─ {path} ");
    let line = format!(
        "{label}{}",
        "─".repeat(usize::from(rule.width).saturating_sub(label.chars().count()))
    );
    frame.render_widget(Paragraph::new(line).style(border_style()), rule);
    if let (Some(found), Some(preview)) = (find.selected_match(), find.preview()) {
        let after = find.replaced_selection();
        render_code(frame, &preview, Some(found), after.as_deref(), area);
    }
}

/// Most of the screen.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 4 / 5).clamp(60, 160);
    let height = (screen.height * 4 / 5).clamp(14, 50);
    super::popup_frame::popup_area(screen, width, height, |free| free / 2)
}

/// A toggle's name, lit while it is on.
fn chip(label: &str, is_on: bool) -> Span<'static> {
    let style = if is_on {
        toggle_on_style()
    } else {
        hint_style()
    };
    Span::styled(format!(" {label} "), style)
}

/// The search's scope (while it isn't the whole project, cut at its start to `room`) and its
/// Cc / W / .* toggles, at the right edge.
pub(super) fn scope_and_toggles(find: &FindInFiles, room: usize) -> Line<'static> {
    let mut line = toggles(find.options());
    if let Some(scope) = find.directory_scope() {
        // the project's own top folder has no name relative to it
        let scope = if scope.is_empty() { "./".into() } else { scope };
        // the chip's two spaces and the one after it
        let room = room.saturating_sub(line.width() + 3);
        let length = scope.chars().count();
        let shown: String = if length > room {
            let end = scope.chars().skip(length + 1 - room.max(1));
            std::iter::once('…').chain(end).collect()
        } else {
            scope
        };
        line.spans
            .splice(0..0, [chip(&shown, true), Span::raw(" ")]);
    }
    line
}

/// The Cc / W / .* toggles, at the right edge.
fn toggles(options: Options) -> Line<'static> {
    Line::from(vec![
        chip("Cc", options.match_case),
        Span::raw(" "),
        chip("W", options.whole_words),
        Span::raw(" "),
        chip(".*", options.regex),
        Span::raw(" "),
    ])
    .right_aligned()
}

/// The query with what it found, and the replacement below it; the cursor goes to the one
/// keys reach.
fn render_inputs(frame: &mut Frame, find: &FindInFiles, query: Rect, replacement: Rect) {
    let fields = [
        (
            Field::Query,
            SEARCH_ICON,
            find.query(),
            "Type text to find",
            query,
        ),
        (
            Field::Replacement,
            "↳",
            find.replacement().unwrap_or_default(),
            "Type what to put in its place",
            replacement,
        ),
    ];
    for (field, icon, text, hint, area) in fields {
        let has_keys = find.field() == field;
        // the window keeps the cursor in sight
        let cursor = if has_keys { find.cursor() } else { 0 };
        let prompt = format!("  {icon} ");
        let (prompt, shown, column) =
            super::popup_frame::input_window(usize::from(area.width), &prompt, text, cursor);
        let style = if has_keys {
            accent_style()
        } else {
            hint_style()
        };
        let text = if text.is_empty() {
            Span::styled(hint, hint_style())
        } else {
            Span::raw(shown)
        };
        let line = Line::from(vec![Span::styled(prompt, style), text]);
        frame.render_widget(Paragraph::new(line), area);
        if has_keys {
            frame.set_cursor_position((area.x + column, area.y));
        }
    }
    let found = Line::from(status(find)).right_aligned();
    frame.render_widget(Paragraph::new(found), query);
}

/// `12 matches in 3 files`.
fn matches_in_files(find: &FindInFiles) -> String {
    let count = find.matches().len();
    format!(
        "{count} match{} in {}",
        if count == 1 { "" } else { "es" },
        counted(find.files_with_matches(), "file")
    )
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
        let label = format!("{} ", matches_in_files(find));
        Span::styled(label, hint_style())
    }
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
    // a match past the room is brought into it, with a little of what follows
    let end = (found.end + MATCH_CONTEXT).min(chars.len());
    let from = (end + 2).saturating_sub(room).max(indent).min(found.start);
    let mut spans = vec![Span::raw(" ")];
    let mut used = 1;
    if from > indent {
        spans.push(Span::styled("…", hint_style()));
        used += 1;
    }
    for (index, &c) in chars.iter().enumerate().skip(from) {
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

/// A file's code as the editor draws it: around `found`, whose line is marked, or from its top.
/// With `after`, that line is shown as going and `after` as coming in its place.
pub(super) fn render_code(
    frame: &mut Frame,
    preview: &Preview,
    found: Option<&TextMatch>,
    after: Option<&str>,
    area: Rect,
) {
    let buffer = &preview.buffer;
    let height: usize = area.height.into();
    // the file may have become shorter since it was searched
    let top = found.map_or(0, |found| {
        let line = found.line.min(buffer.last_line());
        line.saturating_sub(height / 2)
    });
    let visible = top..buffer.line_count().min(top + height);
    let highlights = preview.syntax.as_ref().map_or_else(Vec::new, |syntax| {
        syntax.highlights(buffer, visible.clone())
    });
    let matched: Vec<_> = found
        .map(|found| {
            let at = |col| Position::new(found.line, col);
            (at(found.start), at(found.end))
        })
        .into_iter()
        .collect();
    let marks = Found {
        matches: &matched,
        current: None,
    };
    let gutter = buffer.line_count().to_string().len() + 3;
    let text_width = usize::from(area.width).saturating_sub(gutter);
    let number = |line: usize, sign: &str| {
        let number = format!("{:>width$} {sign} ", line + 1, width = gutter - 3);
        Span::styled(number, hint_style())
    };
    let lines: Vec<Line> = visible
        .flat_map(|line| {
            let is_found = found.is_some_and(|found| found.line == line);
            let after = after.filter(|_| is_found);
            let styles = line_styles(line, buffer.line_len(line), &highlights, &marks, None);
            let mut spans = vec![number(line, if after.is_some() { "-" } else { " " })];
            spans.extend(visible_line(buffer.line(line), 0, text_width, &styles).spans);
            let mut shown = Line::from(spans);
            if after.is_some() {
                shown.push_span(" ".repeat(usize::from(area.width).saturating_sub(shown.width())));
                shown = shown.patch_style(removed_style());
            } else if is_found {
                shown = shown.patch_style(match_line_style());
            }
            let after = after.map(|text| {
                let mut new = code_line(text, &[], added_style(), &[], 0, text_width);
                new.spans
                    .insert(0, number(line, "+").patch_style(added_style()));
                new
            });
            std::iter::once(shown).chain(after)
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

    #[test]
    fn a_match_far_along_its_line_is_brought_into_view() {
        let text = format!("    {} needle and more text after it", "word ".repeat(20));
        let start = text.find("needle").unwrap();
        let found = TextMatch {
            path: "/p/a.rs".into(),
            relative: "a.rs".to_string(),
            line: 0,
            start,
            end: start + 6,
            text,
        };
        let line = result_line(&found, 40);
        let marked: String = line
            .spans
            .iter()
            .filter(|span| span.style == search_match_style())
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(marked, "needle");
        assert!(line.to_string().starts_with(" …"), "{line}");
        assert_eq!(line.width(), 40);
    }
}
