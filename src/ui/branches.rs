//! The Git Branches popup: Update Project, Push and Fetch, New Branch, New Tag and Add
//! Remote, then Local, Remote, Tags and Remotes with what they follow; a branch, tag or
//! remote's actions, a name being typed, or a question. The Git panel's Branches pane shows
//! the same list.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::SELECTION_STYLE;
use crate::branches::{Branches, Naming, Row, Stage, Target};
use crate::git::remote::Operation;

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const CURRENT_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
const BRANCH_ICON: &str = "\u{e725}";
const TAG_ICON: &str = "\u{f02b}";
const REMOTE_ICON: &str = "\u{f0ac}";
/// The dot the Git panel's Log puts before a commit.
const COMMIT_ICON: &str = "\u{25cf}";
const SEARCH_ICON: &str = "\u{f002}";
const WIDTH: u16 = 64;

/// Draws the popup over `screen`; returns the area of its rows and the first one shown.
pub fn render(frame: &mut Frame, branches: &Branches, screen: Rect) -> (Rect, usize) {
    let area = popup_area(screen);
    frame.render_widget(Clear, area);
    // a commit picked in the Git panel's Log is not one of the popup's lists: say what it is
    let title = match branches.stage() {
        Stage::Commands {
            target: Target::Commit,
            ..
        } => " Commit ",
        _ => " Branches, Tags, Remotes ",
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(title, TITLE_STYLE))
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
            list(branches, width, true)
        }
        Stage::Commands { target, selected } => {
            let title = Line::from(vec![
                Span::styled(
                    format!(" {} {}", icon_of(*target), branches.name(*target)),
                    TITLE_STYLE,
                ),
                Span::styled(
                    format!("   Enter: do it   Esc: {}", back_word(branches)),
                    HINT_STYLE,
                ),
            ]);
            frame.render_widget(Paragraph::new(title), header);
            // what the list does not have room for: the remote it follows, the commit it marks
            let detail = branches.detail(*target);
            let mut lines: Vec<Line> = Vec::new();
            if !detail.is_empty() {
                lines.push(Line::styled(format!("   {detail}"), HINT_STYLE));
            }
            lines.extend(
                branches
                    .command_labels(*target)
                    .into_iter()
                    .map(|label| padded(Line::raw(format!("   {label}")), width)),
            );
            let first_command = branches.first_command(*target);
            (lines, Some(*selected + first_command))
        }
        Stage::Name { naming, text } => {
            let (prompt, verb) = match naming {
                Naming::NewBranch { from } => (format!(" New branch from '{from}': "), "create"),
                Naming::Rename { from } => (format!(" Rename '{from}' to: "), "rename"),
                Naming::NewTag { at } => (
                    if at == "HEAD" {
                        " New tag on the last commit: ".to_string()
                    } else {
                        format!(" New tag on '{at}': ")
                    },
                    "create",
                ),
                Naming::AddRemote => (" New remote named: ".to_string(), "continue"),
                Naming::RemoteUrl { name } => (format!(" Address of '{name}': "), "add it"),
                Naming::SetUrl { name } => (format!(" New address of '{name}': "), "change"),
            };
            input(frame, header, &prompt, text);
            let hint = Line::styled(
                format!("   Enter: {verb}   Esc: {}", back_word(branches)),
                HINT_STYLE,
            );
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

/// The word for `<Esc>`: the popup closes when its list is on screen behind it already.
fn back_word(branches: &Branches) -> &'static str {
    if branches.is_over_a_list() {
        "close"
    } else {
        "back"
    }
}

/// The list's lines, and which one is selected. `name_the_upstream` writes out the remote a
/// branch follows; a narrow pane shows only the ↑ ↓ counts.
pub(super) fn list(
    branches: &Branches,
    width: usize,
    name_the_upstream: bool,
) -> (Vec<Line<'static>>, Option<usize>) {
    let selected_row = branches.selected_row();
    let rows = branches.rows();
    let selected = rows.iter().position(|row| Some(*row) == selected_row);
    let lines = rows
        .into_iter()
        .map(|row| match row {
            Row::Title(title) => Line::styled(format!(" {title}"), HINT_STYLE),
            Row::More(left) => padded(
                // short: the Git panel's Branches pane is narrow
                Line::styled(format!("    … {left} more — type"), HINT_STYLE),
                width,
            ),
            Row::Operation(operation) => {
                let icon = match operation {
                    Operation::Update => "↓",
                    Operation::Push => "↑",
                    Operation::ForcePush => "↥",
                    Operation::PushTags => "⇑",
                    Operation::Fetch => "⟳",
                };
                padded(
                    Line::raw(format!("   {icon} {}…", operation.label())),
                    width,
                )
            }
            Row::NewBranch => padded(Line::raw("   + New Branch…"), width),
            Row::NewTag => padded(Line::raw(format!("   + {TAG_ICON} New Tag…")), width),
            Row::AddRemote => padded(Line::raw(format!("   + {REMOTE_ICON} Add Remote…")), width),
            Row::Branch(index) => {
                let branch = branches.branch(index);
                let (mark, style) = if branch.is_current {
                    ("✓", CURRENT_STYLE)
                } else {
                    (" ", Style::new())
                };
                let name = format!("   {mark} {BRANCH_ICON} {}", branch.name);
                let note = if name_the_upstream {
                    branch.upstream_label()
                } else {
                    branch.counts()
                };
                right(vec![Span::styled(name, style)], &note, width)
            }
            Row::Tag(index) => {
                let tag = branches.tag(index);
                right(
                    vec![Span::raw(format!("   {TAG_ICON} {}", tag.name))],
                    &tag.commit,
                    width,
                )
            }
            Row::Remote(index) => {
                let remote = branches.remote(index);
                right(
                    vec![Span::raw(format!("   {REMOTE_ICON} {}", remote.name))],
                    &remote.url,
                    width,
                )
            }
        })
        .collect();
    (lines, selected)
}

/// A row: its name, then `note` (what it follows, its commit, its address) at the right edge.
fn right(name: Vec<Span<'static>>, note: &str, width: usize) -> Line<'static> {
    let used: usize = name.iter().map(Span::width).sum();
    let gap = width.saturating_sub(used + note.chars().count());
    let mut spans = name;
    spans.push(Span::raw(" ".repeat(gap)));
    spans.push(Span::styled(note.to_string(), HINT_STYLE));
    Line::from(spans)
}

/// The icon of a branch, tag or remote.
fn icon_of(target: Target) -> &'static str {
    match target {
        Target::Branch(_) => BRANCH_ICON,
        Target::Tag(_) => TAG_ICON,
        Target::Remote(_) => REMOTE_ICON,
        Target::Commit => COMMIT_ICON,
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::git::branch::Branch;
    use crate::git::remotes::Remote;
    use crate::git::tag::Tag;

    fn one_of_each() -> Branches {
        Branches::new(
            vec![Branch {
                name: "main".into(),
                is_remote: false,
                is_current: true,
                upstream: "origin/main".into(),
                ahead: 1,
                behind: 2,
            }],
            vec![Tag {
                name: "v1.0".into(),
                commit: "1a2b3c4".into(),
            }],
            vec![Remote {
                name: "origin".into(),
                url: "https://example.org/yked".into(),
            }],
        )
    }

    #[test]
    fn a_cut_group_says_to_type() {
        let many: Vec<Branch> = (0..45)
            .map(|n| Branch {
                name: format!("branch-{n}"),
                is_remote: false,
                is_current: false,
                upstream: String::new(),
                ahead: 0,
                behind: 0,
            })
            .collect();
        let popup = Branches::new(many, Vec::new(), Vec::new());
        let (lines, _) = list(&popup, 30, true);
        assert!(format!("{lines:?}").contains("5 more"), "{lines:?}");
    }

    #[test]
    fn a_branchs_actions_tell_which_remote_branch_it_follows() {
        let mut popup = one_of_each();
        popup.opened_over_a_list();
        popup.select_row(Row::Branch(0));
        popup.open();
        let mut terminal = Terminal::new(TestBackend::new(64, 14)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &popup, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows: Vec<String> = (0..14)
            .map(|y| (0..64).map(|x| screen[(x, y)].symbol()).collect())
            .collect();
        assert!(
            rows.concat().contains("follows origin/main ↑1 ↓2"),
            "{rows:?}"
        );
    }

    #[test]
    fn the_hint_says_esc_closes_when_the_list_is_behind_the_popup() {
        let mut popup = one_of_each();
        popup.opened_over_a_list();
        popup.select_row(Row::NewBranch);
        popup.open();
        let mut terminal = Terminal::new(TestBackend::new(64, 14)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &popup, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows: Vec<String> = (0..14)
            .map(|y| (0..64).map(|x| screen[(x, y)].symbol()).collect())
            .collect();
        assert!(rows.concat().contains("Esc: close"), "{rows:?}");
    }

    #[test]
    fn the_narrow_list_keeps_only_the_counts_of_what_it_follows() {
        let as_text = |lines: Vec<Line<'static>>| -> Vec<String> {
            lines
                .iter()
                .map(|line| {
                    line.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect()
                })
                .collect()
        };
        let wide = as_text(list(&one_of_each(), 40, true).0);
        let row = wide
            .iter()
            .find(|line| line.contains("main"))
            .expect("the branch row");
        assert!(row.contains("origin/main ↑1 ↓2"), "{row}");

        let narrow = as_text(list(&one_of_each(), 28, false).0);
        let row = narrow
            .iter()
            .find(|line| line.contains("main"))
            .expect("the branch row");
        assert!(row.contains("↑1 ↓2"), "{row}");
        assert!(!row.contains("origin/"), "the name is too long here: {row}");
    }

    #[test]
    fn the_list_groups_its_rows_and_notes_their_commit_and_address() {
        let (lines, selected) = list(&one_of_each(), 40, true);
        let text: Vec<String> = lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect();
        assert_eq!(selected, Some(0), "Update Project is first");
        for expected in ["main", "v1.0", "1a2b3c4", "https://example.org/yked"] {
            assert!(
                text.iter().any(|line| line.contains(expected)),
                "{expected} missing from {text:?}"
            );
        }
        for group in ["Local", "Tags", "Remotes"] {
            assert!(
                text.iter().any(|line| line.trim() == group),
                "{group} missing from {text:?}"
            );
        }
    }
}
