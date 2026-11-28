//! The Search Everywhere popup: a tab strip, the query, then the results,
//! each with its icon, its name (matched letters picked out) and its folder in grey.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::{SELECTION_STYLE, icons, scrolled_to};
use crate::popup::{Everywhere, EverywhereTab};
use crate::search::{FileSearch, SearchResult};

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const TAB_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xdf, 0xe1, 0xe5))
    .bg(Color::Rgb(0x4e, 0x52, 0x54))
    .add_modifier(Modifier::BOLD);
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x6f, 0x73, 0x7a));
const MATCH_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const SEARCH_ICON: &str = "\u{f002}";

/// Draws the popup over `screen`; returns the area of its result rows and the first shown.
pub fn render(frame: &mut Frame, everywhere: &Everywhere, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [header, input, separator, rows] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);

    let tab = |label: &'static str, shown: EverywhereTab| {
        let style = if everywhere.tab == shown {
            TAB_STYLE
        } else {
            HINT_STYLE
        };
        Span::styled(format!(" {label} "), style)
    };
    let tabs = Line::from(vec![
        tab("Files", EverywhereTab::Files),
        Span::raw(" "),
        tab("Text", EverywhereTab::Text),
    ]);
    let hint = "tab switch   ↑↓ select   ⏎ open   esc close ";
    // the key hint only when it fits beside the tabs
    let room = usize::from(header.width).saturating_sub(tabs.width() + 1);
    frame.render_widget(Paragraph::new(tabs), header);
    if hint.chars().count() <= room {
        frame.render_widget(
            Paragraph::new(Line::styled(hint, HINT_STYLE).right_aligned()),
            header,
        );
    }

    let prompt = format!(" {SEARCH_ICON} ");
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt.clone(), HINT_STYLE),
            Span::raw(everywhere.query()),
        ])),
        input,
    );
    let status = match everywhere.tab {
        EverywhereTab::Files => Span::styled(
            format!("{} files ", everywhere.files.file_count()),
            HINT_STYLE,
        ),
        EverywhereTab::Text => super::find::status(&everywhere.text),
    };
    frame.render_widget(Paragraph::new(Line::from(status).right_aligned()), input);
    let typed = prompt.chars().count() + everywhere.query().chars().count();
    let cursor_x = input.x + (typed as u16).min(input.width.saturating_sub(1));
    frame.set_cursor_position((cursor_x, input.y));
    frame.render_widget(
        Paragraph::new("─".repeat(separator.width.into())).style(BORDER_STYLE),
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
            Paragraph::new(Line::styled("  Nothing found", HINT_STYLE)),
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
                line.patch_style(SELECTION_STYLE)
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
    let width = (screen.width * 3 / 5).clamp(50, 110).min(screen.width);
    let height = (screen.height * 3 / 5).clamp(10, 30).min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height / 8).min(screen.height - height);
    Rect::new(x, y, width, height)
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
            HINT_STYLE,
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
                style.patch(MATCH_STYLE)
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
        assert_eq!(styled("g").fg, MATCH_STYLE.fg);
        assert_eq!(styled("o").fg, MATCH_STYLE.fg);
        assert_eq!(styled("u").fg, None);
    }
}
