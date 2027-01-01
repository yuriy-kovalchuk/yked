//! The Commit window: the message on top, the changed files under it with the selected one's
//! diff beside them, and the focused pane's keys along the bottom.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::branches::{BRANCH_ICON, current_style, danger_style};
use super::change_tree::{count_spans, file_line, folder_line};
use super::diff_pane::{self, Marks, TICK_END};
use super::project::{separator_style, unfocused_selection_style};
use super::search::{
    KeyHint, SELECTED_BAR, accent_style, render_keys, render_nothing, render_rule, tab_style,
    title_style,
};
use super::text_line::{scrolled_to, selected_cols, selection_style};
use super::theme::{dim_hint_style, hint_style};
use crate::change_tree::DisplayRow;
use crate::commit::{CommitPanel, Pane};
use crate::git::Status;
use crate::input::Key;
use crate::session::MouseTarget;
use crate::text::counted;

/// The message grows with its text between these many lines.
const MESSAGE_LINES: (usize, usize) = (2, 8);
/// Longer first lines are cut in git's logs and on code hosts.
const SUBJECT_LENGTH: usize = 72;
/// Columns kept free at the message's right for the length of its first line.
const COUNTER_WIDTH: usize = 8;
/// Columns the file list takes; the diff gets the rest.
const LEFT_MIN_WIDTH: u16 = 34;
const LEFT_MAX_WIDTH: u16 = 60;

/// The window as drawn.
#[derive(Clone, Copy)]
pub struct CommitView<'a> {
    pub panel: &'a CommitPanel,
    pub has_focus: bool,
}

impl CommitView<'_> {
    fn is_in(&self, pane: Pane) -> bool {
        self.has_focus && self.panel.pane() == pane
    }
}

/// Where the window was drawn, for the mouse.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// The whole window: a click outside closes it.
    pub area: Rect,
    /// The file list, and the display row each of its lines is (group titles none).
    pub rows: Rect,
    pub files: Vec<Option<usize>>,
    /// The diff's lines, and the first shown; None while there is no diff.
    pub diff: Option<(Rect, usize)>,
    pub message: Rect,
    /// The keys along the bottom.
    pub keys: Vec<(Rect, Key)>,
}

impl Drawn {
    /// What a click at `point` is on, inside the window.
    pub fn target_at(&self, point: Position) -> Option<MouseTarget> {
        if let Some((_, key)) = self.keys.iter().find(|(area, _)| area.contains(point)) {
            return Some(MouseTarget::Key(*key));
        }
        if self.message.contains(point) {
            return Some(MouseTarget::CommitMessage);
        }
        if let Some((area, top)) = self.diff.filter(|(area, _)| area.contains(point)) {
            return Some(MouseTarget::CommitDiffLine {
                line: top + usize::from(point.y - area.y),
                on_tick: point.x - area.x < TICK_END,
            });
        }
        if !self.rows.contains(point) {
            return None;
        }
        let row = (*self.files.get(usize::from(point.y - self.rows.y))?)?;
        Some(MouseTarget::CommitFile {
            row,
            on_tick: point.x - self.rows.x < TICK_END,
        })
    }
}

/// Draws the window over `screen`; `git` tells which branch the commit goes on.
pub fn render(frame: &mut Frame, view: CommitView, git: Option<&Status>, screen: Rect) -> Drawn {
    let area = popup_area(screen);
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let lines = view.panel.message_box().editor().buffer().line_count();
    let message_height = lines.clamp(MESSAGE_LINES.0, MESSAGE_LINES.1) as u16;
    let [title, _, message, rule, body, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(message_height),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let summary = summary_line(view.panel, git, title.width.into());
    frame.render_widget(Paragraph::new(summary), title);
    render_message(frame, view, message);
    render_rule(frame, rule);
    let left_width = (body.width * 2 / 5).clamp(LEFT_MIN_WIDTH, LEFT_MAX_WIDTH);
    let [rows, divider, diff] = Layout::horizontal([
        Constraint::Length(left_width),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(body);
    let bar = vec![Line::raw("│"); divider.height.into()];
    frame.render_widget(Paragraph::new(bar).style(separator_style()), divider);
    let files = render_files(frame, view, rows);
    let marks = Marks {
        is_by_line: view.panel.is_by_line(),
        is_taken: Some(&|path, line| view.panel.is_line_taken(path, line)),
    };
    let diff = diff_pane::render(frame, &view.panel.diff, view.is_in(Pane::Diff), marks, diff);
    let hints = hints(view.panel);
    let labels: Vec<KeyHint> = hints.iter().map(|&(name, does, _)| (name, does)).collect();
    let keys = render_keys(frame, &labels, keys)
        .into_iter()
        .zip(hints.iter().map(|&(_, _, key)| key))
        .collect();
    Drawn {
        area,
        rows,
        files,
        diff,
        message,
        keys,
    }
}

/// Centred, a little above the middle: most of the screen, for the list and the diff.
fn popup_area(screen: Rect) -> Rect {
    let width = (screen.width * 9 / 10).clamp(60, 200);
    let height = (screen.height * 8 / 10).clamp(16, 60);
    super::popup_frame::popup_area(screen, width, height, |free| free / 3)
}

/// `Commit`, or `Amend` while the last one is rewritten; at the right what goes into it, and
/// the branch it goes on.
fn summary_line(panel: &CommitPanel, git: Option<&Status>, width: usize) -> Line<'static> {
    let title = if panel.is_amend() {
        " Amend the last commit "
    } else {
        " Commit "
    };
    let mut line = Line::from(vec![Span::raw(" "), Span::styled(title, tab_style())]);
    let (files, added, removed) = panel.ticked();
    let all = panel.rows().len();
    let mut parts = vec![Span::raw(format!("{files} of {}", counted(all, "file")))];
    parts.extend(count_spans(added, removed));
    if let Some(git) = git {
        let mut branch = format!("{BRANCH_ICON} {}", git.branch);
        for (arrow, count) in [('↓', git.behind), ('↑', git.ahead)] {
            if count > 0 {
                branch.push_str(&format!(" {arrow}{count}"));
            }
        }
        parts.push(Span::styled("   on ", dim_hint_style()));
        parts.push(Span::styled(branch, current_style()));
    }
    // the branch goes first where there is no room for it all
    let room = width.saturating_sub(line.width() + 2);
    while parts.iter().map(Span::width).sum::<usize>() > room && !parts.is_empty() {
        parts.pop();
    }
    let used: usize = parts.iter().map(Span::width).sum();
    line.push_span(" ".repeat(width.saturating_sub(line.width() + used + 1)));
    line.spans.extend(parts);
    line
}

/// The focused pane's keys: as written, what each does, and the key a click on it presses.
fn hints(panel: &CommitPanel) -> Vec<(&'static str, &'static str, Key)> {
    use ratatui::crossterm::event::KeyCode::{Enter, Esc, Tab};
    let amend = if panel.is_amend() {
        "new commit"
    } else {
        "amend"
    };
    let (tab, esc) = (Key::plain(Tab), Key::plain(Esc));
    let commit = [
        ("c", "commit", Key::char('c')),
        ("P", "commit and push", Key::char('P')),
    ];
    match panel.pane() {
        Pane::Files => {
            let has_diff = panel.preview().is_some_and(|it| it.block_count > 0);
            let next = if has_diff { "diff" } else { "message" };
            let mut keys = commit.to_vec();
            keys.push(("Space", "tick", Key::char(' ')));
            if panel.is_folder_selected() {
                keys.push(("Enter", "open or close", Key::plain(Enter)));
            }
            keys.extend([
                ("Tab", next, tab),
                ("i", "message", Key::char('i')),
                ("a", "all", Key::char('a')),
                ("A", amend, Key::char('A')),
                ("Esc", "close", esc),
            ]);
            if !panel.is_folder_selected() {
                keys.push(("d", "roll back", Key::char('d')));
                keys.push(("Enter", "side by side", Key::plain(Enter)));
            }
            keys
        }
        Pane::Diff => {
            let (tick, by_line, back) = if panel.is_by_line() {
                ("tick line", "whole changes", "whole changes")
            } else {
                ("tick change", "line by line", "files")
            };
            let mut keys = vec![
                ("Space", tick, Key::char(' ')),
                ("j", "next", Key::char('j')),
                ("k", "previous", Key::char('k')),
                ("v", by_line, Key::char('v')),
                ("Tab", "message", tab),
                ("Esc", back, esc),
            ];
            keys.extend(commit);
            keys
        }
        Pane::Message => {
            let is_normal = panel.message_box().editor().mode() == crate::vim::Mode::Normal;
            let back = if is_normal { "files" } else { "normal mode" };
            vec![
                ("Ctrl+C", "commit", Key::ctrl('c')),
                ("Ctrl+P", "commit and push", Key::ctrl('p')),
                ("Tab", "files", tab),
                ("Ctrl+A", amend, Key::ctrl('a')),
                ("Esc", back, esc),
            ]
        }
    }
}

/// The changes, then the new files, each a tree of folders; returns the display row each
/// shown line is.
fn render_files(frame: &mut Frame, view: CommitView, area: Rect) -> Vec<Option<usize>> {
    let panel = view.panel;
    if panel.rows().is_empty() {
        let hint = "Every file is as in the last commit";
        render_nothing(frame, "Nothing to commit", hint, area);
        return Vec::new();
    }
    let width = usize::from(area.width);
    let tracked = panel.tracked_display();
    let mut lines: Vec<(Line, Option<usize>)> = Vec::new();
    for (index, row) in panel.display().iter().enumerate() {
        if index == tracked && index > 0 {
            lines.push((Line::raw(""), None));
        }
        if index == 0 || index == tracked {
            let title = if index < tracked {
                " Changes"
            } else {
                " New files"
            };
            lines.push((Line::styled(title, title_style()), None));
        }
        let mut line = match row {
            DisplayRow::Folder { .. } => {
                let tick = Some(panel.folder_tick(index));
                folder_line(row, tick, panel.folder_counts(index), width)
            }
            DisplayRow::File { index, depth } => {
                let change = &panel.rows()[*index];
                let tick = Some(panel.file_tick(&change.path));
                file_line(change, *depth, tick, panel.counts_of(&change.path), width)
            }
        };
        if index == panel.selected() {
            let selection = if view.is_in(Pane::Files) {
                line.spans[0] = Span::styled(SELECTED_BAR, accent_style());
                selection_style()
            } else {
                unfocused_selection_style()
            };
            line = line.patch_style(selection);
        }
        lines.push((line, Some(index)));
    }
    let height = area.height.into();
    let is_selected = |(_, file): &(Line, Option<usize>)| *file == Some(panel.selected());
    // the first row's title comes into view with it
    let at = match panel.selected() {
        0 => 0,
        _ => lines.iter().position(is_selected).unwrap_or(0),
    };
    let top = scrolled_to(panel.scroll.get(), at, height);
    panel.scroll.set(top);
    let (shown, files): (Vec<Line>, _) = lines.into_iter().skip(top).take(height).unzip();
    frame.render_widget(Paragraph::new(shown), area);
    files
}

/// The message: its text, scrolled to keep the cursor in view, with the selection; the length
/// of its first line; while it is being edited, the cursor and its vim mode.
fn render_message(frame: &mut Frame, view: CommitView, area: Rect) {
    let panel = view.panel;
    let editor = panel.message_box().editor();
    let buffer = editor.buffer();
    let is_typing = view.is_in(Pane::Message);
    let bar_style = if is_typing {
        accent_style()
    } else {
        separator_style()
    };
    let bar = vec![Line::styled(" ┃", bar_style); area.height.into()];
    frame.render_widget(Paragraph::new(bar), area);
    let area = Rect::new(area.x + 2, area.y, area.width - 2, area.height);
    let is_empty = buffer.line_count() == 1 && buffer.line_len(0) == 0;
    if is_empty && !is_typing {
        let hint = " What does this commit do?";
        frame.render_widget(Paragraph::new(Span::styled(hint, hint_style())), area);
        return;
    }
    let height = usize::from(area.height);
    let cursor = editor.cursor().pos;
    let first = (cursor.line + 1).saturating_sub(height);
    // a long line moves left under the cursor
    let room = usize::from(area.width).saturating_sub(1 + COUNTER_WIDTH);
    let hidden = if is_typing {
        (cursor.col + 1).saturating_sub(room)
    } else {
        0
    };
    let selection = editor.selection().filter(|_| is_typing);
    let shown: Vec<Line> = (first..buffer.line_count().min(first + height))
        .map(|line| {
            let len = buffer.line_len(line);
            let selected = selection.and_then(|range| selected_cols(range, line, len));
            let is_selected =
                |col: usize| selected.as_ref().is_some_and(|cols| cols.contains(&col));
            let mut spans = vec![Span::raw(" ")];
            for (col, c) in buffer
                .line(line)
                .chars()
                .take(len)
                .enumerate()
                .skip(hidden)
                .take(room)
            {
                let style = if is_selected(col) {
                    selection_style()
                } else {
                    Style::new()
                };
                spans.push(Span::styled(c.to_string(), style));
            }
            // a selected line break shows as one cell
            if is_selected(len) {
                spans.push(Span::styled(" ", selection_style()));
            }
            Line::from(spans)
        })
        .collect();
    let last_width = shown.last().map_or(0, Line::width);
    frame.render_widget(Paragraph::new(shown), area);
    let length = buffer.line_len(0);
    if first == 0 && length > 0 {
        let style = if length > SUBJECT_LENGTH {
            danger_style()
        } else {
            dim_hint_style()
        };
        let counter = Line::styled(format!("{length}/{SUBJECT_LENGTH} "), style).right_aligned();
        frame.render_widget(Paragraph::new(counter), Rect { height: 1, ..area });
    }
    if !is_typing {
        return;
    }
    // the box's mode in its bottom right corner, where the text leaves room
    let mode = format!("{} ", editor.mode().label());
    let bottom = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let is_bottom_line_shown = buffer.line_count() - first >= height;
    let room = if is_bottom_line_shown {
        usize::from(area.width).saturating_sub(last_width + 1)
    } else {
        area.width.into()
    };
    if mode.len() <= room {
        frame.render_widget(
            Paragraph::new(Line::styled(mode, hint_style()).right_aligned()),
            bottom,
        );
    }
    let row = (cursor.line - first) as u16;
    let column = (1 + cursor.col - hidden).min(usize::from(area.width) - 1) as u16;
    frame.set_cursor_position((area.x + column, area.y + row));
}
