//! The Search Everywhere popup: a tab strip, the query, then the results, each with its icon,
//! its name (matched letters picked out) and its folder in grey; beside or below them the
//! selected one's code, and the popup's keys along the bottom.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::icons;
use super::project::status_letter;
use super::text_line::{scrolled_to, selection_style};
use super::theme::{self, border_style, dim_hint_style};
use crate::find_in_files::FindInFiles;
use crate::git::{FileStatus, Status as GitStatus};
use crate::input::Key;
use crate::popup::{Everywhere, EverywhereTab, QueryInput};
use crate::search::{FileSearch, Row, SearchResult};
use crate::text::counted;

/// The shown tab: bright over an accent line, as the editor's own tabs.
pub(super) fn tab_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.text_bright)
        .underline_color(p.link)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}
pub(super) fn match_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
/// What stands out in the frame: the search icon, the selected row's bar, the footer's keys.
pub(super) fn accent_style() -> Style {
    Style::new().fg(theme::active().link)
}
/// A section's title, as on the start screen.
pub(super) fn title_style() -> Style {
    Style::new()
        .fg(theme::active().foreground)
        .add_modifier(Modifier::BOLD)
}
pub(super) const NOTHING: &str = "Nothing found";
const SEARCH_ICON: &str = "\u{f002}";
pub(super) const SELECTED_BAR: &str = "▌";
/// Columns the popup needs inside for the list and a preview beside it.
const PREVIEW_MIN_WIDTH: u16 = 80;
/// Rows the popup needs inside for a blank one under its tabs.
pub(super) const ROOMY_HEIGHT: u16 = 10;
/// Rows the Text tab needs for the matches and the code around one below them.
pub(super) const PREVIEW_MIN_HEIGHT: u16 = 11;

/// Draws the popup over `screen`; returns the area of its result rows and the first shown.
pub fn render(
    frame: &mut Frame,
    everywhere: &Everywhere,
    git: Option<&GitStatus>,
    screen: Rect,
) -> (Rect, usize) {
    let area = popup_area(screen);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    // the tabs stand apart from the query, unless every row is needed for results
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [header, _, input, separator, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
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
    let tabs = match everywhere.title {
        Some(title) => vec![
            Span::raw(" "),
            Span::styled(format!(" {title} "), tab_style()),
        ],
        None => vec![
            Span::raw(" "),
            tab("Files", EverywhereTab::Files),
            Span::raw(" "),
            tab("Text", EverywhereTab::Text),
        ],
    };
    let tabs = Line::from(tabs);
    let tabs_width = tabs.width();
    frame.render_widget(Paragraph::new(tabs), header);
    if everywhere.tab == EverywhereTab::Text {
        let room = usize::from(header.width).saturating_sub(tabs_width + 1);
        let state = super::find::scope_and_toggles(&everywhere.text, room);
        frame.render_widget(Paragraph::new(state), header);
    }

    render_input(frame, everywhere, input);
    render_rule(frame, separator);
    render_keys(frame, &keys(everywhere), footer);
    match everywhere.tab {
        EverywhereTab::Files => render_files(frame, &everywhere.files, git, body),
        EverywhereTab::Text => render_text(frame, everywhere, body),
    }
}

pub(super) fn render_rule(frame: &mut Frame, area: Rect) {
    let rule = "─".repeat(area.width.into());
    frame.render_widget(Paragraph::new(rule).style(border_style()), area);
}

/// What is typed (`hint` until then), with `status` at the right.
pub(super) fn render_query(
    frame: &mut Frame,
    popup: &impl QueryInput,
    hint: &'static str,
    status: Span<'static>,
    area: Rect,
) {
    render_field(frame, SEARCH_ICON, popup, hint, status, area);
}

/// As `render_query`, for a text that isn't searched for: `icon` says what it is.
pub(super) fn render_field(
    frame: &mut Frame,
    icon: &str,
    popup: &impl QueryInput,
    hint: &'static str,
    status: Span<'static>,
    area: Rect,
) {
    let prompt = format!("  {icon} ");
    // the query, with the window keeping its cursor in sight
    let (shown_prompt, shown_text, column) = super::popup_frame::input_window(
        usize::from(area.width),
        &prompt,
        popup.typed(),
        popup.cursor(),
    );
    let query = if popup.typed().is_empty() {
        Span::styled(hint, dim_hint_style())
    } else {
        Span::raw(shown_text)
    };
    let line = Line::from(vec![Span::styled(shown_prompt, accent_style()), query]);
    frame.render_widget(Paragraph::new(line), area);
    frame.render_widget(Paragraph::new(Line::from(status).right_aligned()), area);
    frame.set_cursor_position((area.x + column, area.y));
}

/// `137 files`, or `24 of 137 files` while something is typed.
pub(super) fn found_of(found: usize, all: usize, what: &str, is_narrowed: bool) -> Span<'static> {
    let all = counted(all, what);
    let label = if is_narrowed {
        format!("{found} of {all} ")
    } else {
        format!("{all} ")
    };
    Span::styled(label, dim_hint_style())
}

fn render_input(frame: &mut Frame, everywhere: &Everywhere, area: Rect) {
    let hint = match everywhere.tab {
        EverywhereTab::Files => "Type a file's name",
        EverywhereTab::Text => "Type text to find",
    };
    let status = match everywhere.tab {
        EverywhereTab::Files if everywhere.files.is_listing() => Span::raw(""),
        EverywhereTab::Files => {
            let files = &everywhere.files;
            let is_narrowed = !files.typed().is_empty();
            found_of(
                files.results().len(),
                files.file_count(),
                "file",
                is_narrowed,
            )
        }
        EverywhereTab::Text => super::find::status(&everywhere.text),
    };
    render_query(frame, everywhere, hint, status, area);
}

/// A key and what it does, for a popup's bottom row.
pub(super) type KeyHint = (&'static str, &'static str);
pub(super) const OPEN: KeyHint = ("Enter", "open");
pub(super) const SELECT: KeyHint = ("↑↓", "select");
pub(super) const CLOSE: KeyHint = ("Esc", "close");
pub(super) const TOGGLES: [KeyHint; 3] =
    [("Ctrl+T", "case"), ("Ctrl+E", "word"), ("Ctrl+G", "regex")];

/// The keys that work in Search Everywhere now.
fn keys(everywhere: &Everywhere) -> Vec<KeyHint> {
    let mut keys = vec![OPEN];
    match (everywhere.title, everywhere.tab) {
        (Some(_), _) => {}
        (None, EverywhereTab::Files) => keys.push(("Tab", "text")),
        (None, EverywhereTab::Text) => {
            keys.push(("Tab", "files"));
            if let Some(scope) = other_scope(&everywhere.text) {
                keys.push(("Ctrl+D", scope));
            }
            keys.extend(TOGGLES);
        }
    }
    // the ones anyone would guess go first when there is no room
    keys.extend([CLOSE, SELECT]);
    keys
}

/// What `Ctrl+D` would search instead, if there is a choice.
pub(super) fn other_scope(find: &FindInFiles) -> Option<&'static str> {
    find.has_directory().then(|| match find.directory_scope() {
        Some(_) => "project",
        None if find.is_file_scope() => "file",
        None => "folder",
    })
}

/// A popup's keys along its bottom, as many as fit; returns where each of those is.
pub(super) fn render_keys(frame: &mut Frame, keys: &[KeyHint], area: Rect) -> Vec<Rect> {
    let mut spans = Vec::new();
    let mut drawn = Vec::new();
    let mut used = 0;
    for (key, label) in keys {
        let entry = [
            Span::styled(format!(" {key} "), accent_style()),
            Span::styled(format!("{label} "), dim_hint_style()),
        ];
        let width = entry.iter().map(Span::width).sum::<usize>();
        if used + width > usize::from(area.width) {
            break;
        }
        drawn.push(Rect::new(area.x + used as u16, area.y, width as u16, 1));
        used += width;
        spans.extend(entry);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    drawn
}

/// A key along the bottom: as written, what it does, and the key a click on it presses.
pub(super) type ClickableKey = (&'static str, &'static str, Key);

/// `render_keys`, with the key a click on each one presses.
pub(super) fn render_clickable_keys(
    frame: &mut Frame,
    keys: &[ClickableKey],
    area: Rect,
) -> Vec<(Rect, Key)> {
    let hints: Vec<KeyHint> = keys.iter().map(|&(name, does, _)| (name, does)).collect();
    render_keys(frame, &hints, area)
        .into_iter()
        .zip(keys.iter().map(|&(_, _, key)| key))
        .collect()
}

/// A question in place of the keys, and those that answer it.
pub(super) fn render_question(
    frame: &mut Frame,
    question: &str,
    keys: &[ClickableKey],
    area: Rect,
) -> Vec<(Rect, Key)> {
    let question = Line::styled(format!(" {question}  "), super::branches::danger_style());
    let [text, rest] = Layout::horizontal([
        Constraint::Length(question.width() as u16),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(question), text);
    render_clickable_keys(frame, keys, rest)
}

/// The Text tab: the matches, and the code around the selected one below them when there is
/// room; nothing before anything is typed.
fn render_text(frame: &mut Frame, everywhere: &Everywhere, area: Rect) -> (Rect, usize) {
    let find = &everywhere.text;
    if find.matches().is_empty() {
        let is_done = !find.query().is_empty() && find.error().is_none() && !find.is_searching();
        if is_done {
            render_nothing(frame, NOTHING, "Tab searches the files' names", area);
        }
        return (area, 0);
    }
    if area.height < PREVIEW_MIN_HEIGHT {
        return (area, super::find::render_results(frame, find, area));
    }
    let [rows, rule, code] = Layout::vertical([
        Constraint::Length(area.height / 2),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    let top = super::find::render_results(frame, find, rows);
    super::find::render_match(frame, find, rule, code);
    (rows, top)
}

/// An empty list: what it lacks, and a hint under it.
pub(super) fn render_nothing(
    frame: &mut Frame,
    title: &'static str,
    hint: &'static str,
    area: Rect,
) {
    let lines = vec![
        Line::raw(""),
        Line::styled(format!("  {title}"), title_style()),
        Line::styled(format!("  {hint}"), dim_hint_style()),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

/// The Files tab: the list, and the selected file beside it when there is room.
fn render_files(
    frame: &mut Frame,
    search: &FileSearch,
    git: Option<&GitStatus>,
    area: Rect,
) -> (Rect, usize) {
    if search.results().is_empty() {
        let what = if search.is_listing() {
            "Listing the files…"
        } else {
            NOTHING
        };
        render_nothing(frame, what, "Tab searches the files' text", area);
        return (area, 0);
    }
    if area.width < PREVIEW_MIN_WIDTH {
        return (area, render_list(frame, search, git, area));
    }
    let [list, divider, preview] = Layout::horizontal([
        Constraint::Length(area.width * 9 / 20),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    let line = vec![Line::raw("│"); divider.height.into()];
    frame.render_widget(Paragraph::new(line).style(border_style()), divider);
    render_file(frame, search, preview);
    (list, render_list(frame, search, git, list))
}

/// The selected file: its name and length, then its first lines.
fn render_file(frame: &mut Frame, search: &FileSearch, area: Rect) {
    let Some(path) = search.selected_path() else {
        return;
    };
    let [title, code] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let icon = icons::for_file(&name);
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled(icon.0, Style::new().fg(icon.1)),
        Span::styled(format!(" {name}"), title_style()),
    ]);
    let room = usize::from(title.width).saturating_sub(line.width());
    frame.render_widget(Paragraph::new(line), title);
    match search.preview() {
        Some(Ok(preview)) => {
            let length = format!("{} ", counted(preview.buffer.line_count(), "line"));
            if length.len() < room {
                let length = Line::styled(length, dim_hint_style()).right_aligned();
                frame.render_widget(Paragraph::new(length), title);
            }
            super::find::render_code(frame, &preview, None, None, code);
        }
        Some(Err(reason)) => {
            let reason = Line::styled(format!(" {reason}"), dim_hint_style());
            frame.render_widget(Paragraph::new(reason), code);
        }
        None => {}
    }
}

/// The list's rows; returns the first one shown.
fn render_list(
    frame: &mut Frame,
    search: &FileSearch,
    git: Option<&GitStatus>,
    area: Rect,
) -> usize {
    let height: usize = area.height.into();
    let rows = search.rows();
    let selected = rows
        .iter()
        .position(|row| *row == Row::Result(search.selected()))
        .unwrap_or(0);
    // the first result brings its section's title along
    let top = if search.selected() == 0 {
        0
    } else {
        scrolled_to(search.scroll.get(), selected, height)
    };
    search.scroll.set(top);
    let width: usize = area.width.into();
    let lines: Vec<Line> = rows
        .iter()
        .skip(top)
        .take(height)
        .map(|row| match *row {
            Row::Title(title) => Line::styled(format!(" {title}"), title_style()),
            Row::Blank => Line::raw(""),
            Row::Result(index) => {
                let result = &search.results()[index];
                let status = git.and_then(|git| git.of(&search.full_path(result)));
                let line = result_line(result, status, index == search.selected(), width);
                if index == search.selected() {
                    line.patch_style(selection_style())
                } else {
                    line
                }
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
    top
}

/// Centred, and near the top.
pub(super) fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 4 / 5).clamp(50, 140);
    let height = (screen.height * 7 / 10).clamp(10, 36);
    super::popup_frame::popup_area(screen, width, height, |free| (screen.height / 8).min(free))
}

/// ` <icon> name  folder   M`, with the matched letters picked out, padded to `width`: the
/// name in its git colour, a long folder cut at its start.
fn result_line(
    result: &SearchResult,
    status: Option<FileStatus>,
    is_selected: bool,
    width: usize,
) -> Line<'static> {
    let path: Vec<char> = result.path.chars().collect();
    let name_start = path
        .iter()
        .rposition(|&c| c == '/')
        .map_or(0, |slash| slash + 1);
    let name: String = path[name_start..].iter().collect();
    let icon = icons::for_file(&name);
    let status_style = status.map_or_else(Style::new, |status| {
        Style::new().fg(theme::git_color(status))
    });
    let end = status
        .and_then(status_letter)
        .map_or_else(String::new, |letter| format!(" {letter} "));
    let room = width.saturating_sub(end.width());
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut spans = vec![
        Span::styled(bar, accent_style()),
        Span::raw(" "),
        Span::styled(icon.0, Style::new().fg(icon.1)),
        Span::raw(" "),
    ];
    let used = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
    let name_end = path
        .len()
        .min(name_start + room.saturating_sub(used(&spans)));
    spans.extend(marked(
        &path,
        name_start..name_end,
        &result.matched,
        status_style,
    ));
    let left = room.saturating_sub(used(&spans) + 2);
    if name_start > 0 && left > 1 {
        spans.push(Span::raw("  "));
        let folder = name_start - 1;
        let from = if folder > left { folder + 1 - left } else { 0 };
        if from > 0 {
            spans.push(Span::styled("…", dim_hint_style()));
        }
        spans.extend(marked(
            &path,
            from..folder,
            &result.matched,
            dim_hint_style(),
        ));
    }
    spans.push(Span::raw(" ".repeat(room.saturating_sub(used(&spans)))));
    spans.push(Span::styled(end, status_style));
    Line::from(spans)
}

/// The chars of `text` in `range`, one span per char, matched ones in the match style.
pub(super) fn marked(
    text: &[char],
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
            Span::styled(text[index].to_string(), style)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popup_is_centred_near_the_top() {
        let area = popup_area(Rect::new(0, 0, 200, 50));
        assert_eq!((area.x, area.y, area.width, area.height), (30, 6, 140, 35));
        let small = popup_area(Rect::new(0, 0, 40, 12));
        assert_eq!((small.width, small.height), (40, 10));
    }

    #[test]
    fn result_lines_put_the_name_first_and_the_folder_after() {
        let result = SearchResult {
            path: "docs/guide.md".to_string(),
            matched: vec![1, 5],
        };
        let line = result_line(&result, None, false, 30);
        let text: String = line
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(
            text.starts_with(&format!(
                "  {} guide.md  docs ",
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

    #[test]
    fn a_result_keeps_its_width_its_status_and_the_end_of_a_long_folder() {
        let result = SearchResult {
            path: "a/very/long/way/down/to/file.rs".to_string(),
            matched: vec![],
        };
        let line = result_line(&result, Some(FileStatus::Modified), true, 26);
        let text = line.to_string();
        assert_eq!(line.width(), 26, "{text}");
        assert!(text.starts_with(SELECTED_BAR), "{text}");
        assert!(text.contains("file.rs  …"), "{text}");
        assert!(text.contains("to  M ") || text.contains("to M "), "{text}");
        let name = line.spans.iter().find(|span| span.content == "f").unwrap();
        assert_eq!(name.style.fg, Some(theme::git_color(FileStatus::Modified)));
        // however narrow, a name is cut rather than the row grown
        assert_eq!(result_line(&result, None, false, 8).width(), 8);
    }
}
