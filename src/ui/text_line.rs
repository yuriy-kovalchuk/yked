//! A line of text as it is drawn: its colours, the part in view, tabs and characters that have no shape.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ropey::{Rope, RopeSlice};
use unicode_width::UnicodeWidthChar;

use super::theme;
use crate::editor::JumpLabels;
use crate::syntax::HighlightSpan;
use crate::text::Position;
use crate::vim::Range;
use crate::vim::indent::TAB_STOP;

const UNPRINTABLE: char = '\u{fffd}';

/// `<Space>uW`: how a space and a tab look, faint over the text's own colours.
const WHITESPACE_SPACE: &str = "·";

const WHITESPACE_TAB: &str = "→";

/// Search matches on screen, and where the current one starts.
pub(super) struct Found<'a> {
    pub(super) matches: &'a [(Position, Position)],
    pub(super) current: Option<Position>,
}

fn whitespace_style() -> Style {
    Style::new().fg(theme::active().whitespace)
}

/// Text a yank just copied, for a moment.
pub(super) fn flash_style() -> Style {
    Style::new().bg(theme::active().flash_background)
}

pub(super) fn selection_style() -> Style {
    Style::new().bg(theme::active().selection)
}

/// While `s` / `S` labels show: the text dims, matches light up, labels stand out (flash's look).
fn jump_backdrop_style() -> Style {
    Style::new().fg(theme::active().text_faint)
}

pub(super) fn jump_match_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.text_bright).bg(p.jump_match_background)
}

pub(super) fn jump_label_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.on_badge)
        .bg(p.jump_label_background)
        .add_modifier(Modifier::BOLD)
}

/// Search matches; the current one stands out.
pub(super) fn search_match_style() -> Style {
    Style::new().bg(theme::active().search_match_background)
}

pub(super) fn current_match_style() -> Style {
    Style::new()
        .bg(theme::active().current_match_background)
        .add_modifier(Modifier::BOLD)
}

/// `line` while `s` / `S` labels show: dimmed, its matches lit, each label over the char
/// after its match (`S`: also over its node's first char), past the end if need be.
pub(super) fn labelled_line(
    text: RopeSlice,
    line: usize,
    labels: &JumpLabels,
    styles: &mut Vec<Style>,
) -> Rope {
    for style in styles.iter_mut() {
        *style = style.patch(jump_backdrop_style());
    }
    let mut chars: Vec<char> = text.chars().collect();
    let mut placed = Vec::new();
    for target in &labels.targets {
        if labels.nodes && target.start.line == line {
            placed.push((target.start.col, target.label));
        }
        if !labels.nodes && target.start.line == line {
            for style in styles
                .iter_mut()
                .take(target.end.col)
                .skip(target.start.col)
            {
                *style = style.patch(jump_match_style());
            }
        }
        if target.end.line == line {
            placed.push((target.end.col, target.label));
        }
    }
    for (col, label) in placed {
        if chars.len() <= col {
            chars.resize(col + 1, ' ');
        }
        chars[col] = label;
        if styles.len() <= col + 1 {
            styles.resize(col + 2, Style::new());
        }
        styles[col] = jump_label_style();
    }
    Rope::from(chars.into_iter().collect::<String>())
}

/// Screen columns taken by the first `chars` chars of `line`.
pub(super) fn screen_width(line: RopeSlice, chars: usize) -> usize {
    line.chars()
        .take(chars)
        .fold(0, |col, c| col + char_width(c, col))
}

/// Char columns of `line` inside the selection; past the text when its line break is selected.
/// A block is first cut to the line with `Range::on_line`.
pub(super) fn selected_cols(
    range: Range,
    line: usize,
    len: usize,
) -> Option<std::ops::Range<usize>> {
    match range {
        Range::Lines { first, last } => (first..=last).contains(&line).then_some(0..len + 1),
        Range::Chars { start, end } => {
            if line < start.line || line > end.line {
                return None;
            }
            let from = if line == start.line { start.col } else { 0 };
            let to = if line == end.line { end.col } else { len + 1 };
            (from < to).then_some(from..to)
        }
        Range::Block { .. } => None,
    }
}

/// The part of `line` between screen columns `left` and `left + width`, tabs expanded, each
/// char drawn in its style from `styles`. `styles` has one more entry than the line has chars:
/// the line break, drawn as one cell when it has a background (it is selected).
pub(super) fn visible_line(
    line: RopeSlice,
    left: usize,
    width: usize,
    styles: &[Style],
) -> Line<'static> {
    drawn_line(line, left, width, styles, false)
}

/// `visible_line`, with the indent's spaces and tabs drawn as faint `·` and `→` when
/// `whitespace` is set.
pub(super) fn drawn_line(
    line: RopeSlice,
    left: usize,
    width: usize,
    styles: &[Style],
    whitespace: bool,
) -> Line<'static> {
    let mut segments: Vec<(String, Style)> = Vec::new();
    let mut push = |text: &str, style: Style| match segments.last_mut() {
        Some((last, last_style)) if *last_style == style => last.push_str(text),
        _ => segments.push((text.to_string(), style)),
    };
    let mut col = 0;
    let mut whitespace = whitespace;
    for (index, c) in line.chars().enumerate() {
        whitespace &= matches!(c, ' ' | '\t');
        let char_width = char_width(c, col);
        if col >= left + width {
            break;
        }
        if col < left && col + char_width > left {
            // cut at the left edge: what is after it stays in its column
            push(
                &" ".repeat((col + char_width - left).min(width)),
                styles[index],
            );
        } else if col >= left && col + char_width <= left + width {
            let style = styles[index];
            match c {
                ' ' if whitespace => push(WHITESPACE_SPACE, style.patch(whitespace_style())),
                '\t' if whitespace => {
                    push(WHITESPACE_TAB, style.patch(whitespace_style()));
                    push(&" ".repeat(char_width - 1), style);
                }
                '\t' => push(&" ".repeat(char_width), style),
                c if c.is_control() => push(&UNPRINTABLE.to_string(), style),
                c => push(&c.to_string(), style),
            }
        }
        col += char_width;
    }
    let line_break = styles[line.len_chars()];
    if line_break.bg.is_some() && (left..left + width).contains(&col) {
        push(" ", line_break);
    }
    Line::from(
        segments
            .into_iter()
            .map(|(text, style)| Span::styled(text, style))
            .collect::<Vec<_>>(),
    )
}

/// The style of each char of `line` (and its line break): syntax colours, then the selection.
/// The first row to show so that `selected` is in a window of `height` rows, moving as
/// little as possible from `top`.
pub(super) fn scrolled_to(top: usize, selected: usize, height: usize) -> usize {
    if height == 0 || selected < top {
        selected
    } else if selected >= top + height {
        selected + 1 - height
    } else {
        top
    }
}

pub(super) fn line_styles(
    line: usize,
    len: usize,
    highlights: &[HighlightSpan],
    found: &Found,
    selection: Option<Range>,
) -> Vec<Style> {
    let mut styles = vec![Style::new(); len + 1];
    for span in highlights {
        if span.start.line > line || span.end.line < line {
            continue;
        }
        let from = if span.start.line == line {
            span.start.col
        } else {
            0
        };
        let to = if span.end.line == line {
            span.end.col
        } else {
            len
        };
        let style = theme::style_for(span.name);
        for cell in &mut styles[from.min(len)..to.min(len)] {
            *cell = cell.patch(style);
        }
    }
    for &(start, end) in found.matches.iter().filter(|(start, _)| start.line == line) {
        let style = if found.current == Some(start) {
            current_match_style()
        } else {
            search_match_style()
        };
        for cell in &mut styles[start.col.min(len)..end.col.min(len)] {
            *cell = cell.patch(style);
        }
    }
    if let Some(cols) = selection.and_then(|range| selected_cols(range, line, len)) {
        for cell in &mut styles[cols.start.min(len + 1)..cols.end.min(len + 1)] {
            *cell = cell.patch(selection_style());
        }
    }
    styles
}

pub(super) fn char_width(c: char, col: usize) -> usize {
    match c {
        '\t' => TAB_STOP - col % TAB_STOP,
        c if c.is_control() => 1,
        c => c.width().unwrap_or(0),
    }
}
