//! The Git Branches popup: a tab each for branches, tags and remotes. A branch's row tells what
//! is left to send or take, how far it is from the base and when it was last worked on; its
//! actions open beside it. A name is typed, and a question asked, in a small box, as the
//! actions are over the Git panel, whose Branches pane draws its list here too.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::help::{fitted, wrapped};
use super::search::{
    CLOSE, KeyHint, NOTHING, SELECT, SELECTED_BAR, accent_style, match_style, render_field,
    render_keys, render_nothing, render_query, render_rule, tab_style, title_style,
};
use super::text_line::{scrolled_to, selection_style};
use super::theme::{self, dim_hint_style};
use crate::branches::{Branches, Naming, Row, Stage, Tab, Target};
use crate::git::branch::Branch;

pub(super) fn current_style() -> Style {
    Style::new()
        .fg(theme::active().function)
        .add_modifier(Modifier::BOLD)
}
/// What throws something away, and what is wrong with a name.
pub(super) fn danger_style() -> Style {
    Style::new().fg(theme::active().error)
}
pub(super) const BRANCH_ICON: &str = "\u{e725}";
pub(super) const TAG_ICON: &str = "\u{f02b}";
const REMOTE_ICON: &str = "\u{f0ac}";
/// The dot the Git panel's Log puts before a commit.
const COMMIT_ICON: &str = "\u{25cf}";
/// The popup when it shows no list of refs: a name, a question, or actions over the Git panel.
const COMPACT_WIDTH: u16 = 72;

/// The popup is no wider than its columns need.
const MAX_WIDTH: u16 = 112;
/// Room in the table for the longest menu, frame included.
const MIN_ROWS: usize = 10;
/// Columns between two of the table's.
const GAP: usize = 3;
/// What a name keeps before the columns beside it go.
const MIN_NAME: usize = 24;

/// Draws the popup over `screen`; returns the area of its rows (their lines count from its top).
pub fn render(frame: &mut Frame, branches: &Branches, screen: Rect) -> (Rect, usize) {
    let is_question = matches!(branches.stage(), Stage::Confirm { .. });
    let is_compact =
        branches.is_over_a_list() || is_question || matches!(branches.stage(), Stage::Name { .. });
    let area = if is_compact {
        compact_area(branches, screen)
    } else {
        table_area(branches, screen)
    };
    let inner = super::popup_frame::popup_frame(frame, area, "");
    let is_roomy = inner.height >= super::search::ROOMY_HEIGHT || is_compact;
    let gap = u16::from(is_roomy);
    let line = u16::from(!is_question);
    let [title, _, input, rule, body, _, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(line),
        Constraint::Length(line),
        Constraint::Fill(1),
        Constraint::Length(if is_compact { 0 } else { gap }),
        Constraint::Length(1),
    ])
    .areas(inner);
    let title_line = if is_compact {
        crumbs(branches, title.width.into())
    } else {
        tabs(branches, title.width.into())
    };
    frame.render_widget(Paragraph::new(title_line), title);
    render_keys(frame, &hints(branches), keys);
    branches.drawn.borrow_mut().clear();
    if !is_question {
        render_rule(frame, rule);
    }
    match branches.stage() {
        Stage::Commands { target, selected } if is_compact => {
            let about = fitted(
                &format!("  {}", branches.detail(*target)),
                input.width.into(),
            );
            frame.render_widget(Paragraph::new(about).style(dim_hint_style()), input);
            render_actions(frame, branches, *target, *selected, body);
            (body, 0)
        }
        Stage::List | Stage::Commands { .. } => {
            let hint = match branches.tab() {
                _ if branches.picking() == Some("merge") => "Pick the branch to merge into yours",
                _ if branches.picking().is_some() => "Pick the branch to rebase yours onto",
                Tab::Branches => "Type a name, or a new one to create it",
                Tab::Tags => "Type a name, or a new one to tag the last commit",
                Tab::Remotes => "Type a name, or a new one to add it",
            };
            let status = if branches.query().is_empty() {
                Span::raw("")
            } else {
                let (found, all) = branches.counts();
                Span::styled(format!("{found} of {all} "), dim_hint_style())
            };
            render_query(frame, branches, hint, status, input);
            render_table(frame, branches, body)
        }
        Stage::Name { naming, .. } => {
            let (hint, about) = naming_words(naming);
            let icon = match naming {
                Naming::NewBranch { .. } | Naming::Rename { .. } => BRANCH_ICON,
                Naming::NewTag { .. } => TAG_ICON,
                Naming::AddRemote | Naming::RemoteUrl { .. } | Naming::SetUrl { .. } => REMOTE_ICON,
            };
            render_field(frame, icon, branches, hint, Span::raw(""), input);
            let (text, style) = match branches.name_problem() {
                Some(problem) => (problem, danger_style()),
                None => (about, dim_hint_style()),
            };
            render_text(frame, &text, style, body);
            (body, 0)
        }
        Stage::Confirm { question, .. } => {
            render_text(frame, question, Style::new(), body);
            (body, 0)
        }
    }
}

/// `text` wrapped in `area`, as far in as the rows' names.
pub(super) fn render_text(frame: &mut Frame, text: &str, style: Style, area: Rect) {
    let lines: Vec<Line> = wrapped(text, usize::from(area.width).saturating_sub(4).max(10))
        .into_iter()
        .map(|line| Line::styled(format!("  {line}"), style))
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// Where the popup is: ` Branches `, then the branch whose actions show or what is being named.
fn crumbs(branches: &Branches, width: usize) -> Line<'static> {
    let (from, here) = match branches.stage() {
        // drawn as tabs instead
        Stage::List => (None, "Branches".to_string()),
        Stage::Commands { target, .. } => {
            let from = match target {
                Target::Branch(_) => "Branches",
                Target::Tag(_) => "Tags",
                Target::Remote(_) => "Remotes",
                Target::Commit => "Commit",
            };
            let icon = icon_of(*target);
            (Some(from), format!("{icon} {}", branches.name(*target)))
        }
        Stage::Name { naming, .. } => match naming {
            Naming::NewBranch { .. } => (Some("Branches"), "New Branch".to_string()),
            Naming::Rename { from } => (Some("Branches"), format!("Rename {from}")),
            Naming::NewTag { .. } => (Some("Tags"), "New Tag".to_string()),
            Naming::AddRemote => (Some("Remotes"), "Add Remote".to_string()),
            Naming::RemoteUrl { name } => (Some("Remotes"), format!("Add {name}")),
            Naming::SetUrl { name } => (Some("Remotes"), name.clone()),
        },
        Stage::Confirm { .. } => (None, "Are you sure?".to_string()),
    };
    let mut spans = vec![Span::raw(" ")];
    if let Some(from) = from {
        spans.push(Span::styled(format!(" {from}  › "), dim_hint_style()));
    }
    let used: usize = spans.iter().map(Span::width).sum();
    let here = fitted(&here, width.saturating_sub(used + 3));
    spans.push(Span::styled(format!(" {here} "), tab_style()));
    Line::from(spans)
}

/// The popup's tabs, and at the right the branch you are on.
fn tabs(branches: &Branches, width: usize) -> Line<'static> {
    let mut line = Line::raw("");
    for tab in Tab::ALL {
        let style = if tab == branches.tab() {
            tab_style()
        } else {
            dim_hint_style()
        };
        line.push_span(" ");
        line.push_span(Span::styled(format!(" {} ", tab_name(tab)), style));
    }
    let current = match branches.current_branch() {
        Some(branch) => format!("{}{}", branch.name, branch.counts()),
        None => "no branch".to_string(),
    };
    // what is left after the tabs, "on", the icon and a space at the edge
    let room = width.saturating_sub(line.width() + 9);
    if room >= 8 {
        let on = [
            Span::styled("on ", dim_hint_style()),
            Span::styled(
                format!("{BRANCH_ICON} {} ", fitted(&current, room)),
                current_style(),
            ),
        ];
        let used: usize = on.iter().map(Span::width).sum();
        line.push_span(" ".repeat(width.saturating_sub(line.width() + used)));
        line.spans.extend(on);
    }
    line
}

fn tab_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Branches => "Branches",
        Tab::Tags => "Tags",
        Tab::Remotes => "Remotes",
    }
}

/// What the typed text is: the empty field's hint, and what will be done with it.
fn naming_words(naming: &Naming) -> (&'static str, String) {
    match naming {
        Naming::NewBranch { from } => (
            "Name of the new branch",
            format!("Starts at '{from}' and is checked out"),
        ),
        Naming::Rename { from } => ("New name", format!("Renames '{from}'")),
        Naming::NewTag { at } if at == "HEAD" => {
            ("Name of the new tag", "Marks the last commit".to_string())
        }
        Naming::NewTag { at } => ("Name of the new tag", format!("Marks the commit {at}")),
        Naming::AddRemote => (
            "Name of the new remote",
            "Often 'origin' or 'upstream'; its address comes next".to_string(),
        ),
        Naming::RemoteUrl { name } | Naming::SetUrl { name } => (
            "Address, like git@example.org:team/project.git",
            format!("Where '{name}' is fetched from and pushed to"),
        ),
    }
}

/// The keys that work now.
fn hints(branches: &Branches) -> Vec<KeyHint> {
    // the popup closes when its list is on screen behind it already
    let back = if branches.is_over_a_list() {
        CLOSE
    } else {
        ("Esc", "back")
    };
    match branches.stage() {
        Stage::List if let Some(what) = branches.picking() => {
            vec![("Enter", what), CLOSE, SELECT]
        }
        Stage::List => {
            let next = match branches.tab().next() {
                Tab::Branches => "branches",
                Tab::Tags => "tags",
                Tab::Remotes => "remotes",
            };
            let mut keys = match branches.selected_row() {
                Some(Row::Branch(index)) if !branches.branch(index).is_current => {
                    vec![("Enter", "switch"), ("Space", "actions")]
                }
                Some(Row::NewBranch | Row::NewTag) => vec![("Enter", "create")],
                Some(Row::AddRemote) => vec![("Enter", "add")],
                Some(_) => vec![("Enter", "actions")],
                None => Vec::new(),
            };
            keys.extend([("Tab", next), CLOSE, SELECT]);
            keys
        }
        Stage::Commands { .. } => vec![("Enter", "do it"), back, SELECT],
        Stage::Name { naming, .. } => {
            let enter = match naming {
                Naming::NewBranch { .. } | Naming::NewTag { .. } => "create",
                Naming::Rename { .. } => "rename",
                Naming::AddRemote => "continue",
                Naming::RemoteUrl { .. } => "add it",
                Naming::SetUrl { .. } => "change",
            };
            vec![("Enter", enter), back]
        }
        Stage::Confirm { .. } => vec![("Enter", "yes"), ("Esc", "no")],
    }
}

/// A cell of the table: its text and how it stands out.
type Cell = (String, Style);

/// The table's columns after the names, the first ones the last to go when it is narrow.
fn headings(branches: &Branches) -> Vec<String> {
    match branches.tab() {
        Tab::Branches => {
            let base = branches.base().map(|base| fitted(base, 16));
            vec![
                "remote".to_string(),
                base.map_or(String::new(), |base| format!("compared to {base}")),
                "last commit".to_string(),
            ]
        }
        Tab::Tags | Tab::Remotes => vec![String::new()],
    }
}

fn cells(branches: &Branches, row: Row) -> Vec<Cell> {
    match row {
        Row::Branch(index) => {
            let branch = branches.branch(index);
            vec![
                remote_state(branches, branch),
                distance(branches, branch),
                (branch.age.clone(), dim_hint_style()),
            ]
        }
        Row::Tag(index) => vec![(branches.tag(index).age.clone(), dim_hint_style())],
        Row::Remote(index) => vec![(branches.remote(index).url.clone(), dim_hint_style())],
        _ => Vec::new(),
    }
}

/// What is left to send to the remote branch or to take from it; what needs nothing is dim.
fn remote_state(branches: &Branches, branch: &Branch) -> Cell {
    if branch.is_remote || !branches.has_remotes() {
        return (String::new(), Style::new());
    }
    if branch.is_gone {
        return ("remote gone".to_string(), danger_style());
    }
    if branch.upstream.is_empty() {
        let state = if branches.is_on_a_remote(&branch.name) {
            "not linked"
        } else {
            "not pushed"
        };
        return (state.to_string(), Style::new());
    }
    let state = match (branch.ahead, branch.behind) {
        (0, 0) => return ("up to date".to_string(), dim_hint_style()),
        (ahead, 0) => format!("↑{ahead} to push"),
        (0, behind) => format!("↓{behind} to pull"),
        (ahead, behind) => format!("↑{ahead} ↓{behind}"),
    };
    (state, Style::new().fg(theme::active().link))
}

/// How far a branch is from the base; one with nothing of its own is merged.
fn distance(branches: &Branches, branch: &Branch) -> Cell {
    let state = match branches.distance(branch) {
        None => String::new(),
        Some((0, 0)) => return ("same".to_string(), dim_hint_style()),
        Some((0, _)) => {
            let merged = Style::new().fg(theme::active().git_added);
            return ("merged".to_string(), merged);
        }
        Some((ahead, 0)) => format!("{ahead} ahead"),
        Some((ahead, behind)) => format!("{ahead} ahead, {behind} behind"),
    };
    (state, Style::new())
}

/// Draws the shown tab's rows and, when they are open, the selected one's actions beside it;
/// returns the area clicks count in.
fn render_table(frame: &mut Frame, branches: &Branches, area: Rect) -> (Rect, usize) {
    let rows = branches.rows();
    if rows.is_empty() {
        let (title, hint) = match branches.tab() {
            _ if !branches.query().is_empty() => (NOTHING, "Ctrl+U clears what you typed"),
            Tab::Branches => ("No branches yet", "The first commit makes one"),
            Tab::Tags => ("No tags yet", "Type a name to tag the last commit"),
            Tab::Remotes => ("No remotes yet", "Type a name, then its address"),
        };
        render_nothing(frame, title, hint, area);
        return (area, 0);
    }
    let width = usize::from(area.width);
    let mut headings = headings(branches);
    let table: Vec<Vec<Cell>> = rows.iter().map(|&row| cells(branches, row)).collect();
    let mut widths: Vec<usize> = headings
        .iter()
        .enumerate()
        .map(|(column, heading)| {
            let cells = table.iter().filter_map(|cells| cells.get(column));
            let widest = cells.map(|(text, _)| Span::raw(text).width()).max();
            match widest.unwrap_or(0) {
                0 => 0,
                widest => widest.max(Span::raw(heading).width()),
            }
        })
        .collect();
    // a lone column is cut (an address); of several, those that don't fit go
    if let [only] = &mut widths[..] {
        *only = (*only).min(width.saturating_sub(MIN_NAME + GAP + 1));
    }
    let taken = |widths: &[usize]| -> usize {
        let shown = widths.iter().filter(|&&width| width > 0);
        shown.map(|width| width + GAP).sum()
    };
    while widths.len() > 1 && taken(&widths) + MIN_NAME > width {
        widths.pop();
    }
    headings.truncate(widths.len());
    let name_width = width.saturating_sub(taken(&widths)).max(1);

    let selected_row = branches.selected_row();
    let selected = rows.iter().position(|row| Some(*row) == selected_row);
    let query = branches.query().trim().to_lowercase();
    let mut lines: Vec<(Option<usize>, Line)> = Vec::new();
    for (index, (&row, cells)) in rows.iter().zip(table).enumerate() {
        if matches!(row, Row::Title(_) | Row::NewBranch) && index > 0 {
            lines.push((None, Line::raw("")));
        }
        let (mut line, cells) = match row {
            Row::Title(title) => {
                let line = named(
                    vec![Span::raw(" ")],
                    title,
                    title_style(),
                    &[],
                    "",
                    name_width,
                );
                // once, over the first group
                let headings = headings.iter().filter(|_| index == 0);
                let cells = headings.map(|heading| (heading.clone(), dim_hint_style()));
                (line, cells.collect())
            }
            _ => (name_cell(branches, row, &query, name_width), cells),
        };
        for ((text, style), &width) in cells.iter().zip(&widths) {
            if width > 0 {
                let text = fitted(text, width);
                let rest = width + GAP - Span::raw(text.as_str()).width();
                line.push_span(Span::styled(text, *style));
                line.push_span(" ".repeat(rest));
            }
        }
        lines.push((Some(index), line));
    }
    render_rows(frame, branches, lines, selected, area);

    let Stage::Commands { target, selected } = branches.stage() else {
        return (area, 0);
    };
    // beside the name it is about, or over its row's end when that is too far right
    let drawn = branches.drawn.borrow().clone();
    let at = |row: &Option<usize>| row.is_some() && row.map(|row| rows[row]) == selected_row;
    let line = drawn.iter().position(at).unwrap_or(0) as u16;
    let labels = branches.command_labels(*target);
    let widest = labels.iter().map(|label| Span::raw(label.as_str()).width());
    let menu_width = (widest.max().unwrap_or(0) as u16 + 9).min(area.width);
    let menu_height = (labels.len() as u16 + 2).min(area.height);
    let beside = Span::raw(branches.name(*target)).width() as u16 + 8;
    let menu = Rect::new(
        area.x + beside.min(area.width - menu_width),
        area.y + line.min(area.height - menu_height),
        menu_width,
        menu_height,
    );
    let inner = super::popup_frame::popup_frame(frame, menu, "");
    render_actions(frame, branches, *target, *selected, inner);
    (inner, 0)
}

/// `✓ <icon> name` of a row, with what is typed picked out; for a new one, what Enter makes.
fn name_cell(branches: &Branches, row: Row, query: &str, width: usize) -> Line<'static> {
    let (icon, name, style) = match row {
        Row::Branch(index) => {
            let branch = branches.branch(index);
            let (mark, style) = if branch.is_current {
                ("✓", current_style())
            } else {
                (" ", Style::new())
            };
            (format!("{mark} {BRANCH_ICON}"), branch.name.clone(), style)
        }
        Row::Tag(index) => {
            let name = branches.tag(index).name.clone();
            (TAG_ICON.to_string(), name, Style::new())
        }
        Row::Remote(index) => {
            let name = branches.remote(index).name.clone();
            (REMOTE_ICON.to_string(), name, Style::new())
        }
        new => {
            let name = branches.query().trim();
            let label = match new {
                Row::NewTag => format!("Tag the last commit '{name}'"),
                Row::AddRemote => format!("Add the remote '{name}'…"),
                _ => format!("Create '{name}' from {}", branches.current()),
            };
            let start = vec![Span::raw(" "), Span::styled(" + ", accent_style())];
            return named(start, &label, Style::new(), &[], "", width);
        }
    };
    let start = vec![Span::raw(" "), Span::styled(format!(" {icon} "), style)];
    named(start, &name, style, &matched(&name, query), "", width)
}

fn render_actions(
    frame: &mut Frame,
    branches: &Branches,
    target: Target,
    selected: usize,
    area: Rect,
) {
    let width = usize::from(area.width);
    let labels = branches.command_labels(target).into_iter();
    let lines = labels
        .zip(branches.command_keys(target))
        .enumerate()
        .map(|(index, (label, key))| {
            let style = if branches.is_destructive(target, index) {
                danger_style()
            } else {
                Style::new()
            };
            let key = Span::styled(format!(" {key}  "), accent_style());
            let line = named(vec![Span::raw(" "), key], &label, style, &[], "", width);
            (Some(index), line)
        })
        .collect();
    render_rows(frame, branches, lines, Some(selected), area);
}

/// `lines`, each with the row it is, scrolled to the selected one; the rows are kept for clicks.
fn render_rows(
    frame: &mut Frame,
    branches: &Branches,
    lines: Vec<(Option<usize>, Line<'static>)>,
    selected: Option<usize>,
    area: Rect,
) {
    let at = lines.iter().position(|(row, _)| *row == selected);
    let top = scrolled_to(0, at.unwrap_or(0), area.height.into());
    let shown = lines.into_iter().skip(top).take(area.height.into());
    let (rows, lines): (Vec<Option<usize>>, Vec<Line>) = shown
        .map(|(row, mut line)| {
            if row.is_some() && row == selected {
                line.spans[0] = Span::styled(SELECTED_BAR, accent_style());
                line = line.patch_style(selection_style());
            }
            (row, line)
        })
        .unzip();
    branches.drawn.replace(rows);
    frame.render_widget(Paragraph::new(lines), area);
}

/// The Git panel's list: its lines, each with the row it is and starting with a column for the
/// selection's bar, and which row is selected. The first group's title is the pane's own.
pub(super) fn list(
    branches: &Branches,
    width: usize,
) -> (Vec<(Option<usize>, Line<'static>)>, Option<usize>) {
    let selected_row = branches.selected_row();
    let rows = branches.rows();
    let selected = rows.iter().position(|row| Some(*row) == selected_row);
    let query = branches.query().to_lowercase();
    let plain = |icon: String, label: &str| {
        let start = vec![Span::raw(" "), Span::raw(format!(" {icon} "))];
        named(start, label, Style::new(), &[], "", width)
    };
    let found = |icon: String, name: &str, style: Style, note: &str| {
        let start = vec![Span::raw(" "), Span::styled(format!(" {icon} "), style)];
        named(start, name, style, &matched(name, &query), note, width)
    };
    let line_of = |row| match row {
        Row::Title(title) => Line::styled(format!(" {title}"), title_style()),
        // short: the Git panel's Branches pane is narrow
        Row::More(left) => Line::styled(format!("    … {left} more — type"), dim_hint_style()),
        Row::NewBranch => plain("+".to_string(), "New Branch…"),
        Row::NewTag => plain(format!("+ {TAG_ICON}"), "New Tag…"),
        Row::AddRemote => plain(format!("+ {REMOTE_ICON}"), "Add Remote…"),
        Row::Branch(index) => {
            let branch = branches.branch(index);
            let (mark, style) = if branch.is_current {
                ("✓", current_style())
            } else {
                (" ", Style::new())
            };
            // only the counts: the pane is narrow
            let note = branch.counts();
            found(format!("{mark} {BRANCH_ICON}"), &branch.name, style, &note)
        }
        Row::Tag(index) => {
            let tag = branches.tag(index);
            found(TAG_ICON.to_string(), &tag.name, Style::new(), "")
        }
        Row::Remote(index) => {
            let remote = branches.remote(index);
            let icon = REMOTE_ICON.to_string();
            found(icon, &remote.name, Style::new(), "")
        }
    };
    let mut lines = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        if matches!(row, Row::Title(_)) {
            if row == Row::Title("Local") {
                continue;
            }
            lines.push((None, Line::raw("")));
        }
        lines.push((Some(index), line_of(row)));
    }
    (lines, selected)
}

/// Which chars of `name` the typed `query` (lowercase) matches.
fn matched(name: &str, query: &str) -> Vec<usize> {
    let lower = name.to_lowercase();
    // lowercasing can change a text's length; then nothing is picked out
    if query.is_empty() || lower.chars().count() != name.chars().count() {
        return Vec::new();
    }
    let Some(at) = lower.find(query) else {
        return Vec::new();
    };
    let start = lower[..at].chars().count();
    (start..start + query.chars().count()).collect()
}

/// A line `width` wide: `start`, then `name` with its `matched` chars picked out, and `note` at
/// the right edge. A long name keeps at least half the line, the note what is left; both end
/// in `…` when cut.
fn named(
    start: Vec<Span<'static>>,
    name: &str,
    style: Style,
    matched: &[usize],
    note: &str,
    width: usize,
) -> Line<'static> {
    let mut line = Line::from(start);
    // one column stays free at the edge
    let room = width.saturating_sub(line.width() + 1);
    let length = Span::raw(name).width();
    let note_room = room.saturating_sub(length.min(room / 2) + 2);
    let note = if note_room > 1 {
        fitted(note.trim(), note_room)
    } else {
        String::new()
    };
    let note = Span::styled(note, dim_hint_style());
    let kept = if note.width() > 0 {
        note.width() + 2
    } else {
        0
    };
    let name = match room.saturating_sub(kept) {
        0 => String::new(),
        room => fitted(name, room),
    };
    for (index, c) in name.chars().enumerate() {
        let style = if matched.contains(&index) {
            style.patch(match_style())
        } else {
            style
        };
        match line.spans.last_mut() {
            // chars in the same style stay one span
            Some(last) if index > 0 && last.style == style => last.content.to_mut().push(c),
            _ => line.push_span(Span::styled(c.to_string(), style)),
        }
    }
    let gap = width.saturating_sub(line.width() + note.width() + 1);
    line.push_span(" ".repeat(gap));
    line.push_span(note);
    line.push_span(" ");
    line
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

/// As tall as the longest tab, so that it stays put while names are typed and tabs change.
fn table_area(branches: &Branches, screen: Rect) -> Rect {
    let rows = Tab::ALL.map(|tab| {
        let rows = branches.tab_rows(tab, "");
        let titles = rows.iter().filter(|row| matches!(row, Row::Title(_)));
        // an empty line between two groups
        rows.len() + titles.count().saturating_sub(1)
    });
    // the line that creates what is typed, with an empty one before it
    let rows = rows.into_iter().max().unwrap_or(0).max(MIN_ROWS - 2) + 2;
    let most = super::search::popup_area(screen);
    // the frame, the title, the line typed in, the rule, the keys and the empty lines
    let height = (rows + 8).min(most.height.into()) as u16;
    let width = most.width.min(MAX_WIDTH);
    super::popup_frame::popup_area(screen, width, height, |free| (screen.height / 8).min(free))
}

/// Only as tall as what it shows: what is behind it stays in sight.
fn compact_area(branches: &Branches, screen: Rect) -> Rect {
    let rows = match branches.stage() {
        Stage::Commands { target, .. } => branches.command_labels(*target).len(),
        Stage::Confirm { question, .. } => wrapped(question, usize::from(COMPACT_WIDTH) - 8)
            .len()
            .saturating_sub(2),
        _ => 1,
    };
    // the frame, the title, the line below it, the rule, an empty line and the keys
    let height = 8 + rows as u16;
    super::popup_frame::popup_area(screen, COMPACT_WIDTH, height, |free| {
        (screen.height / 8).min(free)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::git::branch::Branch;
    use crate::git::remotes::Remote;
    use crate::git::tag::Tag;
    use crate::popup::QueryInput;

    fn one_of_each() -> Branches {
        Branches::new(
            vec![Branch {
                name: "main".into(),
                is_remote: false,
                is_current: true,
                upstream: "origin/main".into(),
                ahead: 1,
                behind: 2,
                is_gone: false,
                age: "3 days ago".into(),
            }],
            vec![Tag {
                name: "v1.0".into(),
                commit: "1a2b3c4".into(),
                age: String::new(),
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
                is_gone: false,
                age: String::new(),
            })
            .collect();
        let popup = Branches::new(many, Vec::new(), Vec::new());
        let (lines, _) = list(&popup, 30);
        assert!(format!("{lines:?}").contains("5 more"), "{lines:?}");
    }

    #[test]
    fn a_branchs_actions_tell_which_remote_branch_it_follows() {
        let mut popup = one_of_each();
        popup.opened_over_a_list();
        popup.open_row(Row::Branch(0));
        let mut terminal = Terminal::new(TestBackend::new(64, 14)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &popup, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows: Vec<String> = crate::testing::screen_rows(screen);
        assert!(
            rows.concat().contains("follows origin/main ↑1 ↓2"),
            "{rows:?}"
        );
    }

    #[test]
    fn the_hint_says_esc_closes_when_the_list_is_behind_the_popup() {
        let mut popup = one_of_each();
        popup.opened_over_a_list();
        popup.open_row(Row::NewBranch);
        let mut terminal = Terminal::new(TestBackend::new(64, 14)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &popup, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows: Vec<String> = crate::testing::screen_rows(screen);
        assert!(rows.concat().contains("Esc close"), "{rows:?}");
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
        let narrow = as_text(
            list(&one_of_each(), 28)
                .0
                .into_iter()
                .unzip::<_, _, Vec<_>, _>()
                .1,
        );
        let row = narrow
            .iter()
            .find(|line| line.contains("main"))
            .expect("the branch row");
        assert!(row.contains("↑1 ↓2"), "{row}");
        assert!(!row.contains("origin/"), "the name is too long here: {row}");
    }

    #[test]
    fn the_list_groups_its_rows() {
        let (lines, selected) = list(&one_of_each(), 40);
        let text: Vec<String> = lines
            .iter()
            .map(|(_, line)| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect();
        assert_eq!(selected, Some(1), "the current branch, after its title");
        for expected in ["main", "v1.0", "origin"] {
            assert!(
                text.iter().any(|line| line.contains(expected)),
                "{expected} missing from {text:?}"
            );
        }
        for group in ["Tags", "Remotes"] {
            assert!(
                text.iter().any(|line| line.trim() == group),
                "{group} missing from {text:?}"
            );
        }
    }

    fn screen(popup: &Branches, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, popup, frame.area());
            })
            .unwrap();
        crate::testing::screen_rows(terminal.backend().buffer())
    }

    /// A repository where every state a branch can be in is one.
    fn states() -> Branches {
        let branch = |name: &str, upstream: &str, ahead, behind| Branch {
            name: name.into(),
            is_remote: name.starts_with("origin/"),
            is_current: name == "main",
            upstream: upstream.into(),
            ahead,
            behind,
            is_gone: name == "old",
            age: "3 days ago".into(),
        };
        let mut popup = one_of_each();
        let (tags, remotes) = (vec![popup.tag(0).clone()], vec![popup.remote(0).clone()]);
        let branches = vec![
            branch("main", "origin/main", 2, 0),
            branch("login", "origin/login", 0, 0),
            branch("old", "origin/old", 0, 0),
            branch("typo", "", 0, 0),
            branch("origin/main", "", 0, 0),
            branch("origin/api", "", 0, 0),
        ];
        popup = Branches::new(branches, tags, remotes).with_tabs();
        popup.set_comparison(
            "refs/heads/main",
            &[
                ("refs/heads/login", (4, 0)),
                ("refs/heads/old", (0, 7)),
                ("refs/heads/typo", (1, 6)),
            ],
        );
        popup
    }

    fn row_of<'a>(rows: &'a [String], text: &str) -> &'a str {
        let row = rows.iter().find(|row| row.contains(text));
        row.unwrap_or_else(|| panic!("{text} missing: {rows:#?}"))
    }

    #[test]
    fn a_branchs_row_tells_its_state() {
        let rows = screen(&states(), 120, 36);
        let heading = row_of(&rows, "Local");
        for title in ["remote", "compared to main", "last commit"] {
            assert!(heading.contains(title), "{heading}");
        }
        assert!(row_of(&rows, "Branches").contains("on \u{e725} main ↑2"));
        for (name, states) in [
            ("✓ \u{e725} main", ["↑2 to push", "3 days ago"]),
            ("login", ["up to date", "4 ahead"]),
            ("old", ["remote gone", "merged"]),
            ("typo", ["not pushed", "1 ahead, 6 behind"]),
        ] {
            let row = rows.iter().rfind(|row| row.contains(name)).unwrap();
            for state in states {
                assert!(row.contains(state), "{state}: {row}");
            }
        }
        // the remote branch that is here too is left out
        row_of(&rows, "origin/api");
        assert!(
            !rows.iter().any(|row| row.contains("origin/main")),
            "{rows:#?}"
        );
        row_of(&rows, "Enter actions  Tab tags  Esc close");

        // narrow: the last columns go, whole
        let rows = screen(&states(), 64, 24);
        let row = row_of(&rows, "login");
        assert!(row.contains("up to date") && !row.contains("ago"), "{row}");
    }

    #[test]
    fn the_actions_open_beside_their_branch_with_their_keys() {
        let mut popup = states();
        popup.move_by(1);
        let (mut area, mut terminal) = (
            Rect::default(),
            Terminal::new(TestBackend::new(120, 36)).unwrap(),
        );
        row_of(&screen(&popup, 120, 36), "Enter switch  Space actions");
        popup.key(' ');
        terminal
            .draw(|frame| area = render(frame, &popup, frame.area()).0)
            .unwrap();
        let rows = crate::testing::screen_rows(terminal.backend().buffer());
        assert!(
            row_of(&rows, "c  Switch to it").contains("old"),
            "the next row"
        );
        row_of(&rows, "m  Merge into main");
        row_of(&rows, "d  Delete");
        // a click counts from the menu's own first line
        assert!(
            rows[usize::from(area.y)].contains("Switch to it"),
            "{area:?}"
        );
        popup.click(2);
        assert!(
            matches!(popup.stage(), Stage::Commands { selected: 2, .. }),
            "{:?}",
            popup.stage()
        );
        // it stays inside a small screen
        for (width, height) in [(120, 36), (50, 16), (30, 10), (12, 5)] {
            screen(&popup, width, height);
        }
    }

    #[test]
    fn a_name_nothing_has_offers_to_create_it() {
        let mut popup = states();
        "fix/x".chars().for_each(|c| popup.type_char(c));
        let rows = screen(&popup, 120, 36);
        assert!(row_of(&rows, "Create 'fix/x' from main").contains("▌ +"));
        row_of(&rows, "0 of 5");
        row_of(&rows, "Enter create");
        popup.next_tab();
        row_of(&screen(&popup, 120, 36), "Tag the last commit 'fix/x'");
        popup.next_tab();
        row_of(&screen(&popup, 120, 36), "Add the remote 'fix/x'…");
        popup.clear();
        row_of(&screen(&popup, 120, 36), "https://example.org/yked");
    }

    #[test]
    fn every_step_says_where_it_is_and_what_enter_does() {
        let mut popup = one_of_each();
        popup.opened_over_a_list();
        popup.open_row(Row::Tag(0));
        let has = |popup: &Branches, text: &str| {
            let rows = screen(popup, 120, 36);
            assert!(
                rows.iter().any(|row| row.contains(text)),
                "{text}: {rows:#?}"
            );
        };
        has(&popup, &format!("Tags  ›  {TAG_ICON} v1.0"));
        has(&popup, "Enter do it  Esc close");
        has(&popup, "marks 1a2b3c4");
        popup.move_by(1);
        popup.open();
        has(&popup, "Branches  ›  New Branch");
        has(&popup, "Starts at 'v1.0' and is checked out");
        has(&popup, "Enter create  Esc close");
        "main".chars().for_each(|c| popup.type_char(c));
        has(&popup, "There is already a branch 'main'");
        // a question longer than the popup is wide is read to its end
        let question = format!("{}to the end?", "a long question ".repeat(12));
        popup.confirm(question, crate::branches::Request::Merge("x".into()));
        has(&popup, "end?");
        has(&popup, "Enter yes  Esc no");
    }

    #[test]
    fn long_names_leave_room_for_their_note_and_never_grow_the_line() {
        let long = "feature/a-very-long-branch-name-that-goes-on-and-on";
        let start = || vec![Span::raw(" "), Span::raw(" x ")];
        for width in [5, 12, 30, 60, 90] {
            let line = named(start(), long, Style::new(), &[], "3 days ago", width);
            assert_eq!(line.width(), width, "{line}");
        }
        let line = named(start(), long, Style::new(), &[], "3 days ago", 40).to_string();
        assert!(line.contains('…') && line.contains("3 days ago"), "{line}");
        assert_eq!(matched("Feature/Login", "log"), [8, 9, 10]);
    }
}
