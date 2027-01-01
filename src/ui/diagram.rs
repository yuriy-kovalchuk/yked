//! A Mermaid diagram as a picture on a page: in the theme's colours, its letters the size of the
//! text around it.

use crate::graphics::Picture;

/// Draws `code`, no wider than `room` pixels, for rows of text `row` pixels high. When it is not
/// drawn, what is wrong with it, or nothing for a type yked does not draw.
#[cfg(feature = "mermaid")]
pub fn draw(code: &str, room: u32, row: u32) -> Result<Picture, Option<String>> {
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::mermaid::{Error, FONT_SIZE, draw};

    /// The height of a terminal's letters in their rows.
    const LETTERS: f32 = 0.75;
    /// Terminals take no picture with a longer side, and the pixels of both are memory.
    const LONGEST: f32 = 10_000.0;
    const MOST: f32 = 24_000_000.0;

    if !crate::graphics::has_fonts() {
        return Err(None);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |since| since.as_millis() as i64);
    let drawing = draw(code, &colors(), now).map_err(|error| match error {
        Error::Unsupported => None,
        Error::Invalid { line, message } => Some(format!("line {line}: {message}")),
        Error::TooLarge => Some("the diagram is too large".to_string()),
    })?;
    let (width, height) = (drawing.width, drawing.height);
    let scale = (row as f32 * LETTERS / FONT_SIZE)
        .min(LONGEST.min(room as f32) / width)
        .min(LONGEST / height)
        .min((MOST / (width * height)).sqrt());
    let pixels = |length: f32| ((length * scale) as u32).max(1);
    let (width, height) = (pixels(drawing.width), pixels(drawing.height));
    let drawing = crate::graphics::Drawing {
        svg: drawing.svg,
        width,
        height,
    };
    Ok(Picture::Drawing(drawing.into()))
}

#[cfg(not(feature = "mermaid"))]
pub fn draw(_code: &str, _room: u32, _row: u32) -> Result<Picture, Option<String>> {
    Err(None)
}

/// The theme's colours for a diagram: soft fills mixed from the page's own background.
#[cfg(feature = "mermaid")]
fn colors() -> crate::mermaid::Colors {
    use super::palettes::{mix, rgb};
    use crate::mermaid::{Colors, Rgb};
    use ratatui::style::Color;

    let theme = super::theme::active();
    let (back, text) = (theme.editor_background, theme.editor_foreground);
    let plain = |color: Color, other: [u8; 3]| {
        let [r, g, b] = rgb(color).unwrap_or(other);
        Rgb(r, g, b)
    };
    let over = |color: Color, share: f64| plain(mix(back, color, share), [0x80; 3]);
    Colors {
        background: plain(back, [0x1e, 0x1f, 0x22]),
        text: plain(text, [0xdd; 3]),
        line: over(text, 0.6),
        node: over(theme.function, 0.14),
        node_line: over(theme.function, 0.6),
        group: over(text, 0.05),
        group_line: over(text, 0.25),
        note: over(theme.string, 0.16),
        note_line: over(theme.string, 0.5),
        series: [
            theme.function,
            theme.string,
            theme.keyword,
            theme.field,
            theme.number,
            theme.tag,
            theme.error,
            theme.attribute,
        ]
        .map(|color| over(color, 0.8)),
    }
}

#[cfg(all(test, feature = "mermaid"))]
mod tests {
    use super::*;

    #[test]
    fn a_very_tall_diagram_is_no_taller_than_terminals_take() {
        let lines = "x<br/>".repeat(7000);
        let code = format!("sequenceDiagram\nA->>B: {lines}");
        let Ok(Picture::Drawing(drawing)) = draw(&code, 1000, 40) else {
            panic!("expected a drawing")
        };
        assert!(drawing.height <= 10_000, "{}", drawing.height);
    }

    #[test]
    fn a_drawing_is_made_into_a_picture_the_terminal_can_show() {
        use crate::graphics::payload::{Load, load, take_finished};

        let picture = draw("graph TD\na --> b", 1000, 20).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            match load(&picture, (80, 120)) {
                Load::Ready(payload) => return assert_eq!(payload.height, 120),
                Load::Failed => panic!("it can't be shown"),
                Load::Pending => assert!(std::time::Instant::now() < deadline),
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            take_finished();
        }
    }
}
