//! Draws a file's diff in one column (`src/diff_pane.rs`), for the Commit window and the Git
//! panel.

use std::ops::Range;
use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::change_tree::tick_span;
use super::diff::{added_style, code_line, line_number_style, removed_style};
use super::help::fitted;
use super::search::{SELECTED_BAR, accent_style, title_style};
use super::theme::{dim_hint_style, hint_style};
use crate::commit::Tick;
use crate::diff_pane::DiffPane;
use crate::git::{DiffLine, DiffLineKind};
use crate::text::counted;

/// A tick stands before this column of the file list and of the diff, after the selection's
/// bar; a click up to it is on the tick.
pub const TICK_END: u16 = 3;

/// Whether a line of the file goes into the commit.
type IsTaken<'a> = &'a dyn Fn(&Path, &DiffLine) -> bool;

/// How the diff is marked for a commit.
#[derive(Clone, Copy, Default)]
pub(super) struct Marks<'a> {
    /// The bar stands along the current line, instead of its whole change.
    pub is_by_line: bool,
    /// Whether a line goes into the commit, shown as a tick; none where nothing is picked.
    pub is_taken: Option<IsTaken<'a>>,
}

/// A file's diff: its name and which change is current, then the lines with their
/// old and new numbers, added ones on green and removed ones on grey; returns where the lines
/// are, and the first one shown.
pub(super) fn render(
    frame: &mut Frame,
    diff: &DiffPane,
    is_focused: bool,
    marks: Marks,
    area: Rect,
) -> Option<(Rect, usize)> {
    let [title, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let preview = diff.preview()?;
    let name = preview
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let lines = match &preview.lines {
        Ok(lines) => lines,
        Err(reason) => {
            frame.render_widget(
                Paragraph::new(Span::styled(format!(" {name}"), title_style())),
                title,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(format!(" {reason}"), hint_style())),
                body,
            );
            return None;
        }
    };
    let count = preview.block_count;
    let place = match diff.current_chunk().filter(|_| is_focused) {
        Some(chunk) if marks.is_by_line => format!("change {} of {count}, by line", chunk + 1),
        Some(chunk) => format!("change {} of {count}", chunk + 1),
        None => counted(count, "change"),
    };
    let room = usize::from(title.width).saturating_sub(place.chars().count() + 4);
    let name = Span::styled(format!(" {}  ", fitted(&name, room)), title_style());
    let place_style = if is_focused {
        accent_style()
    } else {
        dim_hint_style()
    };
    let heading = Line::from(vec![name, Span::styled(place, place_style)]);
    frame.render_widget(Paragraph::new(heading), title);
    // keep the scroll inside the diff, and the current line in view until it is scrolled away
    let height = usize::from(body.height);
    diff.height.set(height);
    let mut top = diff.top.get().min(lines.len().saturating_sub(height));
    if let Some(cursor) = diff.current_line().filter(|_| diff.is_following.get()) {
        top = top.min(cursor).max((cursor + 1).saturating_sub(height));
    }
    diff.top.set(top);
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
            // the bar stands along what <Space> ticks: the change, or one line of it
            let is_current = if marks.is_by_line {
                diff.current_line() == Some(line_index)
            } else {
                line.block.is_some() && line.block == diff.current_chunk()
            };
            let has_bar = is_focused && is_current;
            let is_taken = marks.is_taken.map(|is_taken| is_taken(&preview.path, line));
            diff_line(line, highlights, has_bar, is_taken, digits, width)
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), body);
    Some((body, top))
}

/// `▌✓ old new + text`, padded so the background fills the row.
fn diff_line(
    line: &DiffLine,
    highlights: &[(Range<usize>, String)],
    has_bar: bool,
    is_taken: Option<bool>,
    digits: usize,
    width: usize,
) -> Line<'static> {
    if line.kind == DiffLineKind::Gap {
        return Line::styled(
            format!(
                "{:lead$} {:>digits$}  {:>digits$} ⋯",
                "",
                "",
                "",
                lead = if is_taken.is_some() { 3 } else { 1 }
            ),
            hint_style(),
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
        _ if is_taken == Some(false) => (
            if line.kind == DiffLineKind::Added {
                "+ "
            } else {
                "- "
            },
            Style::new(),
        ),
        DiffLineKind::Added => ("+ ", added_style()),
        DiffLineKind::Removed => ("- ", removed_style()),
        _ => ("  ", Style::new()),
    };
    let tick = is_taken.map(|is_taken| match line.block {
        None => Span::raw("  "),
        Some(_) if is_taken => tick_span(Tick::All),
        Some(_) => tick_span(Tick::None),
    });
    let bar = if has_bar { SELECTED_BAR } else { " " };
    let lead =
        1 + tick.as_ref().map_or(0, Span::width) + numbers.chars().count() + sign.chars().count();
    let mut code = code_line(
        &line.text,
        highlights,
        background,
        &[],
        0,
        width.saturating_sub(lead),
    );
    code.spans.insert(0, Span::styled(sign, background));
    code.spans.insert(
        0,
        Span::styled(numbers, line_number_style().patch(background)),
    );
    if let Some(tick) = tick {
        code.spans.insert(0, tick);
    }
    code.spans.insert(0, Span::styled(bar, accent_style()));
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme;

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
        let drawn = diff_line(&line, &highlights, true, Some(true), 2, 24);
        let text: String = drawn
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(text, "▌✓      7 + fn  x       ");
        let keyword = drawn
            .spans
            .iter()
            .find(|span| span.content == "fn")
            .unwrap();
        assert_eq!(keyword.style.bg, added_style().bg);
        assert_eq!(keyword.style.fg, theme::style_for("keyword").fg);
        assert!(
            drawn
                .spans
                .iter()
                .skip(2)
                .all(|span| span.style.bg == added_style().bg)
        );
        let left_out = diff_line(&line, &highlights, false, Some(false), 2, 24);
        assert!(
            left_out
                .spans
                .iter()
                .all(|span| span.style.bg != added_style().bg)
        );
    }
}
