//! The Git Branches popup: a filter, New Branch, then Local and Remote
//! branches with what they follow; a branch's actions, a name being typed, or a question.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::SELECTION_STYLE;
use crate::branches::{Branches, Naming, Row, Stage};
use crate::git::remote::Operation;

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const CURRENT_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const BRANCH_ICON: &str = "\u{e725}";
const SEARCH_ICON: &str = "\u{f002}";
const WIDTH: u16 = 64;

/// Draws the popup over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, branches: &Branches, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(" Git Branches ", TITLE_STYLE))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [header, rule, rows] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(BORDER_STYLE),
        rule,
    );
    let width = usize::from(rows.width);
    let (lines, selected) = match branches.stage() {
        Stage::List => {
            input(frame, header, &format!(" {SEARCH_ICON} "), branches.query());
            list(branches, width)
        }
        Stage::Commands { branch, selected } => {
            let name = &branches.branch(*branch).name;
            let title = Line::from(vec![
                Span::styled(format!(" {BRANCH_ICON} {name}"), TITLE_STYLE),
                Span::styled("   Enter: do it   Esc: back", HINT_STYLE),
            ]);
            frame.render_widget(Paragraph::new(title), header);
            let lines = branches
                .command_labels(*branch)
                .into_iter()
                .map(|label| padded(Line::raw(format!("   {label}")), width))
                .collect();
            (lines, Some(*selected))
        }
        Stage::Name { naming, text } => {
            let prompt = match naming {
                Naming::NewBranch { from } => format!(" New branch from '{from}': "),
                Naming::Rename { from } => format!(" Rename '{from}' to: "),
            };
            input(frame, header, &prompt, text);
            let hint = Line::styled("   Enter: create   Esc: back", HINT_STYLE);
            (vec![hint], None)
        }
        Stage::Confirm { question, .. } => {
            frame.render_widget(
                Paragraph::new(Span::styled(format!(" {question}"), TITLE_STYLE)),
                header,
            );
            let hint = Line::styled("   Enter: yes   Esc: no", HINT_STYLE);
            (vec![hint], None)
        }
    };
    let height = usize::from(rows.height);
    let top = selected.map_or(0, |row| row.saturating_sub(height.saturating_sub(1)));
    let shown: Vec<Line> = lines
        .into_iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, line)| {
            if Some(index) == selected {
                line.patch_style(SELECTION_STYLE)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), rows);
    (rows, top)
}

/// The list's lines, and which one is selected.
pub(super) fn list(branches: &Branches, width: usize) -> (Vec<Line<'static>>, Option<usize>) {
    let selected_row = branches.selected_row();
    let rows = branches.rows();
    let selected = rows.iter().position(|row| Some(*row) == selected_row);
    let lines = rows
        .into_iter()
        .map(|row| match row {
            Row::Title(title) => Line::styled(format!(" {title}"), HINT_STYLE),
            Row::Remote(operation) => {
                let icon = match operation {
                    Operation::Update => "↓",
                    Operation::Push => "↑",
                    Operation::Fetch => "⟳",
                };
                padded(
                    Line::raw(format!("   {icon} {}…", operation.label())),
                    width,
                )
            }
            Row::NewBranch => padded(Line::raw("   + New Branch…"), width),
            Row::Branch(index) => {
                let branch = branches.branch(index);
                let (mark, style) = if branch.is_current {
                    ("✓", CURRENT_STYLE)
                } else {
                    (" ", Style::new())
                };
                let name = format!("   {mark} {BRANCH_ICON} {}", branch.name);
                let upstream = format!("{} ", branch.upstream);
                let gap = width.saturating_sub(name.chars().count() + upstream.chars().count());
                Line::from(vec![
                    Span::styled(name, style),
                    Span::raw(" ".repeat(gap)),
                    Span::styled(upstream, HINT_STYLE),
                ])
            }
        })
        .collect();
    (lines, selected)
}

/// A prompt and what is typed after it, with the cursor at its end.
fn input(frame: &mut Frame, area: Rect, prompt: &str, text: &str) {
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(prompt.to_string(), HINT_STYLE),
            Span::raw(text.to_string()),
        ])),
        area,
    );
    let typed = prompt.chars().count() + text.chars().count();
    let column = typed.min(usize::from(area.width).saturating_sub(1)) as u16;
    frame.set_cursor_position((area.x + column, area.y));
}

/// `line` with spaces to `width`, so a selection is highlighted across the popup.
fn padded(mut line: Line<'static>, width: usize) -> Line<'static> {
    let padding = width.saturating_sub(line.width());
    line.spans.push(Span::raw(" ".repeat(padding)));
    line
}

fn popup_area(screen: Rect) -> Rect {
    let width = WIDTH.min(screen.width);
    let height = (screen.height * 3 / 5).clamp(10, 30).min(screen.height);
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height / 8).min(screen.height - height);
    Rect::new(x, y, width, height)
}
