//! The Git panel: the branches at the left; the log with its graph; under it the selected
//! commit, its message and files, with the selected file's diff beside them; along the bottom
//! the keys of the focused pane.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::branches::{self, BRANCH_ICON, TAG_ICON, current_style};
use super::change_tree::{count_spans, file_line, folder_line};
use super::diff_pane::{self, Marks};
use super::help::{fitted, wrapped};
use super::project::{separator_style, unfocused_selection_style};
use super::search::{
    ClickableKey, SELECTED_BAR, accent_style, render_clickable_keys, render_nothing, render_rule,
    tab_style, title_style,
};
use super::text_line::{scrolled_to, selection_style};
use super::theme::{self, dim_hint_style};
use crate::branches::Row;
use crate::change_tree::DisplayRow;
use crate::git::graph::Cell as GraphCell;
use crate::git::log::Commit;
use crate::git_panel::{Details, Divider, GitPanel, Pane};
use crate::input::Key;
use crate::popup::QueryInput;
use crate::session::MouseTarget;
use crate::text::counted;

/// The graph's columns at most; a wider graph is cut, as the subject matters more.
const MAX_GRAPH_WIDTH: usize = 24;
/// The author's columns at most, right of the subject; the commit's age is after it.
const AUTHOR_WIDTH: usize = 14;
/// What a subject keeps: beside less, the author goes, then the age.
const MIN_SUBJECT_WIDTH: usize = 24;
/// A branch's or tag's label on a commit is cut to this; more of them than `MAX_LABELS` are
/// counted.
const LABEL_WIDTH: usize = 24;
const MAX_LABELS: usize = 2;

/// Where the panel drew what the mouse can point at.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub dividers: Vec<(Divider, Rect)>,
    pub rows: Vec<Rows>,
    /// The keys along the bottom.
    pub keys: Vec<(Rect, Key)>,
}

/// One pane's drawn rows.
#[derive(Debug, Clone)]
pub struct Rows {
    pub pane: Pane,
    pub area: Rect,
    /// What each screen line is, as the panel numbers the pane's list; empty lines are none.
    pub lines: Vec<Option<usize>>,
}

impl Drawn {
    /// What a mouse event at `point` is on.
    pub fn target_at(&self, point: Position) -> Option<MouseTarget> {
        if let Some((_, key)) = self.keys.iter().find(|(area, _)| area.contains(point)) {
            return Some(MouseTarget::Key(*key));
        }
        let mut dividers = self.dividers.iter();
        if let Some(&(divider, _)) = dividers.find(|(_, area)| area.contains(point)) {
            return Some(MouseTarget::GitEdge {
                divider,
                at: divider.position(point.x, point.y),
            });
        }
        let rows = self.rows.iter().find(|rows| rows.area.contains(point))?;
        let line = (*rows.lines.get(usize::from(point.y - rows.area.y))?)?;
        Some(MouseTarget::GitRow {
            pane: rows.pane,
            line,
        })
    }
}

/// Draws the panel over `screen` (all of it but the status and message lines).
pub fn render(frame: &mut Frame, panel: &GitPanel, screen: Rect) -> Drawn {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let gap = u16::from(inner.height >= super::search::ROOMY_HEIGHT);
    let [title, _, body, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(inner);
    render_title(frame, panel, title);
    let areas = panel.areas(body);
    for &(divider, area) in &areas.dividers {
        if divider == Divider::Commit {
            render_rule(frame, area);
        } else {
            let line = vec![Line::raw("│"); area.height.into()];
            frame.render_widget(Paragraph::new(line).style(separator_style()), area);
        }
    }
    let mut rows = Vec::new();
    if let Some(area) = areas.branches {
        rows.push(render_branches(frame, panel, area));
    }
    if let Some(area) = areas.log {
        rows.push(render_log(frame, panel, area));
    }
    if let Some(details) = panel.details() {
        if let Some(area) = areas.files {
            rows.push(render_files(frame, panel, details, area));
        }
        if let Some(area) = areas.diff {
            rows.push(render_diff(frame, panel, details, area));
        }
    }
    let keys = render_clickable_keys(frame, &hints(panel), keys);
    Drawn {
        dividers: areas.dividers,
        rows,
        keys,
    }
}

/// ` Git log `, which commits it is of and the filter; at the right how many they are, and the
/// branch you are on.
fn render_title(frame: &mut Frame, panel: &GitPanel, area: Rect) {
    let width = usize::from(area.width);
    let mut line = Line::from(vec![
        Span::raw(" "),
        Span::styled(" Git log ", tab_style()),
        Span::styled(format!("  {}", panel.scope()), dim_hint_style()),
    ]);
    let is_filtering = panel.filtering() == Some(Pane::Log);
    let more = if panel.is_complete() { "" } else { "+" };
    let (shown, all) = (panel.shown().count(), panel.commit_count());
    let count = if panel.filter().is_empty() {
        format!("{}{more}", counted(all, "commit"))
    } else {
        format!("{shown} of {}{more}", counted(all, "commit"))
    };
    let mut right = vec![Span::raw(count)];
    if let Some(branch) = panel.branches.current_branch() {
        let on = format!("{BRANCH_ICON} {}{}", branch.name, branch.counts());
        right.push(Span::styled("   on ", dim_hint_style()));
        right.push(Span::styled(on, current_style()));
    }
    // the filter needs its room first
    let filter_width = if is_filtering || !panel.filter().is_empty() {
        24
    } else {
        0
    };
    let room = width.saturating_sub(line.width() + filter_width + 2);
    while right.iter().map(Span::width).sum::<usize>() > room && !right.is_empty() {
        right.pop();
    }
    let right_width = right.iter().map(Span::width).sum::<usize>();
    if filter_width > 0 {
        line.push_span("  ");
        let start = line.width();
        let room = width.saturating_sub(start + right_width + 2);
        let cursor = if is_filtering { panel.cursor() } else { 0 };
        let (slash, text, column) =
            super::popup_frame::input_window(room, "/ ", panel.filter(), cursor);
        line.push_span(Span::styled(slash, accent_style()));
        line.push_span(text);
        if is_filtering {
            let x = area.x + start as u16 + column;
            frame.set_cursor_position((x.min(area.right().saturating_sub(1)), area.y));
        }
    }
    line.push_span(" ".repeat(width.saturating_sub(line.width() + right_width + 1)));
    line.spans.extend(right);
    frame.render_widget(Paragraph::new(line), area);
}

/// Marks the selected line: with the bar and its colour where keys go, else quietly.
fn selected(mut line: Line<'static>, has_focus: bool) -> Line<'static> {
    if !has_focus {
        return line.patch_style(unfocused_selection_style());
    }
    line.spans[0] = Span::styled(SELECTED_BAR, accent_style());
    line.patch_style(selection_style())
}

/// A title in the colour of keys going to its pane.
fn heading_style(has_focus: bool) -> Style {
    if has_focus {
        accent_style().add_modifier(Modifier::BOLD)
    } else {
        title_style()
    }
}

fn render_branches(frame: &mut Frame, panel: &GitPanel, area: Rect) -> Rows {
    let has_focus = panel.pane == Pane::Branches;
    let [title, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let query = panel.branches.query();
    let is_filtering = panel.filtering() == Some(Pane::Branches);
    if is_filtering || !query.is_empty() {
        let cursor = if is_filtering {
            panel.branches.cursor()
        } else {
            0
        };
        let (slash, text, column) =
            super::popup_frame::input_window(usize::from(area.width), " / ", query, cursor);
        let line = Line::from(vec![Span::styled(slash, accent_style()), Span::raw(text)]);
        frame.render_widget(Paragraph::new(line), title);
        if is_filtering {
            let x = title.x + column.min(title.width.saturating_sub(1));
            frame.set_cursor_position((x, title.y));
        }
    } else {
        let heading = Line::styled(" Branches", heading_style(has_focus));
        frame.render_widget(Paragraph::new(heading), title);
    }
    let (lines, selected_row) = branches::list(&panel.branches, usize::from(body.width));
    let at = lines.iter().position(|(row, _)| *row == selected_row);
    let height = usize::from(body.height);
    let top = scrolled_to(0, at.unwrap_or(0), height);
    let (rows, lines): (Vec<Option<usize>>, Vec<Line>) = lines
        .into_iter()
        .skip(top)
        .take(height)
        .map(|(row, line)| {
            if row.is_some() && row == selected_row {
                (row, selected(line, has_focus))
            } else {
                (row, line)
            }
        })
        .unzip();
    if lines.is_empty() {
        let nothing = Line::styled("  Nothing found", dim_hint_style());
        frame.render_widget(Paragraph::new(nothing), body);
    }
    frame.render_widget(Paragraph::new(lines), body);
    Rows {
        pane: Pane::Branches,
        area: body,
        lines: rows,
    }
}

fn render_log(frame: &mut Frame, panel: &GitPanel, area: Rect) -> Rows {
    let height = usize::from(area.height);
    // keep the selection in view, moving as little as possible
    let top = scrolled_to(panel.top.get(), panel.selected(), height);
    panel.top.set(top);
    let shown: Vec<_> = panel.shown().skip(top).take(height).collect();
    if shown.is_empty() {
        render_nothing(
            frame,
            super::search::NOTHING,
            "/ then Esc shows every commit",
            area,
        );
    }
    let graph_width = shown
        .iter()
        .filter_map(|(_, graph)| graph.map(<[GraphCell]>::len))
        .max()
        .unwrap_or(0)
        .min(MAX_GRAPH_WIDTH);
    let widest = |text: fn(&Commit) -> &str| {
        let texts = shown.iter().map(|(commit, _)| text(commit));
        texts.map(|text| Span::raw(text).width()).max().unwrap_or(0)
    };
    let columns = Columns {
        graph: graph_width,
        author: widest(|commit| &commit.author).min(AUTHOR_WIDTH),
        age: widest(|commit| &commit.age),
        width: area.width.into(),
    };
    let lines: Vec<Line> = shown
        .iter()
        .enumerate()
        .map(|(row, (commit, graph))| {
            let line = log_line(panel, commit, graph.unwrap_or_default(), &columns);
            if top + row == panel.selected() {
                selected(line, panel.pane == Pane::Log)
            } else {
                line
            }
        })
        .collect();
    let rows = (top..top + lines.len()).map(Some).collect();
    frame.render_widget(Paragraph::new(lines), area);
    Rows {
        pane: Pane::Log,
        area,
        lines: rows,
    }
}

/// The log's columns, the same in every row.
struct Columns {
    graph: usize,
    author: usize,
    age: usize,
    width: usize,
}

/// A commit's row: its graph, the branches and tags at it, its subject, and at the right who
/// made it and how long ago.
fn log_line(
    panel: &GitPanel,
    commit: &Commit,
    graph: &[GraphCell],
    columns: &Columns,
) -> Line<'static> {
    let mut line = Line::raw(" ");
    for cell in graph.iter().take(columns.graph) {
        let lanes = theme::active().lanes;
        let color = lanes[cell.color % lanes.len()];
        line.push_span(Span::styled(cell.glyph.to_string(), Style::new().fg(color)));
    }
    let gap = columns.graph - graph.len().min(columns.graph);
    line.push_span(" ".repeat(gap + 1));
    // the labels never take the subject's room
    let room = columns.width.saturating_sub(line.width());
    line.spans.extend(labels(panel, commit, room / 2));
    let room = columns.width.saturating_sub(line.width());
    let mut end = vec![
        Span::styled(
            format!(
                "  {:<1$}",
                fitted(&commit.author, columns.author),
                columns.author
            ),
            dim_hint_style(),
        ),
        Span::styled(
            format!("  {:>1$} ", commit.age, columns.age),
            dim_hint_style(),
        ),
    ];
    let end_width = |end: &[Span]| end.iter().map(Span::width).sum::<usize>();
    let wanted = Span::raw(commit.subject.as_str())
        .width()
        .min(MIN_SUBJECT_WIDTH);
    while !end.is_empty() && end_width(&end) + wanted > room {
        end.remove(0);
    }
    let room = room.saturating_sub(end_width(&end));
    let subject = Span::raw(fitted(&commit.subject, room));
    let gap = room.saturating_sub(subject.width());
    line.push_span(subject);
    line.push_span(" ".repeat(gap));
    line.spans.extend(end);
    line
}

/// The branches and tags at a commit, the one you are on first, each with its icon; those there
/// is no room for are counted: `+2`.
fn labels(panel: &GitPanel, commit: &Commit, room: usize) -> Vec<Span<'static>> {
    let current = panel.branches.current_branch().map(|it| it.name.as_str());
    let mut refs: Vec<(u8, &str, Style, &str)> = commit
        .refs
        .iter()
        .map(|name| match name.strip_prefix("tag: ") {
            Some(tag) => (2, TAG_ICON, theme::style_for("string"), tag),
            None if current == Some(name) => (0, BRANCH_ICON, current_style(), name.as_str()),
            None if panel.branches.is_remote_branch(name) => {
                (3, BRANCH_ICON, dim_hint_style(), name.as_str())
            }
            None => {
                let style = Style::new().fg(theme::active().function);
                (1, BRANCH_ICON, style, name.as_str())
            }
        })
        .collect();
    refs.sort_by_key(|&(order, ..)| order);
    let mut spans: Vec<Span> = Vec::new();
    let mut used = 0;
    let mut count = 0;
    for (_, icon, style, name) in &refs {
        let label = format!("{icon} {}  ", fitted(name, LABEL_WIDTH));
        let label = Span::styled(label, *style);
        if count == MAX_LABELS || used + label.width() > room {
            break;
        }
        used += label.width();
        count += 1;
        spans.push(label);
    }
    if count < refs.len() {
        let more = format!("+{}  ", refs.len() - count);
        spans.push(Span::styled(more, dim_hint_style()));
    }
    spans
}

/// The selected commit: its message, as much as half the pane holds, who made it and when; then
/// a line summing up its files, and their tree.
fn render_files(frame: &mut Frame, panel: &GitPanel, details: &Details, area: Rect) -> Rows {
    let has_focus = panel.pane == Pane::Files;
    let width = usize::from(area.width);
    let mut message = message_lines(panel, details, width);
    let most = usize::from(area.height / 2).max(2);
    if message.len() > most {
        // all of it is beside the line that sums up the files
        message.truncate(most - 1);
        message.push(Line::styled(" …", dim_hint_style()));
    }
    let [message_area, _, files_area] = Layout::vertical([
        Constraint::Length(message.len() as u16),
        Constraint::Length(u16::from(area.height >= 8)),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(message), message_area);

    let mut lines = Vec::with_capacity(details.rows.len() + 1);
    let total = details.counts.iter().flatten();
    let (added, removed) = total.fold((0, 0), |sum, (_, &(added, removed))| {
        (sum.0 + added, sum.1 + removed)
    });
    let files = format!(" {}", counted(details.files.len(), "file"));
    let mut sum = Line::from(vec![
        Span::raw(" "),
        Span::styled(files.trim_start().to_string(), title_style()),
    ]);
    sum.spans.extend(count_spans(added, removed));
    sum.push_span(" ".repeat(width.saturating_sub(sum.width())));
    lines.push(sum);
    lines.extend(details.rows.iter().map(|row| match row {
        DisplayRow::Folder { path, .. } => folder_line(row, None, panel.folder_counts(path), width),
        DisplayRow::File { index, depth } => {
            let change = &details.files[*index];
            let counts = details.counts.as_ref();
            let counts = counts.and_then(|it| it.get(&change.path).copied());
            file_line(change, *depth, None, counts, width)
        }
    }));
    let at = panel.selected_file_line();
    if let Some(line) = lines.get_mut(at) {
        *line = selected(std::mem::take(line), has_focus);
    }
    let height = usize::from(files_area.height);
    let top = scrolled_to(panel.file_top.get(), at, height);
    panel.file_top.set(top);
    let shown: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
    let rows = (top..top + shown.len()).map(Some).collect();
    frame.render_widget(Paragraph::new(shown), files_area);
    Rows {
        pane: Pane::Files,
        area: files_area,
        lines: rows,
    }
}

/// The subject, who made the commit and when, then the rest of the message.
fn message_lines(panel: &GitPanel, details: &Details, width: usize) -> Vec<Line<'static>> {
    let room = width.saturating_sub(2).max(10);
    let mut text = details.message.lines();
    let subject = wrapped(text.next().unwrap_or_default(), room);
    let mut lines: Vec<Line> = subject
        .into_iter()
        .map(|line| Line::styled(format!(" {line}"), title_style()))
        .collect();
    if let Some(commit) = panel.selected_commit() {
        let about = format!(
            "{}  {}  {}",
            commit.short_hash(),
            commit.author,
            commit.date
        );
        lines.push(Line::styled(
            format!(" {}", fitted(&about, room)),
            dim_hint_style(),
        ));
    }
    for line in text {
        let rest = wrapped(line, room);
        lines.extend(rest.into_iter().map(|line| Line::raw(format!(" {line}"))));
    }
    lines
}

/// The selected file's diff; the whole message while no file is selected.
fn render_diff(frame: &mut Frame, panel: &GitPanel, details: &Details, area: Rect) -> Rows {
    let has_focus = panel.pane == Pane::Diff;
    let mut drawn = Rows {
        pane: Pane::Diff,
        area,
        lines: Vec::new(),
    };
    let Some(change) = panel.selected_file() else {
        let [title, body] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        let heading = Line::styled(" Message", heading_style(has_focus));
        frame.render_widget(Paragraph::new(heading), title);
        let lines = message_lines(panel, details, area.width.into());
        let most = lines.len().saturating_sub(body.height.into());
        let top = panel.message_top.get().min(most);
        panel.message_top.set(top);
        let shown: Vec<Line> = lines.into_iter().skip(top).collect();
        frame.render_widget(Paragraph::new(shown), body);
        // a click there goes to it
        drawn.lines = vec![Some(0); area.height.into()];
        return drawn;
    };
    if panel.diff.preview().is_none() {
        // still being read
        let name = change
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let heading = Line::styled(format!(" {name}"), title_style());
        frame.render_widget(Paragraph::new(heading), area);
        return drawn;
    }
    let shown = diff_pane::render(frame, &panel.diff, has_focus, Marks::default(), area);
    if let Some((body, top)) = shown {
        drawn.area = body;
        drawn.lines = (top..top + usize::from(body.height)).map(Some).collect();
    }
    drawn
}

/// The focused pane's keys.
fn hints(panel: &GitPanel) -> Vec<ClickableKey> {
    use ratatui::crossterm::event::KeyCode::{Enter, Esc, Tab};
    let (enter, tab, esc) = (Key::plain(Enter), Key::plain(Tab), Key::plain(Esc));
    if panel.filtering().is_some() {
        return vec![
            ("Enter", "keep the filter", enter),
            ("Esc", "clear it", esc),
        ];
    }
    let space = ("Space", "actions", Key::char(' '));
    let mut keys = match panel.pane {
        Pane::Branches => {
            let row = panel.branches.selected_row();
            let name = match row {
                Some(Row::Branch(index)) => Some(&panel.branches.branch(index).name),
                Some(Row::Tag(index)) => Some(&panel.branches.tag(index).name),
                _ => None,
            };
            let new = match row {
                Some(Row::Tag(_) | Row::NewTag) => "new tag",
                Some(Row::Remote(_) | Row::AddRemote) => "add remote",
                _ => "new branch",
            };
            let mut keys = match (row, name) {
                (Some(Row::NewTag | Row::AddRemote), _) => vec![("Enter", new, enter)],
                (Some(Row::Remote(_)), _) => vec![space],
                (_, Some(name)) if panel.branch() == Some(name) => {
                    vec![("Enter", "every branch", enter), space]
                }
                (_, Some(_)) => vec![("Enter", "only its commits", enter), space],
                _ => Vec::new(),
            };
            keys.extend([
                ("n", new, Key::char('n')),
                ("/", "filter", Key::char('/')),
                ("Tab", "log", tab),
                ("Esc", "close", esc),
            ]);
            keys
        }
        Pane::Log => vec![
            ("Enter", "files", enter),
            space,
            ("/", "filter", Key::char('/')),
            ("Tab", "next pane", tab),
            ("t", "tag", Key::char('t')),
            ("Esc", "close", esc),
        ],
        Pane::Files => {
            let open = match panel.selected_row() {
                Some(DisplayRow::File { .. }) => "side by side",
                Some(DisplayRow::Folder { .. }) => "open or close",
                None => "whole message",
            };
            vec![
                ("Enter", open, enter),
                space,
                ("Tab", "diff", tab),
                ("Esc", "log", esc),
            ]
        }
        Pane::Diff if panel.selected_file().is_none() => vec![
            ("j", "down", Key::char('j')),
            ("k", "up", Key::char('k')),
            ("Tab", "branches", tab),
            ("Esc", "files", esc),
        ],
        Pane::Diff => vec![
            ("j", "next", Key::char('j')),
            ("k", "previous", Key::char('k')),
            ("Enter", "side by side", enter),
            ("Tab", "branches", tab),
            ("Esc", "files", esc),
        ],
    };
    keys.extend([
        ("c", "commit", Key::char('c')),
        ("u", "update", Key::char('u')),
        ("p", "push", Key::char('p')),
        ("f", "fetch", Key::char('f')),
        ("P", "force push", Key::char('P')),
        ("T", "push tags", Key::char('T')),
    ]);
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TempDir, commit_all, git_repository, git_repository_with_remote};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// The whole screen drawn `width` wide: its rows, and what the mouse can point at.
    fn drawn(panel: &GitPanel, width: u16, height: u16) -> (Vec<String>, Drawn) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut drawn: Option<Drawn> = None;
        terminal
            .draw(|frame| drawn = Some(render(frame, panel, frame.area())))
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows = crate::testing::screen_rows(screen);
        (rows, drawn.unwrap())
    }

    fn open(dir: &TempDir) -> GitPanel {
        let mut panel = GitPanel::open(dir, None).unwrap();
        panel.wait();
        panel
    }

    fn has(rows: &[String], text: &str) {
        assert!(
            rows.iter().any(|row| row.contains(text)),
            "{text} missing: {rows:#?}"
        );
    }

    #[test]
    fn the_branches_pane_notes_the_commits_to_send_without_the_remote_name() {
        let (dir, _) = git_repository_with_remote("panel-upstream");
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n4\n").unwrap();
        commit_all(&dir, "one more");
        let (rows, _) = drawn(&open(&dir), 140, 40);
        let pane = rows.iter().map(|row| row.chars().take(31).collect());
        let counted: Vec<String> = pane.filter(|row: &String| row.contains('↑')).collect();
        assert_eq!(counted.len(), 1, "the branch's row: {rows:#?}");
        assert!(counted[0].contains("↑1"), "{}", counted[0]);
        assert!(!counted[0].contains("origin/"), "{}", counted[0]);
    }

    #[test]
    fn the_panel_shows_the_log_with_its_graph_and_the_commit_under_it() {
        let dir = git_repository("git-panel-ui", &[("src/a.txt", "1\n")]);
        crate::git::branch::new_branch(&dir, "topic", "main").unwrap();
        std::fs::write(dir.join("src/a.txt"), "2\n").unwrap();
        commit_all(&dir, "on topic");
        crate::git::tag::create(&dir, "v1", "HEAD").unwrap();
        crate::git::run(&dir, &["tag", "v2"]).unwrap();
        crate::git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        let mut merge = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
        merge.extend(["-c", "commit.gpgsign=false", "merge", "-q", "--no-ff"]);
        merge.extend(["-m", "merge topic\n\nIts whole story.", "topic"]);
        crate::git::run(&dir, &merge).unwrap();
        let mut panel = open(&dir);
        let (rows, layout) = drawn(&panel, 150, 30);

        assert!(rows[1].contains(" Git log   all branches"), "{}", rows[1]);
        assert!(rows[1].contains(&format!("3 commits   on {BRANCH_ICON} main")));
        // the graph, then short labels: more than two are counted
        has(&rows, &format!("●─╮ {BRANCH_ICON} main  merge topic"));
        has(&rows, &format!("│ ● {BRANCH_ICON} topic  {TAG_ICON} v"));
        has(&rows, "+1  on topic");
        has(&rows, "●─╯ start");
        // the commit: its message, its files as a tree, the diff of the first
        has(&rows, " merge topic");
        has(&rows, " Its whole story.");
        has(&rows, " 1 file  +1 -1");
        has(&rows, "src");
        let file = rows.iter().find(|row| row.contains("+1 -1 M")).unwrap();
        assert!(file.contains("a.txt"), "{file}");
        has(&rows, "a.txt  1 change");
        has(&rows, "- 1");
        has(&rows, "+ 2");
        has(&rows, "Enter files  Space actions  / filter");
        has(&rows, "u update  p push  f fetch");

        // the mouse: a commit, a file, a line of the diff, a divider, a key
        let target = |text: &str, x_after: u16| {
            let y = rows.iter().rposition(|row| row.contains(text)).unwrap();
            let byte = rows[y].find(text).unwrap();
            let x = rows[y][..byte].chars().count() as u16 + x_after;
            layout.target_at(Position::new(x, y as u16))
        };
        let row = |pane, line| Some(MouseTarget::GitRow { pane, line });
        assert_eq!(target("on topic", 0), row(Pane::Log, 1));
        assert_eq!(target("+1 -1 M", 0), row(Pane::Files, 2));
        assert_eq!(target("+ 2", 0), row(Pane::Diff, 1));
        assert_eq!(target("p push", 0), Some(MouseTarget::Key(Key::char('p'))));
        let (_, line) = layout.dividers[1];
        assert_eq!(
            layout.target_at(Position::new(line.x + 5, line.y)),
            Some(MouseTarget::GitEdge {
                divider: Divider::Commit,
                at: line.y
            })
        );

        // a filter counts what it finds, in place of the graph
        panel.start_filter();
        "topic".chars().for_each(|c| panel.type_char(c));
        let (rows, _) = drawn(&panel, 150, 30);
        assert!(rows[1].contains("/ topic"), "{}", rows[1]);
        assert!(rows[1].contains("2 of 3 commits"), "{}", rows[1]);
        has(&rows, "Enter keep the filter  Esc clear it");
        // every size draws
        for (width, height) in [(80, 24), (60, 12), (20, 6), (1, 1)] {
            for _ in 0..4 {
                drawn(&panel, width, height);
                panel.next_pane();
            }
        }
    }

    #[test]
    fn a_narrow_log_gives_its_room_to_the_subject() {
        let dir = git_repository("narrow-log", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "a subject long enough to need most of the row");
        let panel = open(&dir);
        let age = panel.shown().next().unwrap().0.age.clone();
        assert!(!age.is_empty());
        let row = |width| {
            let (rows, _) = drawn(&panel, width, 12);
            rows.into_iter()
                .find(|row| row.contains("a subject"))
                .unwrap()
        };
        assert!(row(100).contains(&age), "{}", row(100));
        assert!(!row(44).contains(&age), "{}", row(44));
        assert!(row(44).contains("a subject long enough"), "{}", row(44));
    }

    #[test]
    fn a_long_message_is_cut_by_the_files_and_whole_beside_their_sum() {
        let dir = git_repository("wrap-message", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        let body: String = (0..20).map(|n| format!("line {n}\n")).collect();
        commit_all(&dir, &format!("{}tail\n\n{body}", "word ".repeat(12)));
        let mut panel = open(&dir);
        let (rows, _) = drawn(&panel, 140, 40);
        has(&rows, "tail");
        has(&rows, " …");
        has(&rows, "a.txt");
        assert!(!rows.iter().any(|row| row.contains("line 19")), "{rows:#?}");
        // up from the file, on the line that sums them up: all of it, scrolled with j
        panel.next_pane();
        panel.move_by(-1);
        panel.next_pane();
        panel.move_by(isize::MAX);
        let (rows, _) = drawn(&panel, 140, 40);
        has(&rows, " Message");
        has(&rows, "line 19");
    }

    #[test]
    fn the_filter_cursor_follows_a_wide_branch_name() {
        let dir = git_repository("git-panel-wide", &[("a.txt", "1\n")]);
        crate::git::branch::new_branch(&dir, "日本", "main").unwrap();
        let mut panel = GitPanel::open(&dir, None).unwrap();
        let rows = panel.branches.rows();
        let at = rows
            .iter()
            .position(|row| {
                matches!(row, crate::branches::Row::Branch(index)
                    if panel.branches.branch(*index).name == "日本")
            })
            .unwrap();
        panel.branches.select(at);
        panel.toggle_branch_filter().unwrap();
        panel.start_filter();
        panel.type_char('x');
        let mut terminal = Terminal::new(TestBackend::new(140, 12)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &panel, frame.area());
            })
            .unwrap();
        let cursor = terminal.get_cursor_position().unwrap();
        let screen = terminal.backend().buffer();
        // the typed x is just left of the cursor
        assert_eq!(screen[(cursor.x - 1, cursor.y)].symbol(), "x");
    }
}
