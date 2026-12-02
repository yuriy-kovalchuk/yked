//! The Git panel: Branches | Log with its graph | the selected
//! commit's files and message, with the one-key actions along the bottom.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};

use unicode_width::UnicodeWidthStr;

use super::{SELECTION_STYLE, branches, theme};
use crate::git::graph::Cell as GraphCell;
use crate::git::log::Commit;
use crate::git_panel::{GitPanel, Pane};

const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);
const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
/// The selection in a pane without focus.
const UNFOCUSED_SELECTION_STYLE: Style = Style::new().bg(Color::Rgb(0x3c, 0x3f, 0x41));
const REF_STYLE: Style = Style::new()
    .fg(Color::Rgb(0xff, 0xc6, 0x6d))
    .add_modifier(Modifier::BOLD);
/// The branch lines' colours, in turn.
const LANE_COLORS: [Color; 7] = [
    Color::Rgb(0x4a, 0x88, 0xc7),
    Color::Rgb(0x62, 0x97, 0x55),
    Color::Rgb(0xcc, 0x78, 0x32),
    Color::Rgb(0x98, 0x76, 0xaa),
    Color::Rgb(0xbb, 0xb5, 0x29),
    Color::Rgb(0x29, 0x99, 0x99),
    Color::Rgb(0xc7, 0x54, 0x50),
];
/// The graph's columns at most; a wider graph is cut, as the subject matters more.
const MAX_GRAPH_WIDTH: usize = 24;
/// Author and date, right of the subject.
const AUTHOR_WIDTH: usize = 14;
/// A subject shorter than this is not worth reading: the author and date step out instead.
const MIN_SUBJECT_WIDTH: usize = 12;
const HINTS: &str = " Tab pane   Enter open   / filter   Space branch/tag only   t Tag commit   u Update   p Push   P Force   f Fetch   c Commit…   q close";

/// Where the panel drew what the mouse can point at: the two divider columns a drag moves,
/// and each pane's rows with the first line shown, so a click finds its line.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub dividers: [Rect; 2],
    pub rows: [Rows; 3],
}

/// One pane's drawn rows.
#[derive(Debug, Clone)]
pub struct Rows {
    pub pane: Pane,
    pub area: Rect,
    /// The list line shown at the pane's top.
    pub first: usize,
}

/// Draws the panel over `screen` (all of it but the status and message lines), and returns
/// the two columns a drag of which resizes the panes.
pub fn render(frame: &mut Frame, panel: &GitPanel, screen: Rect) -> Drawn {
    let area = Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(2),
    );
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER_STYLE)
        .title(Span::styled(format!(" {} ", panel.title()), TITLE_STYLE))
        .style(POPUP_STYLE);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [body, hints] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(Span::styled(HINTS, HINT_STYLE)), hints);
    let (branches_width, details_width) = panel.widths();
    let [branch_area, divider, log_area, divider_2, details_area] = Layout::horizontal([
        Constraint::Length(branches_width),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(details_width),
    ])
    .areas(body);
    // a drag of a divider works in screen columns of this area
    panel.panes_area.set(body);
    for column in [divider, divider_2] {
        let line = vec![Line::raw("│"); column.height.into()];
        frame.render_widget(Paragraph::new(line).style(BORDER_STYLE), column);
    }
    let branches_rows = render_branches(frame, panel, branch_area);
    let log_rows = render_log(frame, panel, log_area);
    let file_rows = render_details(frame, panel, details_area);
    Drawn {
        dividers: [divider, divider_2],
        rows: [
            Rows {
                pane: Pane::Branches,
                area: branches_rows.0,
                first: branches_rows.1,
            },
            Rows {
                pane: Pane::Log,
                area: log_rows.0,
                first: log_rows.1,
            },
            Rows {
                pane: Pane::Files,
                area: file_rows.0,
                first: file_rows.1,
            },
        ],
    }
}

/// A pane's first row; the focused pane's in bold.
fn header(frame: &mut Frame, area: Rect, text: &str, has_focus: bool) -> Rect {
    let [title, rest] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let style = if has_focus { TITLE_STYLE } else { HINT_STYLE };
    frame.render_widget(
        Paragraph::new(Span::styled(format!(" {text}"), style)),
        title,
    );
    rest
}

fn selection_style(has_focus: bool) -> Style {
    if has_focus {
        SELECTION_STYLE
    } else {
        UNFOCUSED_SELECTION_STYLE
    }
}

/// `lines` from the one that keeps `selected` in view, the selected one highlighted, and the
/// first line shown.
fn shown_lines(
    lines: Vec<Line<'static>>,
    selected: Option<usize>,
    height: usize,
    style: Style,
) -> (Vec<Line<'static>>, usize) {
    let top = selected.map_or(0, |row| row.saturating_sub(height.saturating_sub(1)));
    let shown = lines
        .into_iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, line)| {
            if Some(index) == selected {
                line.patch_style(style)
            } else {
                line
            }
        })
        .collect();
    (shown, top)
}

fn render_branches(frame: &mut Frame, panel: &GitPanel, area: Rect) -> (Rect, usize) {
    let has_focus = panel.pane == Pane::Branches;
    let is_filtering = panel.filtering() == Some(Pane::Branches);
    let query = panel.branches.query();
    // the whole list has room for its name; while filtering, the filter takes it
    let title = if is_filtering || !query.is_empty() {
        format!("Branches / {query}")
    } else {
        "Branches, Tags, Remotes".to_string()
    };
    let rows = header(frame, area, &title, has_focus);
    if is_filtering {
        // in screen columns: a wide char (日) takes two
        let column = format!(" {title}").width() as u16;
        frame.set_cursor_position((area.x + column.min(area.width - 1), area.y));
    }
    let (lines, selected) = branches::list(&panel.branches, usize::from(rows.width), false);
    let (lines, top) = shown_lines(
        lines,
        selected,
        rows.height.into(),
        selection_style(has_focus),
    );
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}

fn render_log(frame: &mut Frame, panel: &GitPanel, area: Rect) -> (Rect, usize) {
    let has_focus = panel.pane == Pane::Log;
    // the branch the log is limited to, then the filter
    let mut log = match panel.branch() {
        Some(branch) => format!("Log: {branch}"),
        None => "Log".to_string(),
    };
    // older commits are read as the selection gets near the last one read
    if !panel.is_complete() {
        log.push_str(" (more below)");
    }
    let title = if panel.filtering() == Some(Pane::Log) || !panel.filter().is_empty() {
        format!("{log}  / {}", panel.filter())
    } else {
        log.clone()
    };
    let rows = header(frame, area, &title, has_focus);
    if panel.filtering() == Some(Pane::Log) {
        // in screen columns: a wide char (日) takes two
        let column = format!(" {log}  / {}", panel.filter()).width() as u16;
        frame.set_cursor_position((area.x + column.min(area.width - 1), area.y));
    }
    // keep the selection in view, moving as little as possible
    let height = usize::from(rows.height);
    let selected = panel.selected();
    let top = panel
        .top
        .get()
        .min(selected)
        .max((selected + 1).saturating_sub(height));
    panel.top.set(top);
    let shown: Vec<_> = panel.shown().skip(top).take(height).collect();
    let graph_width = shown
        .iter()
        .filter_map(|(_, graph)| graph.map(<[GraphCell]>::len))
        .max()
        .unwrap_or(0)
        .min(MAX_GRAPH_WIDTH);
    let width = usize::from(rows.width);
    let lines: Vec<Line> = shown
        .into_iter()
        .enumerate()
        .map(|(row, (commit, graph))| {
            let line = log_line(commit, graph.unwrap_or_default(), graph_width, width);
            if top + row == selected {
                line.patch_style(selection_style(has_focus))
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    (rows, top)
}

/// A commit's row: its graph, branches, subject, and author and date on the right.
fn log_line(
    commit: &Commit,
    graph: &[GraphCell],
    graph_width: usize,
    width: usize,
) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for cell in graph.iter().take(graph_width) {
        let color = LANE_COLORS[cell.color % LANE_COLORS.len()];
        spans.push(Span::styled(cell.glyph.to_string(), Style::new().fg(color)));
    }
    spans.push(Span::raw(
        " ".repeat(graph_width + 1 - graph.len().min(graph_width)),
    ));
    for name in &commit.refs {
        spans.push(Span::styled(format!("{name} "), REF_STYLE));
    }
    let author: String = commit.author.chars().take(AUTHOR_WIDTH).collect();
    let right = format!(" {author:<AUTHOR_WIDTH$} {} ", commit.date);
    let used: usize = spans.iter().map(Span::width).sum();
    let room = width.saturating_sub(used + right.chars().count());
    // a pane this narrow is only worth reading for the subject: author and date step out
    let right = if room < MIN_SUBJECT_WIDTH {
        String::new()
    } else {
        right
    };
    let room = width.saturating_sub(used + right.chars().count());
    let subject: String = commit.subject.chars().take(room).collect();
    let gap = room - subject.chars().count();
    spans.push(Span::raw(subject));
    spans.push(Span::raw(" ".repeat(gap)));
    spans.push(Span::styled(right, HINT_STYLE));
    Line::from(spans)
}

fn render_details(frame: &mut Frame, panel: &GitPanel, area: Rect) -> (Rect, usize) {
    let has_focus = panel.pane == Pane::Files;
    let Some(details) = panel.details() else {
        header(frame, area, "No commit selected", has_focus);
        return (Rect::default(), 0);
    };
    let count = details.files.len();
    let noun = if count == 1 { "file" } else { "files" };
    let rest = header(frame, area, &format!("{count} {noun} changed"), has_focus);
    // the files take what they need, up to half; the message gets the rest
    let files_height = (count as u16).min(rest.height / 2);
    let [files_area, rule, message_area] = Layout::vertical([
        Constraint::Length(files_height),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(rest);
    let width = usize::from(files_area.width);
    let file_lines = details
        .files
        .iter()
        .map(|change| {
            let name = panel.relative(&change.path);
            let text = format!(" {name:<width$}");
            Line::styled(text, Style::new().fg(theme::git_color(change.status)))
        })
        .collect();
    let (lines, top) = shown_lines(
        file_lines,
        (count > 0).then(|| panel.selected_file_index()),
        files_area.height.into(),
        selection_style(has_focus),
    );
    frame.render_widget(Paragraph::new(lines), files_area);
    frame.render_widget(
        Paragraph::new("─".repeat(rule.width.into())).style(BORDER_STYLE),
        rule,
    );
    let commit = panel.selected_commit();
    let mut message: Vec<Line> = details
        .message
        .lines()
        .map(|line| Line::raw(format!(" {line}")))
        .collect();
    message.push(Line::raw(""));
    if let Some(commit) = commit {
        let about = format!(" {} {} {}", commit.short_hash(), commit.author, commit.date);
        message.push(Line::styled(about, HINT_STYLE));
    }
    frame.render_widget(
        // a long message line continues on the next row instead of being cut
        Paragraph::new(message).wrap(Wrap { trim: false }),
        message_area,
    );
    (files_area, top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git_panel::Divider;
    use crate::testing::{commit_all, git_repository, git_repository_with_remote};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// The panel is drawn on a screen this tall in these tests.
    const HEIGHT: u16 = 12;

    /// The whole screen drawn `width` wide: its rows, and what the mouse can point at.
    fn drawn(panel: &GitPanel, width: u16, height: u16) -> (Vec<String>, Drawn) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut drawn: Option<Drawn> = None;
        terminal
            .draw(|frame| drawn = Some(render(frame, panel, frame.area())))
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows = (0..height)
            .map(|y| (0..width).map(|x| screen[(x, y)].symbol()).collect())
            .collect();
        (rows, drawn.unwrap())
    }

    #[test]
    fn the_branches_pane_notes_the_commits_to_send_without_the_remote_name() {
        let (dir, _) = git_repository_with_remote("panel-upstream");
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n4\n").unwrap();
        commit_all(&dir, "one more");
        let panel = GitPanel::open(&dir, None).unwrap();
        let (rows, _) = drawn(&panel, 140, 40);
        let counted: Vec<&String> = rows.iter().filter(|row| row.contains("↑1")).collect();
        assert_eq!(
            counted.len(),
            1,
            "the branch row notes the commits: {rows:?}"
        );
        assert!(
            !counted[0].contains("origin/"),
            "the name is cut here: {}",
            counted[0]
        );
        crate::testing::clean_up_remote(&dir);
    }

    #[test]
    fn the_panel_says_which_columns_a_drag_resizes() {
        let dir = git_repository("panel-dividers", &[("a.txt", "1\n")]);
        let panel = GitPanel::open(&dir, None).unwrap();
        let (rows, drawn) = drawn(&panel, 140, HEIGHT);
        let [left, right] = drawn.dividers;
        assert_eq!(left.x, 31, "after the Branches pane");
        assert_eq!(right.x, 94, "before the Details pane");
        assert_eq!(
            (left.height, right.height),
            (7, 7),
            "the whole column can be grabbed"
        );
        let row = |x: u16| rows[2].chars().nth(usize::from(x)).unwrap();
        assert_eq!((row(31), row(94)), ('│', '│'));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_narrow_log_gives_its_room_to_the_subject() {
        let dir = git_repository("narrow-log", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "a subject long enough to need most of the row");
        let mut panel = GitPanel::open(&dir, None).unwrap();
        let date = panel.shown().next().unwrap().0.date.clone();

        panel.panes_area.set(Rect::new(1, 1, 138, 7));
        panel.drag_divider(Divider::Left, 61);
        panel.drag_divider(Divider::Right, 79);
        let (rows, _) = drawn(&panel, 140, HEIGHT);
        assert_eq!(panel.widths(), (60, 56), "the Log is left 20 columns");
        assert!(rows[2].contains("a subject lo"), "{}", rows[2]);
        assert!(
            !rows[2].contains(&date),
            "author and date step out: {}",
            rows[2]
        );

        panel.panes_area.set(Rect::new(1, 1, 138, 7));
        panel.drag_divider(Divider::Left, 11);
        panel.drag_divider(Divider::Right, 128);
        let (rows, _) = drawn(&panel, 140, HEIGHT);
        assert!(rows[2].contains(&date), "they come back: {}", rows[2]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_long_commit_message_continues_on_the_next_row() {
        let dir = git_repository("wrap-message", &[("a.txt", "1\n")]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, &format!("{}tail", "word ".repeat(12)));
        let panel = GitPanel::open(&dir, None).unwrap();
        let (rows, _) = drawn(&panel, 140, HEIGHT);
        assert!(
            rows[4..].iter().any(|row| row.contains("tail")),
            "the message is not cut at the pane's edge: {rows:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_panel_shows_branches_the_log_with_its_graph_and_the_commit() {
        let dir = git_repository("git-panel-ui", &[("a.txt", "1\n")]);
        crate::git::branch::new_branch(&dir, "topic", "main").unwrap();
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        commit_all(&dir, "on topic");
        crate::git::run(&dir, &["checkout", "-q", "main"]).unwrap();
        let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let mut merge = identity.to_vec();
        merge.extend(["-c", "commit.gpgsign=false", "merge", "-q", "--no-ff"]);
        merge.extend(["-m", "merge topic", "topic"]);
        crate::git::run(&dir, &merge).unwrap();
        let panel = GitPanel::open(&dir, None).unwrap();

        let (width, height) = (140, 12);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &panel, frame.area());
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| -> String { (0..width).map(|x| screen[(x, y)].symbol()).collect() };
        assert!(row(0).contains("Git Log"), "{}", row(0));
        assert!(row(1).contains("Branches") && row(1).contains("1 file changed"));
        assert!(row(2).contains("●─╮ main merge topic"), "{}", row(2));
        assert!(row(3).contains("│ ● topic on topic"), "{}", row(3));
        assert!(row(4).contains("●─╯ start"), "{}", row(4));
        assert!(row(2).contains("a.txt"), "the merge's file");
        assert!(row(height - 4).contains("u Update"), "{}", row(height - 4));
        assert!(
            row(height - 4).contains("Space branch/tag only"),
            "{}",
            row(height - 4)
        );
        assert!(
            row(height - 4).contains("t Tag commit"),
            "{}",
            row(height - 4)
        );
        assert!(row(height - 4).contains("P Force"), "{}", row(height - 4));
        std::fs::remove_dir_all(dir).unwrap();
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
        std::fs::remove_dir_all(dir).unwrap();
    }
}
