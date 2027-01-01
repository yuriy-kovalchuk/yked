//! `<Space>us`: the settings panel — the project's toggles in groups with their state as a
//! switch, and the theme with a look at its colours; the selected row marked; `<CR>` toggles
//! a setting or opens the theme picker, `<Esc>` closes. The box is as wide as its longest row,
//! so no theme's name is cut.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::conflicts::Drawn;
use super::palettes;
use super::search::{SELECTED_BAR, accent_style, render_clickable_keys, tab_style, title_style};
use super::text_line::selection_style;
use super::theme::{self, hint_style};
use crate::input::Key;
use crate::settings::Setting;
use crate::settings_panel::{self, LINES, SettingsPanel};

const SWITCH_ON: &str = "\u{f205}";
const SWITCH_OFF: &str = "\u{f204}";
/// Left of a row's name: the selection's bar, then the indent under its heading.
const INDENT: &str = "    ";
/// The least room between a row's name and its value.
const GAP: usize = 4;
/// The theme's colour chips: three cells and a space each.
const CHIPS: &str = "██ ██ ██ ";

/// Draws the popup over `screen`; returns where its lines and its keys are.
pub fn render(frame: &mut Frame, panel: &SettingsPanel, screen: Rect) -> Drawn {
    // the frame, the title and the keys; an empty row under the title and over the keys
    let needed = LINES.len() as u16 + 4;
    let gap = u16::from(screen.height >= needed + 2);
    let area = super::popup_frame::popup_area(screen, width(), needed + 2 * gap, |room| room / 3);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let [title, _, rows, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    let tab = Span::styled(" Settings ", tab_style());
    frame.render_widget(Paragraph::new(Line::from(vec![Span::raw(" "), tab])), title);
    let height = usize::from(rows.height);
    let selected = LINES.iter().position(|&line| panel.is_selected(line));
    let top = super::text_line::scrolled_to(0, selected.unwrap_or(0), height);
    let width = usize::from(rows.width);
    let lines: Vec<Line> = LINES
        .iter()
        .skip(top)
        .take(height)
        .map(|&line| draw_line(panel, line, width))
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    let action = if panel.selected().is_some() {
        "toggle"
    } else {
        "choose theme"
    };
    let hints = [
        ("Enter", action, Key::plain(KeyCode::Enter)),
        ("j", "down", Key::char('j')),
        ("k", "up", Key::char('k')),
        ("Esc", "close", Key::plain(KeyCode::Esc)),
    ];
    let keys = render_clickable_keys(frame, &hints, keys);
    ((rows, top), keys)
}

/// The box's width: room for the longest name beside the longest value, whatever the theme.
fn width() -> u16 {
    let names = Setting::ALL
        .iter()
        .map(|setting| setting.name().width())
        .chain([THEME.width()])
        .max()
        .unwrap_or(0);
    let longest_theme = palettes::all()
        .iter()
        .map(|p| p.name.width())
        .max()
        .unwrap_or(0);
    let values = theme_value_width(longest_theme).max(switch("off").0.width());
    // the frame's edges and a cell of margin inside each
    (INDENT.len() + names + GAP + values + 4) as u16
}

const THEME: &str = "Theme";

fn draw_line(panel: &SettingsPanel, line: settings_panel::Line, width: usize) -> Line<'static> {
    let p = theme::active();
    let (name, value): (&str, Vec<Span<'static>>) = match line {
        settings_panel::Line::Gap => return Line::raw(""),
        settings_panel::Line::Heading(title) => {
            return Line::styled(format!("  {title}"), title_style());
        }
        settings_panel::Line::Setting(setting) => {
            let (text, style) = switch(if panel.is_on(setting) { "on" } else { "off" });
            (setting.name(), vec![Span::styled(text, style)])
        }
        settings_panel::Line::Theme => {
            let name = panel.theme();
            let shown = palettes::named(name).unwrap_or_else(theme::active);
            let chips: Vec<_> = CHIPS.split_inclusive(' ').collect();
            let mut value: Vec<Span> = [shown.keyword, shown.string, shown.number]
                .into_iter()
                .zip(chips)
                .map(|(color, chip)| Span::styled(chip, Style::new().fg(color)))
                .collect();
            value.push(Span::styled(
                name.to_string(),
                Style::new().fg(p.foreground),
            ));
            value.push(Span::styled(" ›", hint_style()));
            (THEME, value)
        }
    };
    let selected = panel.is_selected(line);
    let value_width: usize = value.iter().map(|span| span.content.width()).sum();
    // the name gives way first when the screen is too narrow for both
    let room = width.saturating_sub(INDENT.len() + value_width + 2);
    let name = fit(name, room);
    let padding = width.saturating_sub(INDENT.len() + name.width() + value_width + 1);
    let bar = if selected {
        Span::styled(SELECTED_BAR, accent_style())
    } else {
        Span::raw(" ")
    };
    let name_style = if selected {
        Style::new().fg(p.text_bright).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(p.foreground)
    };
    let mut spans = vec![
        bar,
        Span::raw(&INDENT[1..]),
        Span::styled(name, name_style),
        Span::raw(" ".repeat(padding)),
    ];
    spans.extend(value);
    spans.push(Span::raw(" "));
    let line = Line::from(spans);
    if selected {
        line.patch_style(selection_style())
    } else {
        line
    }
}

/// A toggle's state as drawn: its switch and word, lit when on.
pub(super) fn switch(state: &str) -> (String, Style) {
    let p = theme::active();
    if state == "on" {
        (format!("{SWITCH_ON} on "), Style::new().fg(p.link))
    } else {
        (format!("{SWITCH_OFF} off"), Style::new().fg(p.muted))
    }
}

/// The theme row's value for a name `name_width` wide: chips, name, arrow.
fn theme_value_width(name_width: usize) -> usize {
    CHIPS.width() + name_width + " ›".width()
}

/// `text` cut to `room` cells, an ellipsis marking the cut.
pub(super) fn fit(text: &str, room: usize) -> String {
    if text.width() <= room {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        if out.width() + 1 >= room {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn drawn(panel: &SettingsPanel, width: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, panel, frame.area());
            })
            .unwrap();
        crate::testing::screen_rows(terminal.backend().buffer())
    }

    #[test]
    fn the_panel_draws_its_groups_rows_and_states() {
        let panel = SettingsPanel::new(&Settings::new(None));
        let rows = drawn(&panel, 100);
        let text = rows.join("\n");
        assert!(text.contains("Settings"), "{text}");
        for heading in ["  Editor", "  Project tree", "  Appearance"] {
            assert!(text.contains(heading), "{text}");
        }
        let row = |name: &str| rows.iter().find(|row| row.contains(name)).unwrap().clone();
        assert!(row("Relative line numbers").contains(&format!("{SWITCH_OFF} off")));
        assert!(row("Auto-pairs").contains(&format!("{SWITCH_ON} on")));
        assert!(row("Show whitespace").contains(&format!("{SWITCH_OFF} off")));
        assert!(row("Show ignored files").contains("off"));
        assert!(row("Theme").contains("graphite ›"));
        // the first row is selected, and the hint names what Enter does there
        assert!(row("Relative line numbers").contains('▌'));
        assert!(text.contains("Enter toggle"), "{text}");
    }

    #[test]
    fn the_longest_theme_name_fits_without_being_cut() {
        let mut settings = Settings::new(None);
        let longest = palettes::all()
            .iter()
            .map(|p| p.name)
            .max_by_key(|name| name.len())
            .unwrap();
        settings.set_theme(longest);
        let mut panel = SettingsPanel::new(&settings);
        panel.move_by(99);
        let rows = drawn(&panel, 100);
        let theme = rows.iter().find(|row| row.contains("Theme")).unwrap();
        assert!(theme.contains(&format!("{longest} ›")), "{theme}");
        assert!(rows.join("\n").contains("Enter choose theme"));
    }

    #[test]
    fn a_narrow_screen_cuts_the_names_and_keeps_the_values() {
        let panel = SettingsPanel::new(&Settings::new(None));
        let rows = drawn(&panel, 30);
        let relative = rows.iter().find(|row| row.contains("Relative")).unwrap();
        assert!(relative.contains('…'), "{relative}");
        assert!(
            relative.contains(&format!("{SWITCH_OFF} off")),
            "{relative}"
        );
    }

    #[test]
    fn cutting_marks_the_cut() {
        assert_eq!(fit("Theme", 10), "Theme");
        assert_eq!(fit("Relative line numbers", 8), "Relativ…");
    }
}
