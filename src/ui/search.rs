//! The Search Everywhere popup: a tab strip, the query, then the results,
//! each with its icon, its name (matched letters picked out) and its folder in grey.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;
use super::theme::{border_style, dim_hint_style};
use super::{icons, scrolled_to, selection_style};
use crate::popup::{Everywhere, EverywhereTab, QueryInput};
use crate::search::{FileSearch, SearchResult};

fn tab_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.text_bright)
        .bg(p.active_background)
        .add_modifier(Modifier::BOLD)
}
fn match_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its result rows and the first shown.
pub fn render(frame: &mut Frame, everywhere: &Everywhere, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame(frame, area, "");
    let [header, input, separator, rows] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);

    let tab = |label: &'static str, shown: EverywhereTab| {
        let style = if everywhere.tab == shown {
            tab_style()
        } else {
            dim_hint_style()
        };
        Span::styled(format!(" {label} "), style)
    };
    let (tabs, hint) = match everywhere.title {
        Some(title) => (
            Line::from(Span::styled(format!(" {title} "), tab_style())),
            "↑↓ select   ⏎ open   esc close ",
        ),
        None => (
            Line::from(vec![
                tab("Files", EverywhereTab::Files),
                Span::raw(" "),
                tab("Text", EverywhereTab::Text),
            ]),
            "tab switch   ↑↓ select   ⏎ open   esc close ",
        ),
    };
    // the key hint only when it fits beside the tabs
    let room = usize::from(header.width).saturating_sub(tabs.width() + 1);
    frame.render_widget(Paragraph::new(tabs), header);
    if hint.chars().count() <= room {
        frame.render_widget(
            Paragraph::new(Line::styled(hint, dim_hint_style()).right_aligned()),
            header,
        );
    }

    let prompt = format!(" {SEARCH_ICON} ");
    // the query, with the window keeping its cursor in sight
    let (shown_prompt, shown_text, column) = super::input_window(
        usize::from(input.width),
        &prompt,
        everywhere.typed(),
        everywhere.cursor(),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(shown_prompt, dim_hint_style()),
            Span::raw(shown_text),
        ])),
        input,
    );
    let status = match everywhere.tab {
        EverywhereTab::Files => Span::styled(
            format!("{} files ", everywhere.files.file_count()),
            dim_hint_style(),
        ),
        EverywhereTab::Text => super::find::status(&everywhere.text),
    };
    frame.render_widget(Paragraph::new(Line::from(status).right_aligned()), input);
    frame.set_cursor_position((input.x + column, input.y));
    frame.render_widget(
        Paragraph::new("─".repeat(separator.width.into())).style(border_style()),
        separator,
    );
    let top = match everywhere.tab {
        EverywhereTab::Files => render_files(frame, &everywhere.files, rows),
        EverywhereTab::Text if super::find::shows_tips(&everywhere.text) => {
            super::find::render_tips(frame, &everywhere.text, rows);
            0
        }
        EverywhereTab::Text => super::find::render_results(frame, &everywhere.text, rows),
    };
    (rows, top)
}

/// The Files tab's rows; returns the first one shown.
fn render_files(frame: &mut Frame, search: &FileSearch, rows: Rect) -> usize {
    let height: usize = rows.height.into();
    let top = scrolled_to(search.scroll.get(), search.selected(), height);
    search.scroll.set(top);
    if search.results().is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("  Nothing found", dim_hint_style())),
            rows,
        );
        return top;
    }
    let width: usize = rows.width.into();
    let lines: Vec<Line> = search
        .results()
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(row, result)| {
            let line = result_line(result, width);
            if row == search.selected() {
                line.patch_style(selection_style())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    top
}

/// Centred, and near the top.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 3 / 5).clamp(50, 110);
    let height = (screen.height * 3 / 5).clamp(10, 30);
    super::popup_area(screen, width, height, |free| (screen.height / 8).min(free))
}

/// ` <icon> name  folder`, with the matched letters picked out, padded to `width`.
fn result_line(result: &SearchResult, width: usize) -> Line<'static> {
    let path: Vec<char> = result.path.chars().collect();
    let name_start = path
        .iter()
        .rposition(|&c| c == '/')
        .map_or(0, |slash| slash + 1);
    let name: String = path[name_start..].iter().collect();
    let icon = icons::for_file(&name);
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(icon.0, Style::new().fg(icon.1)),
        Span::raw(" "),
    ];
    spans.extend(marked(
        &path,
        name_start..path.len(),
        &result.matched,
        Style::new(),
    ));
    if name_start > 0 {
        spans.push(Span::raw("  "));
        spans.extend(marked(
            &path,
            0..name_start - 1,
            &result.matched,
            dim_hint_style(),
        ));
    }
    let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    spans.push(Span::raw(" ".repeat(width.saturating_sub(used))));
    Line::from(spans)
}

/// The chars of `path` in `range`, one span per char, matched ones in the match style.
fn marked(
    path: &[char],
    range: std::ops::Range<usize>,
    matched: &[usize],
    style: Style,
) -> Vec<Span<'static>> {
    range
        .map(|index| {
            let style = if matched.contains(&index) {
                style.patch(match_style())
            } else {
                style
            };
            Span::styled(path[index].to_string(), style)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popup_is_centred_near_the_top() {
        let area = popup_area(Rect::new(0, 0, 200, 50));
        assert_eq!((area.x, area.y, area.width, area.height), (45, 6, 110, 30));
        let small = popup_area(Rect::new(0, 0, 40, 12));
        assert_eq!((small.width, small.height), (40, 10));
    }

    #[test]
    fn result_lines_put_the_name_first_and_the_folder_after() {
        let result = SearchResult {
            path: "docs/guide.md".to_string(),
            matched: vec![1, 5],
        };
        let line = result_line(&result, 30);
        let text: String = line
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(
            text.starts_with(&format!(
                " {} guide.md  docs ",
                icons::for_file("guide.md").0
            )),
            "{text}"
        );
        let styled = |c: &str| {
            line.spans
                .iter()
                .find(|span| span.content == c)
                .unwrap()
                .style
        };
        assert_eq!(styled("g").fg, match_style().fg);
        assert_eq!(styled("o").fg, match_style().fg);
        assert_eq!(styled("u").fg, None);
    }
}
