//! Git blame as drawn: the column beside a file's line numbers (one label for each run of
//! lines with the same commit, a bar along all of them), and the card about one line.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::conflicts::Drawn;
use super::diff::{added_style, code_line, removed_style, text_width};
use super::help::wrapped;
use super::search::{ClickableKey, accent_style, render_clickable_keys, title_style};
use super::settings::fit;
use super::theme::{self, dim_hint_style};
use crate::blame_card::{BlameCard, Change, Content};
use crate::git::blame::{Blame, BlameCommit};
use crate::input::Key;
use crate::text::counted;

/// A longer name is cut.
const MOST_NAME: usize = 16;
/// The longest age: `59 minutes`.
const AGE_WIDTH: usize = 10;
/// Narrower windows leave the name out, then the age too.
const NAME_MIN_WINDOW: u16 = 80;
const AGE_MIN_WINDOW: u16 = 50;
const BAR: &str = "▎";
const CARD_WIDTH: u16 = 76;
/// Rows of the message shown under its first line.
const MOST_MESSAGE: usize = 6;

/// What the column shows of each commit, for a window.
#[derive(Clone, Copy)]
pub(super) struct Column {
    name: usize,
    has_age: bool,
}

impl Column {
    pub fn new(blame: &Blame, window_width: u16) -> Self {
        let has_name = window_width >= NAME_MIN_WINDOW;
        Self {
            name: if has_name {
                blame.author_width().min(MOST_NAME)
            } else {
                0
            },
            has_age: window_width >= AGE_MIN_WINDOW,
        }
    }

    /// Its columns, the empty one before the line numbers included.
    pub fn width(self) -> usize {
        let name = if self.name > 0 { self.name + 2 } else { 0 };
        let age = if self.has_age { AGE_WIDTH + 1 } else { 0 };
        2 + name + age
    }

    /// `line`'s part: the bar, and the label where a run of lines starts (`above` is the line
    /// drawn over it). `current` is the commit of the cursor's line, whose lines are lit.
    pub fn cell(
        self,
        blame: &Blame,
        line: usize,
        above: Option<usize>,
        current: Option<&str>,
    ) -> Vec<Span<'static>> {
        let hash = |line| blame.line(line).map(|commit| commit.hash.as_str());
        let commit = blame.line(line);
        let is_start = above.is_none_or(|above| hash(above) != hash(line));
        let is_lit = current.is_some() && hash(line) == current;
        let (bar, name_style) = match commit {
            Some(_) if is_lit => (accent_style(), Style::new().fg(theme::active().text_bright)),
            Some(commit) => (age_style(blame, commit), age_style(blame, commit)),
            None => (dim_hint_style(), dim_hint_style()),
        };
        let bar = Span::styled(BAR, bar);
        let room = self.width() - 2;
        let label = match commit.filter(|_| is_start && room > 0) {
            Some(commit) => {
                let mut label = Vec::new();
                if self.name > 0 {
                    let name = padded(&commit.author, self.name + 2, self.name);
                    label.push(Span::styled(name, name_style));
                }
                let age = commit.age();
                let age = age.strip_suffix(" ago").unwrap_or(&age);
                label.push(Span::styled(
                    padded(age, AGE_WIDTH + 1, AGE_WIDTH),
                    dim_hint_style(),
                ));
                label
            }
            None => {
                let text = match commit {
                    None if is_start && self.name > 0 => "not committed",
                    None if is_start && room > 0 => "changed",
                    _ => "",
                };
                vec![Span::styled(padded(text, room, room), dim_hint_style())]
            }
        };
        let mut cell = vec![bar];
        cell.extend(label);
        if is_lit {
            for span in &mut cell {
                span.style = span.style.patch(super::window::current_line_style());
            }
        }
        cell.push(Span::raw(" "));
        cell
    }
}

/// `text` cut to `most` columns, filled up to `width`.
fn padded(text: &str, width: usize, most: usize) -> String {
    let text = fit(text, most);
    let missing = width.saturating_sub(text.width());
    format!("{text}{}", " ".repeat(missing))
}

/// From a file's newest change to its oldest: warm and bright, then greyer.
fn age_style(blame: &Blame, commit: &BlameCommit) -> Style {
    let ages = theme::active().annotation_ages;
    let last = ages.len() - 1;
    let step = (blame.age(commit) * last as f32).round() as usize;
    Style::new().fg(ages[step.min(last)])
}

/// Draws the card in `area`, under the line it is about (`cursor`: where that is on screen),
/// or over it when there is more room; returns its area and its keys.
pub fn render(
    frame: &mut Frame,
    card: &BlameCard,
    cursor: Option<(u16, u16)>,
    area: Rect,
) -> Drawn {
    let width = CARD_WIDTH.min(area.width);
    let lines = card_lines(card, usize::from(width).saturating_sub(4));
    // the frame, an empty row and the keys
    let height = (lines.len() as u16 + 4).min(area.height);
    let (x, y) = cursor.unwrap_or((area.x, area.y));
    let (above, below) = (
        y.saturating_sub(area.y),
        area.bottom().saturating_sub(y + 1),
    );
    let top = if below >= height || below >= above {
        (y + 1).min(area.bottom() - height)
    } else {
        y.saturating_sub(height).max(area.y)
    };
    let place = Rect::new(x.min(area.right() - width), top, width, height);
    let inner = super::popup_frame::popup_frame(frame, place, "");
    let [body, _, keys] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(lines), body);
    let mut hints: Vec<ClickableKey> = Vec::new();
    match &card.content {
        Content::Loading => {}
        Content::Commit { .. } => hints.extend([
            ("Enter", "open in the Git panel", Key::plain(KeyCode::Enter)),
            ("y", "copy hash", Key::char('y')),
        ]),
        Content::Edited(change) => {
            if change.is_some() {
                hints.push(("Enter", "open the diff", Key::plain(KeyCode::Enter)));
            }
        }
    }
    hints.push(("Esc", "close", Key::plain(KeyCode::Esc)));
    let keys = render_clickable_keys(frame, &hints, keys);
    ((place, 0), keys)
}

/// The card's text, `width` columns wide after the one it starts at.
fn card_lines(card: &BlameCard, width: usize) -> Vec<Line<'static>> {
    let text = |text: String, style| Line::styled(format!(" {text}"), style);
    let paragraph = |lines: &mut Vec<Line<'static>>, words: &str, style| {
        let wrapped = wrapped(words, width.max(10));
        lines.extend(wrapped.into_iter().map(|line| text(line, style)));
    };
    let mut lines = Vec::new();
    match &card.content {
        Content::Loading => {
            lines.push(text("Reading the file's history…".into(), dim_hint_style()));
        }
        Content::Commit {
            commit,
            message,
            change,
        } => {
            let mut words = message.lines();
            paragraph(&mut lines, words.next().unwrap_or(""), title_style());
            lines.push(Line::from(vec![
                Span::raw(format!(" {}", commit.author)),
                Span::styled(
                    format!(
                        "   {}   {}   {}",
                        commit.age(),
                        commit.date,
                        commit.short_hash()
                    ),
                    dim_hint_style(),
                ),
            ]));
            let mut body = Vec::new();
            for line in words.skip_while(|line| line.trim().is_empty()) {
                paragraph(&mut body, line, Style::new());
            }
            if !body.is_empty() {
                lines.push(Line::raw(""));
                if body.len() > MOST_MESSAGE {
                    body.truncate(MOST_MESSAGE - 1);
                    body.push(text("…".into(), dim_hint_style()));
                }
                lines.extend(body);
            }
            if commit.is_first() {
                lines.push(Line::raw(""));
                lines.push(text("This commit added the file.".into(), dim_hint_style()));
            } else if let Some(change) = change {
                lines.push(Line::raw(""));
                lines.extend(change_lines(change, width));
            }
        }
        Content::Edited(change) => {
            lines.push(text("Not committed yet".into(), title_style()));
            if let Some(change) = change {
                lines.push(Line::raw(""));
                lines.extend(change_lines(change, width));
            }
        }
    }
    lines
}

/// The change's old lines, then its new ones, without the indent they share.
fn change_lines(change: &Change, width: usize) -> Vec<Line<'static>> {
    let view = &change.view;
    let rows = || change.rows.clone();
    let sides = rows()
        .filter_map(|row| view.old_side(row))
        .map(|side| ("- ", side, removed_style()))
        .chain(
            rows()
                .filter_map(|row| view.new_side(row))
                .map(|side| ("+ ", side, added_style())),
        );
    let sides: Vec<_> = sides.collect();
    let indent = sides
        .iter()
        .filter(|(_, side, _)| !side.text.trim().is_empty())
        .map(|(_, side, _)| {
            let code = side.text.trim_start();
            text_width(&side.text[..side.text.len() - code.len()])
        })
        .min()
        .unwrap_or(0);
    let mut lines: Vec<Line> = sides
        .into_iter()
        .map(|(sign, side, style)| {
            let room = width.saturating_sub(sign.len());
            let mut line = code_line(side.text, side.highlights, style, &[], indent, room);
            line.spans.insert(0, Span::styled(sign, style));
            line.spans.insert(0, Span::raw(" "));
            line
        })
        .collect();
    if change.hidden > 0 {
        let more = format!(" ⋯ {}", counted(change.hidden, "more line"));
        lines.push(Line::styled(more, dim_hint_style()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit_all, git_repository, screen_rows};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn drawn(card: &BlameCard, cursor: (u16, u16), width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, card, Some(cursor), frame.area());
            })
            .unwrap();
        screen_rows(terminal.backend().buffer())
    }

    #[test]
    fn the_card_shows_the_message_the_author_and_the_line_before() {
        let dir = git_repository("blame-card", &[("a.txt", "one\n    two\nthree\n")]);
        std::fs::write(dir.join("a.txt"), "one\n    TWO\nthree\n").unwrap();
        commit_all(&dir, "shout\n\nbecause two is loud");
        let path = dir.join("a.txt");
        let blame = Blame::read(&dir, &path).unwrap();
        let text = "one\n    TWO\nthree\n";
        let card_at = |line, text: &str| {
            let mut card = BlameCard::new(path.clone(), line);
            card.fill(&dir, &blame, text);
            card
        };
        let row = |rows: &[String], text: &str| {
            let at = rows.iter().position(|row| row.contains(text));
            at.unwrap_or_else(|| panic!("{text} missing: {rows:#?}"))
        };
        let card = card_at(1, text);
        let rows = drawn(&card, (4, 2), 90, 24);
        assert_eq!(row(&rows, "╭"), 3, "under the cursor's line");
        assert!(row(&rows, " shout") < row(&rows, " t   "));
        row(&rows, "because two is loud");
        assert_eq!(row(&rows, " - two") + 1, row(&rows, " + TWO"));
        row(&rows, "Enter open in the Git panel  y copy hash  Esc close");
        // no room below: over the line
        let rows = drawn(&card, (4, 22), 90, 24);
        assert_eq!(row(&rows, "╰"), 21);

        let rows = drawn(&card_at(0, text), (4, 2), 90, 24);
        row(&rows, "This commit added the file.");
        for (width, height) in [(30, 8), (8, 3), (1, 1)] {
            drawn(&card, (0, 0), width, height);
        }

        // a line typed since shows what it was at the last commit
        let mut blame = Blame::read(&dir, &path).unwrap();
        let text = "one\n    TWO\n3\n";
        blame.follow(1, || text.to_string());
        let mut card = BlameCard::new(path.clone(), 2);
        assert!(row(&drawn(&card, (0, 0), 90, 24), "Reading the file's history") > 0);
        card.fill(&dir, &blame, text);
        let rows = drawn(&card, (0, 0), 90, 24);
        row(&rows, "Not committed yet");
        assert_eq!(row(&rows, " - three") + 1, row(&rows, " + 3"));
    }
}
