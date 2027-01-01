//! What every popup shares: its place, its box, its typed field.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear};

use super::text_line::char_width;
use super::theme;

/// The `prompt` + `text` window of `width` screen columns that keeps the cursor (the char
/// offset `cursor` into `text`) in sight: what to show, and the cursor's column within it.
/// A wide char (日) takes two columns, as it does on screen.
pub(super) fn input_window(
    width: usize,
    prompt: &str,
    text: &str,
    cursor: usize,
) -> (String, String, u16) {
    let w = |c: char| char_width(c, 0);
    let prompt_width: usize = prompt.chars().map(w).sum();
    let cursor_column = prompt_width + text.chars().take(cursor).map(w).sum::<usize>();
    // the window starts late enough that the cursor is the last column, or at the start
    let start = cursor_column.saturating_sub(width.saturating_sub(1));
    let mut shown_prompt = String::new();
    let mut shown_text = String::new();
    let mut column = 0;
    for (c, is_text) in prompt
        .chars()
        .map(|c| (c, false))
        .chain(text.chars().map(|c| (c, true)))
    {
        let cw = w(c);
        if column >= start && column + cw <= start + width {
            if is_text {
                shown_text.push(c);
            } else {
                shown_prompt.push(c);
            }
        } else if column >= start + width {
            break;
        }
        column += cw;
    }
    let column = (cursor_column - start).min(width.saturating_sub(1)) as u16;
    (shown_prompt, shown_text, column)
}

/// A popup `width` × `height` cells (at most the screen's), centred across `screen`; `top`
/// gets the rows left free and says how many go above it.
pub(super) fn popup_area(screen: Rect, width: u16, height: u16, top: impl Fn(u16) -> u16) -> Rect {
    let (width, height) = (width.min(screen.width), height.min(screen.height));
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + top(screen.height - height);
    Rect::new(x, y, width, height)
}

/// Empties `area` back to the theme's base colours (not the terminal's).
pub(super) fn clear(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
    frame.buffer_mut().set_style(area, theme::base_style());
}

/// Clears `area` and draws a popup's rounded frame on it, `title` in its top edge (none if
/// empty); returns the area inside the frame.
pub(super) fn popup_frame(frame: &mut Frame, area: Rect, title: &str) -> Rect {
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border_style())
        .style(theme::popup_style());
    if !title.is_empty() {
        // its own colour: the title sits on the border, whose colour it would take
        let style = theme::TITLE_STYLE.fg(theme::active().foreground);
        block = block.title(Span::styled(title.to_string(), style));
    }
    let inner = block.inner(area);
    clear(frame, area);
    frame.render_widget(block, area);
    inner
}

/// `line` with `style` patched onto its chars in `chars` (an empty line gets one cell).
pub(super) fn with_style_on(
    line: &Line<'static>,
    chars: std::ops::Range<usize>,
    style: Style,
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut at = 0;
    for span in &line.spans {
        let mut plain = String::new();
        let mut styled = String::new();
        for c in span.content.chars() {
            if chars.contains(&at) {
                if !plain.is_empty() {
                    spans.push(Span::styled(std::mem::take(&mut plain), span.style));
                }
                styled.push(c);
            } else {
                if !styled.is_empty() {
                    spans.push(Span::styled(
                        std::mem::take(&mut styled),
                        span.style.patch(style),
                    ));
                }
                plain.push(c);
            }
            at += 1;
        }
        spans.push(Span::styled(plain, span.style));
        spans.push(Span::styled(styled, span.style.patch(style)));
    }
    spans.retain(|span| !span.content.is_empty());
    if at == 0 {
        spans.push(Span::styled(" ", style));
    }
    Line::from(spans)
}
