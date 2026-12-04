//! The Commit dialog: changed files with checkboxes in two groups, the
//! message box, then Amend and Commit; drawn over everything else.

use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::diff::{ADDED_STYLE, LINE_NUMBER_STYLE, REMOVED_STYLE, code_line};
use super::project::{SEPARATOR_STYLE, UNFOCUSED_SELECTION_STYLE};
use super::{SELECTION_STYLE, icons, scrolled_to, selected_cols, theme};
use crate::commit::{CommitPanel, DisplayRow, Tick};
use crate::git::{Change, DiffLine, DiffLineKind, FileStatus};

/// Lines the message box takes.
const MESSAGE_HEIGHT: u16 = 6;
/// Columns the file list and message take; the diff gets the rest.
const LEFT_MIN_WIDTH: u16 = 34;
const LEFT_MAX_WIDTH: u16 = 60;
const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const GROUP_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const CURRENT_CHUNK_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const BUTTON_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xff, 0xff))
    .bg(Color::Rgb(0x36, 0x58, 0x80))
    .add_modifier(Modifier::BOLD);

/// The dialog as drawn.
#[derive(Clone, Copy)]
pub struct CommitView<'a> {
    pub panel: &'a CommitPanel,
    pub has_focus: bool,
}

/// Where the dialog was drawn, for the mouse.
pub struct Drawn {
    /// The whole dialog: a click outside closes it.
    pub area: Rect,
    /// The file list, and the clickable hit each of its lines is (group titles none).
    pub rows: Rect,
    pub hits: Vec<Option<Hit>>,
    /// The diff's lines, and the first shown; None while there is no diff.
    pub diff: Option<(Rect, usize)>,
}

/// A clickable line of the file list.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// The display row it is.
    pub row: usize,
    /// The row's tick column (its checkbox), from the list's left edge.
    pub tick: Option<(u16, u16)>,
}

/// The diff's tick column ends here: a click left of it (on its `[x]`) ticks that line.
pub const TICK_END: u16 = 6;

/// Draws the dialog over `screen`.
pub fn render(frame: &mut Frame, view: CommitView, screen: Rect) -> Drawn {
    let area = popup_area(screen);
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(SEPARATOR_STYLE)
        .title(Span::styled(" Commit ", GROUP_STYLE))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    // the files and message on the left, the selected file's diff on the right
    let left_width = (inner.width * 2 / 5).clamp(LEFT_MIN_WIDTH, LEFT_MAX_WIDTH);
    let [left, divider, diff] = Layout::horizontal([
        Constraint::Length(left_width),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);
    let line = vec![Line::raw("│"); divider.height.into()];
    frame.render_widget(Paragraph::new(line).style(SEPARATOR_STYLE), divider);
    let diff = render_diff(frame, view.panel, diff);
    let [rows, rule, message, button_rule, buttons] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(MESSAGE_HEIGHT),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(left);
    let hits = render_rows(frame, view, rows);
    for area in [rule, button_rule] {
        let line = "─".repeat(area.width.into());
        frame.render_widget(Paragraph::new(line).style(SEPARATOR_STYLE), area);
    }
    render_message(frame, view, message);
    render_buttons(frame, view.panel, buttons);
    Drawn {
        area,
        rows,
        hits,
        diff,
    }
}

/// Centred, a little above the middle: most of the screen, for the list and the diff.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 9 / 10).clamp(60, 200).min(screen.width);
    let height = (screen.height * 8 / 10).clamp(16, 60).min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height - height) / 3;
    Rect::new(x, y, width, height)
}

/// The two groups, Changes and Unversioned Files, their files under their folders, each file
/// with its checkbox; returns the clickable hit each shown line is (group titles none).
fn render_rows(frame: &mut Frame, view: CommitView, area: Rect) -> Vec<Option<Hit>> {
    let panel = view.panel;
    let tracked = panel.tracked_count();
    if panel.rows().is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(" No changes", HINT_STYLE)),
            area,
        );
        return Vec::new();
    }
    let untracked = panel.rows().len() - tracked;
    let files = |count: usize| if count == 1 { "file" } else { "files" };
    let title = |name: &str, count: usize| {
        Line::from(vec![
            Span::styled(format!(" ▾ {name} "), GROUP_STYLE),
            Span::styled(format!("{count} {}", files(count)), HINT_STYLE),
        ])
    };
    // each shown line, and the hit it is (group titles are none)
    let mut lines: Vec<(Line, Option<Hit>)> = Vec::new();
    for (index, row) in panel.display().iter().enumerate() {
        if index == 0 && tracked > 0 {
            lines.push((title("Changes", tracked), None));
        }
        if index == panel.tracked_display() && untracked > 0 {
            lines.push((title("Unversioned Files", untracked), None));
        }
        match row {
            DisplayRow::Folder {
                name,
                depth,
                is_open,
                count,
                ..
            } => {
                // the title's tick column lines up with a file's at this depth
                let start = (depth * 2 + 3) as u16;
                lines.push((
                    folder_line(
                        *depth,
                        *is_open,
                        tick_text(panel.folder_tick(index)),
                        name,
                        *count,
                    ),
                    Some(Hit {
                        row: index,
                        tick: Some((start, start + 3)),
                    }),
                ));
            }
            DisplayRow::File { index: file, depth } => {
                // the tick column: after the row's indent and its three spaces, `[x]` wide
                let start = (depth * 2 + 3) as u16;
                lines.push((
                    file_line(view, &panel.rows()[*file], *depth),
                    Some(Hit {
                        row: index,
                        tick: Some((start, start + 3)),
                    }),
                ));
            }
        }
    }
    let height = area.height.into();
    let selected_line = lines
        .iter()
        .position(|(_, hit)| hit.is_some_and(|hit| hit.row == panel.selected()))
        .unwrap_or(0);
    let top = scrolled_to(panel.scroll.get(), selected_line, height);
    panel.scroll.set(top);
    let selection = if view.has_focus && !panel.is_editing_message() {
        SELECTION_STYLE
    } else {
        UNFOCUSED_SELECTION_STYLE
    };
    let width: usize = area.width.into();
    let hits = lines
        .iter()
        .skip(top)
        .take(height)
        .map(|(_, hit)| *hit)
        .collect();
    let shown: Vec<Line> = lines
        .into_iter()
        .skip(top)
        .take(height)
        .map(|(line, hit)| {
            if !hit.is_some_and(|hit| hit.row == panel.selected()) {
                return line;
            }
            // highlighted across the whole tool window
            let padding = width.saturating_sub(line.width());
            let mut line = line;
            line.spans.push(Span::raw(" ".repeat(padding)));
            line.patch_style(selection)
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), area);
    hits
}

/// `[x]`, `[-]` or `[ ]` for how much of something goes into the commit.
fn tick_text(tick: Tick) -> &'static str {
    match tick {
        Tick::All => "[x]",
        Tick::Some => "[-]",
        Tick::None => "[ ]",
    }
}

/// `▾ [x] docs/` open or `▸ [ ] docs/` closed: how much of the folder goes into the commit,
/// its name in bold and how many files it holds.
fn folder_line(depth: usize, is_open: bool, tick: &str, name: &str, count: usize) -> Line<'static> {
    let indent = "  ".repeat(depth);
    let arrow = if is_open { '▾' } else { '▸' };
    let files = if count == 1 { "file" } else { "files" };
    Line::from(vec![
        Span::raw(format!("{indent} {arrow} {tick} ")),
        Span::styled(format!("{name}/"), GROUP_STYLE),
        Span::styled(format!(" {count} {files}"), HINT_STYLE),
    ])
}

/// `[x]`, the icon and the name in its git colour, indented under its folder's title.
fn file_line(view: CommitView, change: &Change, depth: usize) -> Line<'static> {
    let name = change
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let tick = if view.panel.is_partial(&change.path) {
        "[-]"
    } else if view.panel.is_checked(&change.path) {
        "[x]"
    } else {
        "[ ]"
    };
    let icon = icons::for_file(&name);
    let indent = "  ".repeat(depth);
    Line::from(vec![
        Span::raw(format!("{indent}   {tick} ")),
        Span::styled(icon.0, Style::new().fg(icon.1)),
        Span::styled(
            format!(" {name}"),
            Style::new().fg(theme::git_color(change.status)),
        ),
    ])
}

/// The message box: its text, scrolled to keep the cursor in view, with the selection; while
/// it is being edited, the cursor and the box's vim mode; a hint while it is empty.
fn render_message(frame: &mut Frame, view: CommitView, area: Rect) {
    let panel = view.panel;
    let editor = panel.message_box().editor();
    let buffer = editor.buffer();
    let is_typing = view.has_focus && panel.is_editing_message();
    let is_empty = buffer.line_count() == 1 && buffer.line_len(0) == 0;
    if is_empty && !is_typing {
        let hint = " Commit message (Tab to type)";
        frame.render_widget(Paragraph::new(Span::styled(hint, HINT_STYLE)), area);
        return;
    }
    let height = usize::from(area.height);
    let cursor = editor.cursor().pos;
    let first = (cursor.line + 1).saturating_sub(height);
    let selection = editor.selection().filter(|_| is_typing);
    let shown: Vec<Line> = (first..buffer.line_count().min(first + height))
        .map(|line| {
            let len = buffer.line_len(line);
            let selected = selection.and_then(|range| selected_cols(range, line, len));
            let is_selected =
                |col: usize| selected.as_ref().is_some_and(|cols| cols.contains(&col));
            let mut spans = vec![Span::raw(" ")];
            for (col, c) in buffer.line(line).chars().take(len).enumerate() {
                let style = if is_selected(col) {
                    SELECTION_STYLE
                } else {
                    Style::new()
                };
                spans.push(Span::styled(c.to_string(), style));
            }
            // a selected line break shows as one cell
            if is_selected(len) {
                spans.push(Span::styled(" ", SELECTION_STYLE));
            }
            Line::from(spans)
        })
        .collect();
    let last_width = shown.last().map_or(0, Line::width);
    frame.render_widget(Paragraph::new(shown), area);
    if !is_typing {
        return;
    }
    // the box's mode in its bottom right corner, where the text leaves room
    let mode = format!("{} ", editor.mode().label());
    let bottom = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let is_bottom_line_shown = buffer.line_count() - first >= height;
    let room = if is_bottom_line_shown {
        usize::from(area.width).saturating_sub(last_width + 1)
    } else {
        area.width.into()
    };
    if mode.len() <= room {
        frame.render_widget(
            Paragraph::new(Line::styled(mode, HINT_STYLE).right_aligned()),
            bottom,
        );
    }
    let row = (cursor.line - first) as u16;
    let column = (1 + cursor.col).min(usize::from(area.width) - 1) as u16;
    frame.set_cursor_position((area.x + column, area.y + row));
}

/// The selected file's diff: its name and counts, then the lines with their old and new
/// numbers, added ones on green and removed ones on grey.
fn render_diff(frame: &mut Frame, panel: &CommitPanel, area: Rect) -> Option<(Rect, usize)> {
    let [title, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let Some(preview) = panel.preview() else {
        frame.render_widget(
            Paragraph::new(Span::styled(" No file selected", HINT_STYLE)),
            body,
        );
        return None;
    };
    let name = preview
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let lines = match &preview.lines {
        Ok(lines) => lines,
        Err(reason) => {
            frame.render_widget(
                Paragraph::new(Span::styled(format!(" {name}"), GROUP_STYLE)),
                title,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(format!(" {reason}"), HINT_STYLE)),
                body,
            );
            return None;
        }
    };
    let count = |kind| lines.iter().filter(|line| line.kind == kind).count();
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {name}  "), GROUP_STYLE),
            Span::styled(
                format!("+{}", count(DiffLineKind::Added)),
                Style::new().fg(theme::git_color(FileStatus::Added)),
            ),
            Span::raw(" "),
            Span::styled(format!("-{}", count(DiffLineKind::Removed)), HINT_STYLE),
            Span::styled(
                "   ]c [c change  J K line  x X tick  d roll back  Ctrl+D/U scroll",
                HINT_STYLE,
            ),
        ])),
        title,
    );
    // keep the scroll inside the diff, and the current line in view
    let height = usize::from(body.height);
    let mut top = panel
        .preview_top
        .get()
        .min(lines.len().saturating_sub(height));
    if let Some(cursor) = panel.current_line() {
        top = top.min(cursor).max((cursor + 1).saturating_sub(height));
    }
    panel.preview_top.set(top);
    let largest = lines
        .iter()
        .filter_map(|line| line.old.max(line.new))
        .max()
        .unwrap_or(1);
    let digits = largest.to_string().len();
    let width = usize::from(body.width);
    let shown: Vec<Line> = lines
        .iter()
        .skip(top)
        .take(height)
        .enumerate()
        .map(|(index, line)| {
            let highlights = preview
                .highlights
                .get(top + index)
                .map_or(&[][..], Vec::as_slice);
            let line_index = top + index;
            let mark = line_mark(panel, lines, line_index);
            let is_taken = panel.is_line_taken(&preview.path, line);
            diff_line(line, highlights, &mark, is_taken, digits, width)
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), body);
    Some((body, top))
}

/// ` old new │ text`, padded so the background fills the row.
fn diff_line(
    line: &DiffLine,
    highlights: &[(Range<usize>, String)],
    mark: &str,
    is_taken: bool,
    digits: usize,
    width: usize,
) -> Line<'static> {
    if line.kind == DiffLineKind::Gap {
        return Line::styled(
            format!("{mark} {:>digits$}  {:>digits$} ⋯", "", ""),
            HINT_STYLE,
        );
    }
    let number = |number: Option<usize>| number.map_or_else(String::new, |n| n.to_string());
    let numbers = format!(
        " {:>digits$} {:>digits$} ",
        number(line.old),
        number(line.new)
    );
    let (sign, background) = match line.kind {
        // a change left out of the commit loses its colour
        _ if !is_taken => (
            if line.kind == DiffLineKind::Added {
                "+ "
            } else {
                "- "
            },
            Style::new(),
        ),
        DiffLineKind::Added => ("+ ", ADDED_STYLE),
        DiffLineKind::Removed => ("- ", REMOVED_STYLE),
        _ => ("  ", Style::new()),
    };
    let mark_style = if mark.starts_with('»') {
        CURRENT_CHUNK_STYLE
    } else {
        HINT_STYLE
    };
    let lead = mark.chars().count() + numbers.chars().count() + sign.chars().count();
    let mut code = code_line(
        &line.text,
        highlights,
        background,
        &[],
        width.saturating_sub(lead),
    );
    code.spans.insert(0, Span::styled(sign, background));
    code.spans.insert(
        0,
        Span::styled(numbers, LINE_NUMBER_STYLE.patch(background)),
    );
    code.spans
        .insert(0, Span::styled(mark.to_string(), mark_style));
    code
}

/// The column before a diff line: `»` on the current line, and on a change's first line how
/// much of it is ticked (`[x]`, `[-]`, `[ ]`); blank elsewhere. A click on it ticks the line.
fn line_mark(panel: &CommitPanel, lines: &[DiffLine], index: usize) -> String {
    let Some(block) = lines[index].block else {
        return "    ".to_string();
    };
    let pointer = if panel.current_line() == Some(index) {
        "»"
    } else {
        " "
    };
    let is_first = index == 0 || lines[index - 1].block != Some(block);
    if !is_first {
        return format!("{pointer}   ");
    }
    let tick = match panel.block_tick(block) {
        Tick::All => "[x]",
        Tick::Some => "[-]",
        Tick::None => "[ ]",
    };
    format!("{pointer}{tick}")
}

/// `[x] Amend` and the Commit button, with their keys.
fn render_buttons(frame: &mut Frame, panel: &CommitPanel, area: Rect) {
    let amend = if panel.is_amend() { "[x]" } else { "[ ]" };
    let with_keys = Line::from(vec![
        Span::raw(format!(" {amend} Amend ")),
        Span::styled("Ctrl+A  ", HINT_STYLE),
        Span::styled(" Commit ", BUTTON_STYLE),
        Span::styled(" Ctrl+C  ", HINT_STYLE),
        Span::styled(" & Push ", BUTTON_STYLE),
        Span::styled(" Ctrl+P", HINT_STYLE),
    ]);
    // a narrow dialog keeps the buttons and leaves out their keys
    let line = if with_keys.width() <= usize::from(area.width) {
        with_keys
    } else {
        Line::from(vec![
            Span::raw(format!(" {amend} Amend  ")),
            Span::styled(" Commit ", BUTTON_STYLE),
            Span::raw(" "),
            Span::styled(" & Push ", BUTTON_STYLE),
        ])
    };
    frame.render_widget(Paragraph::new(line), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_lines_keep_their_background_under_syntax_colours() {
        let line = DiffLine {
            kind: DiffLineKind::Added,
            old: None,
            new: Some(7),
            text: "fn\tx".to_string(),
            block: Some(0),
        };
        let highlights = [(0..2, "keyword".to_string())];
        let drawn = diff_line(&line, &highlights, " [x]", true, 2, 24);
        let text: String = drawn
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(text, " [x]     7 + fn  x      ");
        let keyword = drawn
            .spans
            .iter()
            .find(|span| span.content == "fn")
            .unwrap();
        assert_eq!(keyword.style.bg, ADDED_STYLE.bg);
        assert_eq!(keyword.style.fg, theme::style_for("keyword").fg);
        assert!(
            drawn
                .spans
                .iter()
                .skip(1)
                .all(|span| span.style.bg == ADDED_STYLE.bg)
        );
        let left_out = diff_line(&line, &highlights, " [ ]", false, 2, 24);
        assert!(
            left_out
                .spans
                .iter()
                .all(|span| span.style.bg != ADDED_STYLE.bg)
        );
    }
}
