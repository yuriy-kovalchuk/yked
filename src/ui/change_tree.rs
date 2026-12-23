//! The lines of a tree of changed files: a folder or file with its icon, the lines it adds and
//! removes and its git letter; with a tick where they are picked for a commit.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::branches::danger_style;
use super::help::fitted;
use super::project::status_letter;
use super::search::accent_style;
use super::theme::dim_hint_style;
use super::{icons, theme};
use crate::change_tree::DisplayRow;
use crate::commit::Tick;
use crate::git::{Change, FileStatus};
use crate::text::counted;

/// `✓` whole, `◐` in part, `○` not in the commit.
pub(super) fn tick_span(tick: Tick) -> Span<'static> {
    match tick {
        Tick::All => Span::styled("✓ ", accent_style()),
        Tick::Some => Span::styled("◐ ", accent_style()),
        Tick::None => Span::styled("○ ", dim_hint_style()),
    }
}

/// `  +12 -3`, each only when there are any.
pub(super) fn count_spans(added: usize, removed: usize) -> Vec<Span<'static>> {
    let color = |status| Style::new().fg(theme::git_color(status));
    let mut spans = Vec::new();
    if added > 0 {
        let added = format!(" +{added}");
        spans.push(Span::styled(added, color(FileStatus::Added)));
    }
    if removed > 0 {
        spans.push(Span::styled(format!(" -{removed}"), danger_style()));
    }
    if !spans.is_empty() {
        spans.insert(0, Span::raw(" "));
    }
    spans
}

/// ` ✓ ▾ <icon> name`; a closed one tells what is in it: `3 files  +12 -3`.
pub(super) fn folder_line(
    row: &DisplayRow,
    tick: Option<Tick>,
    (added, removed): (usize, usize),
    width: usize,
) -> Line<'static> {
    let DisplayRow::Folder {
        name,
        depth,
        is_open,
        count,
        ..
    } = row
    else {
        return Line::default();
    };
    let arrow = if *is_open { "▾ " } else { "▸ " };
    let mut start = vec![Span::raw(" ")];
    start.extend(tick.map(tick_span));
    start.push(Span::styled(
        format!("{}{arrow}", "  ".repeat(*depth)),
        dim_hint_style(),
    ));
    let mut end = Vec::new();
    if !is_open {
        let files = format!(" {}", counted(*count, "file"));
        end.push(Span::styled(files, dim_hint_style()));
        end.extend(count_spans(added, removed));
        // the files' git letters stand in these columns
        end.push(Span::raw("   "));
    }
    tree_line(
        start,
        icons::for_folder(*is_open),
        name,
        Style::new(),
        end,
        width,
    )
}

/// ` ✓   <icon> name   +12 -3 M`, in the colour of the file's git status.
pub(super) fn file_line(
    change: &Change,
    depth: usize,
    tick: Option<Tick>,
    counts: Option<(usize, usize)>,
    width: usize,
) -> Line<'static> {
    let color = Style::new().fg(theme::git_color(change.status));
    let name = change
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut start = vec![Span::raw(" ")];
    start.extend(tick.map(tick_span));
    start.push(Span::raw("  ".repeat(depth + 1)));
    let (added, removed) = counts.unwrap_or_default();
    let mut end = count_spans(added, removed);
    let letter = status_letter(change.status).unwrap_or(' ');
    end.push(Span::styled(format!(" {letter} "), color));
    tree_line(start, icons::for_file(&name), &name, color, end, width)
}

/// A line of the tree, `end` at its right edge; the name is cut to the room between.
fn tree_line(
    start: Vec<Span<'static>>,
    icon: icons::Icon,
    name: &str,
    style: Style,
    end: Vec<Span<'static>>,
    width: usize,
) -> Line<'static> {
    let mut line = Line::from(start);
    line.push_span(Span::styled(icon.0, Style::new().fg(icon.1)));
    line.push_span(" ");
    let end_width: usize = end.iter().map(Span::width).sum();
    let room = width.saturating_sub(line.width() + end_width);
    line.push_span(Span::styled(fitted(name, room), style));
    line.push_span(" ".repeat(width.saturating_sub(line.width() + end_width)));
    line.spans.extend(end);
    line
}
