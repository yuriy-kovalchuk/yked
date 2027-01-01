//! A list to pick one from by its name (the themes, the languages): the typed filter above its
//! rows. What a row shows is up to whose list it is.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::conflicts::Drawn;
use super::search::{
    NOTHING, ROOMY_HEIGHT, SELECTED_BAR, accent_style, found_of, render_clickable_keys,
    render_nothing, render_query, render_rule, tab_style,
};
use super::text_line::{scrolled_to, selection_style};
use crate::input::Key;
use crate::name_picker::{NamePicker, Named};
use crate::popup::QueryInput;

const WIDTH: u16 = 52;

/// What a list calls itself and its items.
pub struct Words {
    pub title: &'static str,
    pub noun: &'static str,
    /// Shown while nothing is typed.
    pub hint: &'static str,
    /// Under "Nothing found".
    pub nothing: &'static str,
}

/// Draws the popup over `screen`, each item as `row` has it; returns where its rows and its
/// keys are.
pub fn render<T: Named + Copy>(
    frame: &mut Frame,
    picker: &NamePicker<T>,
    words: &Words,
    row: impl Fn(&T) -> Vec<Span<'static>>,
    screen: Rect,
) -> Drawn {
    let height = (screen.height / 2).clamp(10, 22);
    let area = super::popup_frame::popup_area(screen, WIDTH, height, |room| room / 3);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= ROOMY_HEIGHT);
    let [title, _, input, rule, rows, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    let tab = Span::styled(words.title, tab_style());
    frame.render_widget(Paragraph::new(Line::from(vec![Span::raw(" "), tab])), title);
    let (shown, all) = (picker.shown_count(), picker.count());
    let status = found_of(shown, all, words.noun, !picker.typed().is_empty());
    render_query(frame, picker, words.hint, status, input);
    render_rule(frame, rule);
    let hints = [
        ("Enter", "take", Key::plain(KeyCode::Enter)),
        ("↓", "next", Key::plain(KeyCode::Down)),
        ("↑", "previous", Key::plain(KeyCode::Up)),
        ("Esc", "back", Key::plain(KeyCode::Esc)),
    ];
    let keys = render_clickable_keys(frame, &hints, keys);
    if shown == 0 {
        render_nothing(frame, NOTHING, words.nothing, rows);
        return ((rows, 0), keys);
    }
    let height = usize::from(rows.height);
    let top = scrolled_to(0, picker.selected(), height);
    let lines: Vec<Line> = picker
        .shown()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, item)| {
            let is_selected = index == picker.selected();
            picker_line(is_selected, row(item), rows.width.into())
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    ((rows, top), keys)
}

/// A row, as wide as the list; the selected one's highlight goes under its own colours.
fn picker_line(is_selected: bool, row: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let bar = if is_selected { SELECTED_BAR } else { " " };
    let mut line = Line::from(vec![Span::styled(bar, accent_style()), Span::raw(" ")]);
    line.spans.extend(row);
    line.push_span(" ".repeat(width.saturating_sub(line.width())));
    if is_selected {
        line = line.patch_style(selection_style());
    }
    line
}
