//! One window: its tabs, then its text, page or picture.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::page::render_preview;
use super::popup_frame::clear;
use super::screen_layout::WindowLayout;
use super::text_line::{
    Found, char_width, drawn_line, flash_style, labelled_line, line_styles, screen_width,
    selected_cols,
};
use super::{Screen, blame, start, tabs, theme};
use crate::editor::{Editor, Flash, Folds, JumpLabels, Viewport, WindowContent, WindowId};
use crate::git::{FileStatus, Hunk, HunkKind};
use crate::graphics::Placement;
use crate::syntax::HighlightSpan;
use crate::text::{Buffer, Position};
use crate::vim::indent::SHIFT_WIDTH;
use crate::vim::{Mode, Range};

const GUTTER_PADDING: usize = 2;

/// How many lines are looked at to tell a file's indent, or a blank line's.
const INDENT_SAMPLE: usize = 200;

const INDENT_GUIDE: &str = "▏";

pub(super) const SCROLLBAR: &str = "▐";

/// After a closed fold's first line: how many lines it hides.
fn fold_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.muted).bg(p.background)
}

fn gutter_style() -> Style {
    Style::new().fg(theme::active().line_number)
}

fn current_line_number_style() -> Style {
    Style::new().fg(theme::active().current_line_number)
}

pub(super) fn current_line_style() -> Style {
    Style::new().bg(theme::active().current_line_background)
}

fn indent_guide_style() -> Style {
    Style::new().fg(theme::active().indent_guide)
}

fn scrollbar_style() -> Style {
    Style::new().fg(theme::active().scrollbar)
}

/// The gutter mark beside `line` for the changes since the last commit:
/// a bar on added and modified lines, a notch where lines were deleted.
pub(super) fn change_marker(hunks: &[Hunk], line: usize) -> Span<'static> {
    let marker = hunks.iter().find_map(|hunk| match hunk.kind {
        HunkKind::Added if hunk.lines.contains(&line) => Some(("▎", FileStatus::Added)),
        HunkKind::Modified if hunk.lines.contains(&line) => Some(("▎", FileStatus::Modified)),
        // shown under the line before the deletion, or over the first line
        HunkKind::Deleted if hunk.lines.start == line + 1 => Some(("▁", FileStatus::Deleted)),
        HunkKind::Deleted if hunk.lines.start == 0 && line == 0 => Some(("▔", FileStatus::Deleted)),
        _ => None,
    });
    marker.map_or_else(
        || Span::raw(" "),
        |(mark, status)| Span::styled(mark, Style::new().fg(theme::git_color(status))),
    )
}

/// Draws window `id` (its tabs, then its text) in `area`; returns where its parts went and
/// where its cursor is on screen (none while an empty window shows its hints).
pub(super) fn render_window(
    frame: &mut Frame,
    editor: &Editor,
    id: WindowId,
    area: Rect,
    screen: &Screen,
) -> (WindowLayout, Option<(u16, u16)>) {
    let content = editor.window(id);
    let is_active = id == editor.active_window();
    let [tab_bar, text_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let buffer = content.document.buffer();
    // no file in the window: the keys that lead everywhere, until you start typing
    let is_empty = buffer.path().is_none()
        && !buffer.is_dirty()
        && buffer.line_count() == 1
        && buffer.line_len(0) == 0;
    let shows_hints = is_empty && !(is_active && editor.mode() == Mode::Insert);
    let tabs = if shows_hints && content.tabs.len() == 1 {
        // nothing is open, so there is no tab to show
        tabs::render_empty(frame, tab_bar);
        Vec::new()
    } else {
        let tree_has_focus = screen.project.is_some_and(|panel| panel.has_focus);
        let has_focus = is_active && !tree_has_focus;
        tabs::render(frame, &content, has_focus, screen.git, tab_bar)
    };
    let mut window = WindowLayout {
        id,
        tabs,
        tab_bar,
        text: text_area,
        body: text_area,
        annotations: None,
    };
    if let Some(preview) = &content.view.preview {
        let flash = editor.flash().filter(|_| is_active);
        let root = screen.project.as_ref().map(|panel| panel.tree.root());
        let (body, cursor) = render_preview(frame, buffer, preview, flash, text_area, root);
        window.body = body;
        return (window, Some(cursor));
    }
    // an image file, or an SVG showing its picture: the window shows the image, not any text
    let shows_a_picture = content.view.picture.get();
    if let Some(path) = buffer
        .path()
        .filter(|path| crate::graphics::payload::opens_as_an_image_tab(path) || shows_a_picture)
    {
        render_picture(frame, &content, path, text_area);
        return (window, None);
    }
    *content.view.image.borrow_mut() = None;
    if shows_hints {
        start::render(frame, text_area);
        return (window, None);
    }
    let cursor = render_text(frame, editor, &content, screen, &mut window);
    (window, Some(cursor))
}

/// The image file at `path` in its window, or its name where images can't show.
fn render_picture(frame: &mut Frame, content: &WindowContent, path: &Path, text_area: Rect) {
    let shows_a_picture = content.view.picture.get();
    let placement = if crate::graphics::enabled() {
        crate::graphics::payload::info(path).map(|payload| {
            let (room_columns, room_rows) =
                (usize::from(text_area.width), usize::from(text_area.height));
            let (columns, rows, natural) = if shows_a_picture {
                // an SVG is vector: it fills the window, however small its own size
                let (columns, rows) =
                    crate::graphics::fill(payload.width, payload.height, room_columns, room_rows);
                (columns, rows, false)
            } else {
                // at its own size, or the whole image shrunk into the window
                crate::graphics::fit(payload.width, payload.height, room_columns, Some(room_rows))
            };
            Placement {
                natural,
                ..Placement::whole(
                    path.to_path_buf(),
                    text_area.x,
                    text_area.y,
                    columns as u16,
                    rows as u16,
                )
            }
        })
    } else {
        None
    };
    *content.view.image.borrow_mut() = placement.clone();
    clear(frame, text_area);
    if placement.is_none() {
        // not shown as an image: say so instead of an empty window
        let name = path.file_name().map_or_else(
            || String::from("?"),
            |name| name.to_string_lossy().to_string(),
        );
        frame.render_widget(
            Paragraph::new(vec![Line::from(format!("[image: {name}]"))]),
            text_area,
        );
    }
}

/// The text with its gutter, and where the cursor is on screen. Keeps the cursor in view.
fn render_text(
    frame: &mut Frame,
    editor: &Editor,
    content: &WindowContent,
    screen: &Screen,
    window: &mut WindowLayout,
) -> (u16, u16) {
    let text_area = window.text;
    let is_active = window.id == editor.active_window();
    let buffer = content.document.buffer();
    let blame = buffer
        .path()
        .and_then(|path| screen.annotations?.get(path))
        .map(|blame| (blame, blame::Column::new(blame, text_area.width)));
    let annotation_width = blame.map_or(0, |(_, column)| column.width());
    let number_width = buffer.line_count().to_string().len();
    let gutter_width = annotation_width + number_width + GUTTER_PADDING;
    let [gutter_area, body_area] =
        Layout::horizontal([Constraint::Length(gutter_width as u16), Constraint::Fill(1)])
            .areas(text_area);
    // text longer than the window keeps its last column for the scrollbar
    let folds = &content.view.folds;
    let row_count = folds.row_of(buffer.last_line()) + 1;
    let scrollbar_width = u16::from(row_count > usize::from(body_area.height));
    let [body_area, scrollbar_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(scrollbar_width)])
            .areas(body_area);

    // another window may have shortened the text under this one's cursor
    let cursor = content.view.cursor();
    let line = cursor.line.min(buffer.last_line());
    let cursor = Position::new(line, cursor.col.min(buffer.line_len(line)));
    // in a closed fold, the cursor shows at the start of the fold's line
    let cursor_col = if folds.around(cursor.line).is_some() {
        0
    } else {
        screen_width(buffer.line(cursor.line), cursor.col)
    };
    let cursor_row = folds.row_of(cursor.line);
    let viewport = follow_cursor(content, cursor.line, cursor_col, body_area);

    let (rows, end) = rows_from(viewport.top, body_area.height.into(), buffer, folds);
    let hunks = buffer
        .path()
        .and_then(|path| Some(screen.line_changes?.of(path)))
        .unwrap_or_default();
    // the lines of the commit that made the cursor's are lit
    let current_commit = blame
        .filter(|_| is_active)
        .and_then(|(blame, _)| Some(blame.line(cursor.line)?.hash.as_str()));
    let numbers: Vec<Line> = rows
        .iter()
        .enumerate()
        .map(|(index, &(line, _))| {
            let row = folds.row_of(line);
            let style = if row == cursor_row {
                current_line_number_style()
            } else {
                gutter_style()
            };
            // relative: how many rows away from the cursor's, which keeps its own number
            let shown = if editor.relative_numbers() && row != cursor_row {
                row.abs_diff(cursor_row)
            } else {
                line + 1
            };
            let number = format!("{shown:>number_width$}");
            let above = index.checked_sub(1).map(|above| rows[above].0);
            let mut spans = blame.map_or_else(Vec::new, |(blame, column)| {
                column.cell(blame, line, above, current_commit)
            });
            spans.extend([
                Span::styled(number, style),
                change_marker(hunks, line),
                Span::raw(" "),
            ]);
            Line::from(spans)
        })
        .collect();
    let styles = TextStyles::of(
        editor,
        content,
        is_active,
        screen,
        cursor,
        viewport.top..end,
    );
    let text: Vec<Line> = rows
        .iter()
        .map(|&(line, fold_end)| {
            let mut drawn = styles.line(line, viewport.left, body_area.width.into());
            if let Some(end) = fold_end {
                let hidden = crate::text::counted(end - line + 1, "line");
                drawn
                    .spans
                    .push(Span::styled(format!(" ··· {hidden} "), fold_style()));
            }
            drawn
        })
        .collect();
    let top_row = folds.row_of(viewport.top);
    // the cursor's line, unless a selection says where you are
    if is_active && styles.selection.is_none() {
        let y = text_area.y + (cursor_row - top_row) as u16;
        let row = Rect::new(text_area.x, y, text_area.width, 1).intersection(text_area);
        frame.buffer_mut().set_style(row, current_line_style());
    }
    frame.render_widget(Paragraph::new(numbers), gutter_area);
    frame.render_widget(Paragraph::new(text), body_area);
    let lines = rows.iter().map(|&(line, _)| line);
    render_indent_guides(frame, buffer, lines, viewport.left, body_area);
    if scrollbar_width > 0 {
        render_scrollbar(frame, top_row, row_count, scrollbar_area);
    }
    window.body = body_area;
    window.annotations = blame.map(|_| Rect {
        width: annotation_width as u16,
        ..gutter_area
    });
    (
        body_area.x + (cursor_col - viewport.left) as u16,
        body_area.y + (cursor_row - top_row) as u16,
    )
}

/// Scrolls the window so that its cursor, at `col` of `line` on screen, is in view.
fn follow_cursor(content: &WindowContent, line: usize, col: usize, body: Rect) -> Viewport {
    let folds = &content.view.folds;
    let mut viewport = content.view.viewport.get();
    if content.view.center_cursor.take() {
        let top = folds
            .row_of(line)
            .saturating_sub(usize::from(body.height) / 2);
        viewport.top = folds.line_at_row(top);
    }
    let size = (body.width.into(), body.height.into());
    let last_line = content.document.buffer().last_line();
    viewport.follow(line, col, size, last_line, folds);
    content.view.viewport.set(viewport);
    viewport
}

/// The line each row shows from line `top` on, with the last line of a closed fold drawn
/// there; and the line after them all.
fn rows_from(
    top: usize,
    height: usize,
    buffer: &Buffer,
    folds: &Folds,
) -> (Vec<(usize, Option<usize>)>, usize) {
    let mut rows = Vec::new();
    let mut next = top;
    while rows.len() < height && next < buffer.line_count() {
        match folds.around(next) {
            Some((start, end)) => {
                rows.push((start, Some(end)));
                next = end + 1;
            }
            None => {
                rows.push((next, None));
                next += 1;
            }
        }
    }
    (rows, next)
}

/// What colours the lines in view: the syntax, what a search found, the selection, the last
/// yank and the jump labels.
struct TextStyles<'a> {
    buffer: &'a Buffer,
    highlights: Vec<HighlightSpan<'a>>,
    matches: Vec<(Position, Position)>,
    current_match: Option<Position>,
    selection: Option<Range>,
    flash: Option<Flash>,
    jump_labels: Option<&'a JumpLabels>,
    shows_whitespace: bool,
}

impl<'a> TextStyles<'a> {
    fn of(
        editor: &'a Editor,
        content: &WindowContent<'a>,
        is_active: bool,
        screen: &Screen,
        cursor: Position,
        visible: std::ops::Range<usize>,
    ) -> Self {
        // while a pattern is typed, its matches show as it grows; afterwards, the last search's
        let (matches, current_match) = match screen.search_prompt.filter(|_| is_active) {
            Some((prompt, pattern)) => {
                editor.preview_matches(pattern, prompt == '/', visible.clone())
            }
            None => (
                editor.search_matches(content.document, visible.clone()),
                Some(cursor),
            ),
        };
        Self {
            buffer: content.document.buffer(),
            highlights: content.document.highlights(visible),
            matches,
            current_match,
            selection: editor.selection().filter(|_| is_active),
            flash: editor.flash().filter(|_| is_active),
            jump_labels: editor.jump_labels().filter(|_| is_active),
            shows_whitespace: editor.shows_whitespace(),
        }
    }

    /// Line `line` from column `left` on, `width` cells of it.
    fn line(&self, line: usize, left: usize, width: usize) -> Line<'static> {
        let buffer = self.buffer;
        let length = buffer.line_len(line);
        let found = Found {
            matches: &self.matches,
            current: self.current_match,
        };
        let selection = self.selection.map(|range| range.on_line(buffer, line));
        let mut styles = line_styles(line, length, &self.highlights, &found, selection);
        if let Some(Flash::Text(range)) = &self.flash
            && let Some(cols) = selected_cols(range.on_line(buffer, line), line, length)
        {
            for cell in styles.iter_mut().take(cols.end).skip(cols.start) {
                *cell = cell.patch(flash_style());
            }
        }
        if let Some(labels) = self.jump_labels {
            let text = labelled_line(buffer.line(line), line, labels, &mut styles);
            return drawn_line(text.slice(..), left, width, &styles, self.shows_whitespace);
        }
        drawn_line(
            buffer.line(line),
            left,
            width,
            &styles,
            self.shows_whitespace,
        )
    }
}

/// The columns one indent level takes in `buffer`: its smallest indent of two or more, among
/// its first lines.
fn indent_step(buffer: &Buffer) -> usize {
    (0..buffer.line_count().min(INDENT_SAMPLE))
        .filter_map(|line| indent_width(buffer, line))
        .filter(|&width| width > 1)
        .min()
        .unwrap_or(SHIFT_WIDTH)
}

/// The columns of `line`'s leading whitespace; None for a blank line.
pub(super) fn indent_width(buffer: &Buffer, line: usize) -> Option<usize> {
    let mut width = 0;
    for c in buffer.line(line).chars() {
        match c {
            ' ' | '\t' => width += char_width(c, width),
            '\n' => return None,
            _ => return Some(width),
        }
    }
    None
}

/// The columns the guides beside `line` reach to: its indent, or for a blank line what the
/// lines around it share.
fn guide_width(buffer: &Buffer, line: usize) -> usize {
    indent_width(buffer, line).unwrap_or_else(|| {
        let above = (line.saturating_sub(INDENT_SAMPLE)..line)
            .rev()
            .find_map(|line| indent_width(buffer, line));
        let below = (line + 1..buffer.line_count().min(line + INDENT_SAMPLE))
            .find_map(|line| indent_width(buffer, line));
        above.unwrap_or(0).min(below.unwrap_or(0))
    })
}

/// Draws a faint line at each indent level of the shown `lines`, over blank cells only.
fn render_indent_guides(
    frame: &mut Frame,
    buffer: &Buffer,
    lines: impl Iterator<Item = usize>,
    left: usize,
    area: Rect,
) {
    let step = indent_step(buffer);
    for (y, line) in (area.y..area.bottom()).zip(lines) {
        let columns = (0..guide_width(buffer, line)).step_by(step);
        let shown = columns.filter(|col| (left..left + usize::from(area.width)).contains(col));
        for col in shown {
            let cell = &mut frame.buffer_mut()[(area.x + (col - left) as u16, y)];
            if cell.symbol() == " " {
                cell.set_symbol(INDENT_GUIDE)
                    .set_style(indent_guide_style());
            }
        }
    }
}

/// Where the shown rows are among `total` of them, as a thumb in `area` (one column).
fn render_scrollbar(frame: &mut Frame, top: usize, total: usize, area: Rect) {
    let height = usize::from(area.height);
    let size = (height * height / total.max(1)).clamp(1, height.max(1));
    let last_top = total.saturating_sub(height).max(1);
    let above = top.min(last_top) * (height - size.min(height)) / last_top;
    let thumb = Rect {
        y: area.y + above as u16,
        height: size as u16,
        ..area
    };
    let lines = vec![Line::raw(SCROLLBAR); size];
    let thumb = thumb.intersection(area);
    frame.render_widget(Paragraph::new(lines).style(scrollbar_style()), thumb);
}
