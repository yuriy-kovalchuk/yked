//! A Markdown preview in its window, and the pictures on it.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::markdown;
use super::popup_frame::{clear, with_style_on};
use super::text_line::{flash_style, selection_style};
use crate::editor::{Flash, PageImage, Preview};
use crate::graphics::Placement;
use crate::text::{Buffer, Position};

/// The first line of the page drawn from the last block of the text that starts at or before
/// `text_line`.
pub(super) fn page_line_of(sources: &[usize], text_line: usize) -> usize {
    let block = sources.iter().filter(|&&source| source <= text_line).max();
    block
        .and_then(|block| sources.iter().position(|source| source == block))
        .unwrap_or(0)
}

/// A Markdown tab's rendered page in `area`, scrolled to keep the preview's cursor in view,
/// with its selection; returns where the page went and where the cursor is on screen.
pub(super) fn render_preview(
    frame: &mut Frame,
    buffer: &Buffer,
    preview: &Preview,
    flash: Option<Flash>,
    area: Rect,
    root: Option<&Path>,
) -> (Rect, (u16, u16)) {
    let [_, body] = Layout::horizontal([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let page = markdown::page(buffer, body.width.into(), root);
    // the cursor moves over the page as it was last drawn
    if preview.drawn.get() != Some(page.id) {
        preview.drawn.set(Some(page.id));
        *preview.lines.borrow_mut() = page.lines.iter().map(Line::to_string).collect();
        *preview.sources.borrow_mut() = page.sources.clone();
        *preview.links.borrow_mut() = page.links.clone();
        *preview.code_blocks.borrow_mut() = page.code_blocks.clone();
        *preview.anchors.borrow_mut() = page.anchors.clone();
        *preview.page_images.borrow_mut() = page.images.clone();
        // a wider page has fewer lines
        preview.cursor.set(preview.clamped(preview.cursor.get()));
    }
    let height = usize::from(body.height);
    // just opened: at the heading a link asked for, or the page's line for the text's
    let heading = preview.going_to.take().map(|anchor| {
        let found = page.anchors.iter().find(|(name, _)| *name == anchor);
        found.map_or(0, |(_, line)| *line)
    });
    let opening = preview.opening_at.take();
    let at = heading
        .map(|line| (line, 0))
        .or_else(|| opening.map(|text_line| (page_line_of(&page.sources, text_line), height / 4)));
    if let Some((line, above)) = at {
        let cursor = Position::new(line, 0);
        preview.cursor.set(cursor);
        preview.opened.set(Some(cursor));
        preview.top.set(line.saturating_sub(above));
    }
    let last = page.lines.len().saturating_sub(1);
    let cursor = preview.cursor.get();
    let cursor = Position::new(cursor.line.min(last), cursor.col);
    let top = preview
        .top
        .get()
        .min(cursor.line)
        .max((cursor.line + 1).saturating_sub(height));
    preview.top.set(top);
    // a selection, or what a yank just copied
    let (selected, style) = match flash {
        Some(Flash::Page(start, end, linewise)) => (Some((start, end, linewise)), flash_style()),
        _ => (preview.selected(), selection_style()),
    };
    let lines: Vec<Line> = page
        .lines
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, line)| match selected {
            Some((start, end, linewise)) if (start.line..=end.line).contains(&index) => {
                let from = if linewise || index > start.line {
                    0
                } else {
                    start.col
                };
                let to = if linewise || index < end.line {
                    usize::MAX
                } else {
                    end.col + 1
                };
                with_style_on(line, from..to, style)
            }
            _ => line.clone(),
        })
        .collect();
    clear(frame, area);
    frame.render_widget(Paragraph::new(lines), body);
    // the images' cells for the terminal to draw, squeezed to what stays visible
    *preview.images.borrow_mut() = image_placements(&page.images, top, height, body);
    let text = preview.lines.borrow();
    let before: String = text
        .get(cursor.line)
        .map(|line| line.chars().take(cursor.col).collect())
        .unwrap_or_default();
    let column = (UnicodeWidthStr::width(before.as_str()) as u16).min(body.width.saturating_sub(1));
    (body, (body.x + column, body.y + (cursor.line - top) as u16))
}

/// The images the preview draws now: one per image partly or fully inside the view. A partly
/// scrolled image shows only its rows inside the window, at their true size, so it neither
/// spills over the tab bar, the status bar or the window below, nor squashes.
pub(super) fn image_placements(
    images: &[PageImage],
    top: usize,
    height: usize,
    body: Rect,
) -> Vec<Placement> {
    images
        .iter()
        .filter_map(|image| {
            let from = image.line.max(top);
            let to = (image.line + image.height).min(top + height);
            let room = usize::from(body.width).saturating_sub(image.col);
            (from < to && room > 0).then(|| Placement {
                picture: image.picture.clone(),
                x: body.x + image.col as u16,
                y: body.y + (from - top) as u16,
                width: image.width.min(room) as u16,
                height: image.height as u16,
                rows: (from - image.line) as u16..(to - image.line) as u16,
                natural: image.natural,
            })
        })
        .collect()
}
