//! Drawing the editor. Reads state, never changes it (apart from where the view is scrolled).

mod branches;
mod command_picker;
mod commit;
mod conflicts;
mod diff;
mod file_dialog;
mod find;
mod git;
mod help;
mod icons;
mod markdown;

pub(crate) use markdown::PageImage;
mod merge;
pub mod palettes;
mod project;
mod search;
mod settings;
mod start;
mod tabs;
pub mod theme;
mod theme_picker;
mod which_key;

pub use commit::CommitView;
pub use project::ProjectPanel;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
use ropey::{Rope, RopeSlice};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::diff_view::DiffView;
use crate::editor::{Area, Editor, Flash, JumpLabels, Preview, WindowId};
use crate::git::blame::Blame;
use crate::git::{FileStatus, Hunk, HunkKind, LineChanges, Status as GitStatus};
use crate::git_panel::{Divider, GitPanel};
use crate::graphics::Placement;
use crate::input::Key;
use crate::merge_view::MergeView;
use crate::popup::Popup;
use crate::session::MouseTarget;
use crate::syntax::HighlightSpan;
use crate::text::{Buffer, Position};
use crate::vim::indent::TAB_STOP;
use crate::vim::{Mode, Range};
use crate::which_key::Guide;

const GUTTER_PADDING: usize = 2;
/// Columns the editor keeps when the Project tool window's edge is dragged right.
const MIN_EDITOR_WIDTH: u16 = 20;
/// The git blame column: a date and the start of a name.
const ANNOTATION_WIDTH: usize = 22;
/// Where the link at a Markdown preview's cursor goes, in the message line.
fn link_hint_style() -> Style {
    Style::new().fg(theme::active().muted)
}
/// Annotations from a file's newest change to its oldest: warm and bright, then greyer.
fn annotation_ages() -> [Color; 5] {
    theme::active().annotation_ages
}
const UNPRINTABLE: char = '\u{fffd}';
/// `<Space>uW`: how a space and a tab look, faint over the text's own colours.
const WHITESPACE_SPACE: &str = "·";
const WHITESPACE_TAB: &str = "→";
fn whitespace_style() -> Style {
    Style::new().fg(theme::active().whitespace)
}
/// After a closed fold's first line: how many lines it hides.
fn fold_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.muted).bg(p.background)
}
fn gutter_style() -> Style {
    Style::new().fg(theme::active().line_number)
}
fn current_line_number_style() -> Style {
    Style::new().fg(theme::active().current_line_number)
}
/// Text a yank just copied, for a moment.
fn flash_style() -> Style {
    Style::new().bg(theme::active().flash_background)
}
fn selection_style() -> Style {
    Style::new().bg(theme::active().selection)
}
/// While `s` / `S` labels show: the text dims, matches light up, labels stand out (flash's look).
fn jump_backdrop_style() -> Style {
    Style::new().fg(theme::active().text_faint)
}
fn jump_match_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.text_bright).bg(p.jump_match_background)
}
fn jump_label_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.on_badge)
        .bg(p.jump_label_background)
        .add_modifier(Modifier::BOLD)
}
/// Search matches; the current one stands out.
fn search_match_style() -> Style {
    Style::new().bg(theme::active().search_match_background)
}
fn current_match_style() -> Style {
    Style::new()
        .bg(theme::active().current_match_background)
        .add_modifier(Modifier::BOLD)
}
fn status_style() -> Style {
    Style::new().bg(theme::active().background)
}
fn mode_style() -> Style {
    let p = theme::active();
    Style::new()
        .fg(p.mode_text)
        .bg(p.mode_background)
        .add_modifier(Modifier::BOLD)
}

fn divider_style() -> Style {
    Style::new().fg(theme::active().border)
}
const DIVIDER: &str = "│";
const BRANCH_ICON: &str = "\u{e725}";
fn progress_style() -> Style {
    Style::new().fg(theme::active().muted)
}
fn branch_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.text_bright).bg(p.active_background)
}

/// Where things were drawn on the last frame, to turn a mouse position into what it points at.
#[derive(Debug, Default, Clone)]
pub struct ScreenLayout {
    windows: Vec<WindowLayout>,
    tree_rows: Option<(Rect, usize)>,
    /// The Project tool window's right edge, which a drag moves.
    tree_edge: Option<Rect>,
    /// The branch in the status bar, which opens the Git Branches popup.
    branch: Option<Rect>,
    /// The divider columns between side-by-side windows, which a drag moves.
    dividers: Vec<Rect>,
    /// The popup's result rows and the first shown, while a popup is open.
    popup_rows: Option<(Rect, usize)>,
    /// The Commit dialog's file list and the clickable hit each line is, while nothing covers it.
    commit_rows: Option<(Rect, Vec<Option<commit::Hit>>)>,
    /// The Commit dialog's diff and its first line shown, while nothing covers it.
    commit_diff: Option<(Rect, usize)>,
    /// The leader's guide's rows, one per key, while it shows.
    which_key: Option<Rect>,
    /// Where the Git panel drew its dividers and rows, while nothing covers it.
    git: Option<git::Drawn>,
    /// Whether a popup, panel or the leader's guide was drawn over the windows: the terminal
    /// draws images over text, so they would cover it.
    covered: bool,
}

/// Where one window's parts were drawn.
#[derive(Debug, Clone)]
struct WindowLayout {
    id: WindowId,
    tabs: Vec<(std::ops::Range<u16>, usize)>,
    tab_bar: Rect,
    /// The gutter and the text together.
    text: Rect,
    /// The text alone.
    body: Rect,
    /// The git blame column, while the file is annotated.
    annotations: Option<Rect>,
}

impl ScreenLayout {
    /// Whether the windows' images may show: not while something is drawn over them.
    pub fn shows_images(&self) -> bool {
        !self.covered
    }

    pub fn target_at(&self, editor: &Editor, x: u16, y: u16) -> MouseTarget {
        let point = ratatui::layout::Position::new(x, y);
        if let Some(rows) = self.which_key.filter(|rows| rows.contains(point)) {
            return MouseTarget::WhichKey(usize::from(y - rows.y));
        }
        if let Some(drawn) = &self.git {
            // the panel counts as its rows, so its own parts are asked about first
            if drawn.dividers[0].contains(point) {
                return MouseTarget::GitEdge {
                    divider: Divider::Left,
                    at: x,
                };
            }
            if drawn.dividers[1].contains(point) {
                return MouseTarget::GitEdge {
                    divider: Divider::Right,
                    at: x,
                };
            }
            for rows in &drawn.rows {
                if rows.area.contains(point) {
                    return MouseTarget::GitRow {
                        pane: rows.pane,
                        line: rows.first + usize::from(y - rows.area.y),
                    };
                }
            }
        }
        // the popup covers everything else while it is open
        if let Some((rows, top)) = self.popup_rows {
            if !rows.contains(point) {
                return MouseTarget::Nothing;
            }
            if let Some((diff, top)) = self.commit_diff
                && diff.contains(point)
                && x - diff.x < commit::TICK_END
            {
                return MouseTarget::CommitDiffLine(top + usize::from(y - diff.y));
            }
            if let Some((list, files)) = self.commit_rows.as_ref() {
                let hit = list
                    .contains(point)
                    .then(|| files.get(usize::from(y - list.y)).copied().flatten())
                    .flatten();
                if let Some(hit) = hit {
                    let (start, end) = hit.tick;
                    let on_tick = x >= list.x + start && x < list.x + end;
                    return MouseTarget::CommitFile {
                        row: hit.row,
                        on_tick,
                    };
                }
            }
            return MouseTarget::PopupRow(top + usize::from(y - rows.y));
        }
        if self.branch.is_some_and(|branch| branch.contains(point)) {
            return MouseTarget::Branch;
        }
        if self.tree_edge.is_some_and(|edge| edge.contains(point)) {
            return MouseTarget::TreeEdge(x);
        }
        if self.dividers.iter().any(|divider| divider.contains(point)) {
            // the edge before the window right of the divider
            let right = ratatui::layout::Position::new(x + 1, y);
            let window = self
                .windows
                .iter()
                .find(|window| window.tab_bar.contains(right) || window.text.contains(right));
            if let Some(window) = window {
                return MouseTarget::WindowEdge {
                    window: window.id,
                    vertical: true,
                    at: x,
                };
            }
        }
        let top = self.windows.iter().map(|window| window.tab_bar.y).min();
        for window in &self.windows {
            if window.tab_bar.contains(point) {
                // past the tabs of a window with one above it, a drag moves its top edge
                let edge = if top.is_some_and(|top| window.tab_bar.y > top) {
                    MouseTarget::WindowEdge {
                        window: window.id,
                        vertical: false,
                        at: y,
                    }
                } else {
                    MouseTarget::Nothing
                };
                return window
                    .tabs
                    .iter()
                    .find(|(columns, _)| columns.contains(&x))
                    .map_or(edge, |&(_, index)| MouseTarget::Tab(window.id, index));
            }
            if window
                .annotations
                .is_some_and(|column| column.contains(point))
            {
                let line = self.text_position(editor, window.id, x, y).line;
                return MouseTarget::Annotation(window.id, line);
            }
            if window.text.contains(point) {
                let pos = self.text_position(editor, window.id, x, y);
                return MouseTarget::Text(window.id, pos);
            }
        }
        match self.tree_rows {
            Some((rows, top)) if rows.contains(point) => {
                MouseTarget::TreeRow(top + usize::from(y - rows.y))
            }
            _ => MouseTarget::Nothing,
        }
    }

    /// The text position in `window` drawn nearest to (`x`, `y`); outside its text, the
    /// closest edge, so a drag keeps selecting when it strays.
    pub fn text_position(&self, editor: &Editor, window: WindowId, x: u16, y: u16) -> Position {
        let Some(body) = self.window(window).map(|layout| layout.body) else {
            return editor.cursor().pos;
        };
        let x = x.clamp(body.x, body.right().saturating_sub(1).max(body.x));
        let y = y.clamp(body.y, body.bottom().saturating_sub(1).max(body.y));
        let content = editor.window(window);
        if let Some(preview) = &content.view.preview {
            let lines = preview.lines.borrow();
            let line =
                (preview.top.get() + usize::from(y - body.y)).min(lines.len().saturating_sub(1));
            let screen_col = usize::from(x - body.x);
            let mut shown = 0;
            let col = lines.get(line).map_or(0, |text| {
                text.chars()
                    .take_while(|c| {
                        shown += c.width().unwrap_or(0);
                        shown <= screen_col
                    })
                    .count()
            });
            return Position::new(line, col);
        }
        let viewport = content.view.viewport.get();
        let buffer = content.document.buffer();
        // a row a closed fold takes shows its first line
        let folds = &content.view.folds;
        let row = folds.row_of(viewport.top) + usize::from(y - body.y);
        let line = folds.line_at_row(row).min(buffer.last_line());
        let screen_col = viewport.left + usize::from(x - body.x);
        let mut shown = 0;
        let col = buffer
            .line(line)
            .chars()
            .take_while(|&c| {
                shown += char_width(c, shown);
                shown <= screen_col
            })
            .count();
        Position::new(line, col)
    }

    /// Lines of text `window` shows.
    pub fn text_height(&self, window: WindowId) -> usize {
        self.window(window)
            .map_or(0, |layout| layout.body.height.into())
    }

    fn window(&self, id: WindowId) -> Option<&WindowLayout> {
        self.windows.iter().find(|window| window.id == id)
    }
}

/// Everything one frame shows.
pub struct Screen<'a> {
    pub editor: &'a Editor,
    /// Keys of the command being typed.
    pub pending: &'a [Key],
    /// The Project tool window, while it is shown.
    pub project: Option<ProjectPanel<'a>>,
    /// The Commit dialog, over the editor, while it is open.
    pub commit: Option<CommitView<'a>>,
    /// The Git panel, over the editor, while it is open.
    pub git_panel: Option<&'a GitPanel>,
    /// The side-by-side diff viewer, over everything, while it is open.
    pub diff: Option<&'a DiffView>,
    /// The merge window, over everything (the Conflicts dialog too), while it is open.
    pub merge: Option<&'a MergeView>,
    /// The popup over everything, while one is open.
    pub popup: Option<&'a Popup>,
    /// The `/` or `?` prompt and the pattern typed so far, while one is typed.
    pub search_prompt: Option<(char, &'a str)>,
    /// Where keys go: the editor's mode, or the tool window's or popup's.
    pub mode: Mode,
    /// The repository's status, while the project is in one.
    pub git: Option<&'a GitStatus>,
    /// Lines changed since the last commit, for the gutter markers.
    pub line_changes: Option<&'a LineChanges>,
    /// Files annotated with git blame, shown before their line numbers.
    pub annotations: Option<&'a HashMap<PathBuf, Blame>>,
    /// What runs in the background (Update Project, Push, Fetch) and git's latest words.
    pub progress: Option<(&'static str, &'a str)>,
    /// The leader's guide, while keys typed after `<Space>` wait for more.
    pub which_key: Option<&'a Guide>,
}

impl<'a> Screen<'a> {
    /// Just the editor, with keys going to it.
    #[cfg(test)]
    pub fn of(editor: &'a Editor) -> Self {
        Self {
            editor,
            pending: &[],
            project: None,
            commit: None,
            git_panel: None,
            diff: None,
            merge: None,
            popup: None,
            search_prompt: None,
            mode: editor.mode(),
            git: None,
            line_changes: None,
            annotations: None,
            progress: None,
            which_key: None,
        }
    }
}

/// Draws the whole screen; returns where things went, for the mouse.
pub fn render(frame: &mut Frame, screen: &Screen) -> ScreenLayout {
    let Screen {
        editor,
        pending,
        project,
        commit,
        git_panel,
        diff,
        merge,
        popup,
        search_prompt,
        mode,
        git,
        progress,
        which_key: guide,
        ..
    } = *screen;
    let mut layout = ScreenLayout::default();
    clear(frame, frame.area());
    let [main_area, status_area, message_area] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let editor_area = match project {
        Some(panel) => {
            // the editor keeps some room however far the edge is dragged
            let width = panel
                .tree
                .width()
                .min(main_area.width.saturating_sub(MIN_EDITOR_WIDTH));
            let [tree_area, editor_area] =
                Layout::horizontal([Constraint::Length(width), Constraint::Fill(1)])
                    .areas(main_area);
            layout.tree_rows = Some(project::render(frame, panel, git, tree_area));
            let edge = tree_area.right().saturating_sub(1);
            layout.tree_edge = Some(Rect::new(edge, tree_area.y, 1, tree_area.height));
            editor_area
        }
        None => main_area,
    };
    let editor_has_focus = !matches!(
        mode,
        Mode::ProjectTree
            | Mode::Popup
            | Mode::CommitFiles
            | Mode::CommitMessage
            | Mode::DiffView
            | Mode::MergeView
            | Mode::GitPanel
            | Mode::GitFilter
    );
    let mut cursor_at = None;
    editor.windows_area.set(to_area(editor_area));
    for (id, area) in editor.layout().arrange(to_area(editor_area)) {
        let area = Rect::new(area.x, area.y, area.width, area.height);
        let (window, cursor) = render_window(frame, editor, id, area, screen);
        if id == editor.active_window() {
            cursor_at = cursor;
        }
        // side-by-side windows have a column between them
        if area.right() < editor_area.right() {
            let divider = vec![Line::raw(DIVIDER); area.height.into()];
            let column = Rect::new(area.right(), area.y, 1, area.height);
            frame.render_widget(Paragraph::new(divider).style(divider_style()), column);
            layout.dividers.push(column);
        }
        layout.windows.push(window);
    }

    layout.branch = render_status(frame, editor, mode, pending, git, status_area);
    if let Some((words, shown)) = editor.command_completions() {
        render_completions(frame, words, shown, status_area);
    }
    if let Some((prompt, pattern)) = search_prompt {
        render_command_line(frame, prompt, pattern, message_area);
    } else if editor.mode() == Mode::Command {
        render_command_line(frame, ':', editor.command_line(), message_area);
    } else {
        match progress {
            // background work shows at the bottom of the window
            Some((operation, latest)) => frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("⟳ {operation}… {latest}"),
                    progress_style(),
                )),
                message_area,
            ),
            None => {
                // on a link in a Markdown preview, where it goes, as a browser's status bar
                let message = match editor.status() {
                    Some(status) => Line::raw(status.to_string()),
                    None => editor.preview_link().map_or_else(Line::default, |target| {
                        Line::styled(format!("↗ {target}"), link_hint_style())
                    }),
                };
                frame.render_widget(Paragraph::new(message), message_area);
            }
        }
        // with the tree focused there is no text cursor; its selection shows where you are
        if let Some(cursor) = cursor_at.filter(|_| editor_has_focus) {
            frame.set_cursor_position(cursor);
        }
    }
    if let Some(guide) = guide {
        layout.which_key = Some(which_key::render(frame, guide, main_area));
    }
    if let Some(panel) = git_panel {
        layout.git = Some(git::render(frame, panel, frame.area()));
        layout.popup_rows = Some((frame.area(), 0));
    }
    if let Some(view) = commit {
        let drawn = commit::render(frame, view, frame.area());
        // the whole dialog counts as its rows: a click inside stays, one outside closes it
        layout.popup_rows = Some((drawn.area, 0));
        if diff.is_none() && popup.is_none() && merge.is_none() {
            layout.commit_rows = Some((drawn.rows, drawn.hits));
            layout.commit_diff = drawn.diff;
        }
    }
    if let Some(view) = diff {
        diff::render(frame, view, frame.area());
        layout.popup_rows = Some((frame.area(), 0));
    }
    layout.popup_rows = match popup {
        Some(Popup::Everywhere(everywhere)) => {
            Some(search::render(frame, everywhere, frame.area()))
        }
        Some(Popup::Text(find)) => Some(find::render(frame, find, frame.area())),
        Some(Popup::Help(help)) => Some(help::render(frame, help, frame.area())),
        Some(Popup::Branches(list)) => Some(branches::render(frame, list, frame.area())),
        Some(Popup::Conflicts(list)) => Some(conflicts::render(frame, list, frame.area())),
        Some(Popup::File(dialog)) => Some(file_dialog::render(frame, dialog, frame.area())),
        Some(Popup::Commands(picker)) => Some(command_picker::render(frame, picker, frame.area())),
        Some(Popup::Settings(panel)) => Some(settings::render(frame, panel, frame.area())),
        Some(Popup::Theme(picker)) => Some(theme_picker::render(frame, picker, frame.area())),
        None => layout.popup_rows,
    };
    if let Some(view) = merge {
        merge::render(frame, view, frame.area());
        layout.popup_rows = Some((frame.area(), 0));
    }
    // what covers the panel takes the mouse: its parts are no longer reachable
    if commit.is_some() || diff.is_some() || popup.is_some() || merge.is_some() {
        layout.git = None;
    }
    layout.covered = guide.is_some()
        || git_panel.is_some()
        || commit.is_some()
        || diff.is_some()
        || popup.is_some()
        || merge.is_some();
    layout
}

/// Who last changed `line` and when, coloured by how old the change is among the file's;
/// blank for a line not committed yet.
fn annotation(blame: Option<&Blame>, line: usize, width: usize) -> Span<'static> {
    let Some((blame, commit)) = blame.and_then(|blame| Some((blame, blame.line(line)?))) else {
        return Span::raw(" ".repeat(width));
    };
    let text = format!("{} {}", commit.date, commit.author);
    let text: String = text.chars().take(width.saturating_sub(1)).collect();
    let last = annotation_ages().len() - 1;
    let step = (blame.age(commit) * last as f32).round() as usize;
    let style = Style::new().fg(annotation_ages()[step.min(last)]);
    Span::styled(format!("{text:<width$}"), style)
}

/// The gutter mark beside `line` for the changes since the last commit:
/// a bar on added and modified lines, a notch where lines were deleted.
fn change_marker(hunks: &[Hunk], line: usize) -> Span<'static> {
    let marker = hunks.iter().find_map(|hunk| match hunk.kind {
        HunkKind::Added if hunk.lines.contains(&line) => Some(("▎", FileStatus::Added)),
        HunkKind::Modified if hunk.lines.contains(&line) => Some(("▎", FileStatus::Modified)),
        // shown under the line before the deletion, or over the first line
        HunkKind::Deleted if hunk.lines.start == line + 1 => Some(("▁", FileStatus::Deleted)),
        HunkKind::Deleted if hunk.lines.start == 0 && line == 0 => Some(("▔", FileStatus::Deleted)),
        _ => None,
    });
    marker.map_or_else(
        || Span::raw(" "),
        |(mark, status)| Span::styled(mark, Style::new().fg(theme::git_color(status))),
    )
}

fn to_area(rect: Rect) -> Area {
    Area {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// Draws window `id` (its tabs, then its text) in `area`; returns where its parts went and
/// where its cursor is on screen (none while an empty window shows its hints).
fn render_window(
    frame: &mut Frame,
    editor: &Editor,
    id: WindowId,
    area: Rect,
    screen: &Screen,
) -> (WindowLayout, Option<(u16, u16)>) {
    let Screen {
        search_prompt,
        git,
        line_changes,
        annotations,
        ..
    } = *screen;
    let content = editor.window(id);
    let is_active = id == editor.active_window();
    let [tabs_area, text_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let buffer = content.document.buffer();
    // no file in the window: the keys that lead everywhere, until you start typing
    let is_empty = buffer.path().is_none()
        && !buffer.is_dirty()
        && buffer.line_count() == 1
        && buffer.line_len(0) == 0;
    let shows_hints = is_empty && !(is_active && editor.mode() == Mode::Insert);
    let tabs = if shows_hints && content.tabs.len() == 1 {
        // nothing is open, so there is no tab to show
        tabs::render_empty(frame, tabs_area);
        Vec::new()
    } else {
        tabs::render(frame, &content, is_active, git, tabs_area)
    };
    if let Some(preview) = &content.view.preview {
        let flash = editor.flash().filter(|_| is_active);
        let root = screen.project.as_ref().map(|panel| panel.tree.root());
        let (body, cursor) = render_preview(frame, buffer, preview, flash, text_area, root);
        let window = WindowLayout {
            id,
            tabs,
            tab_bar: tabs_area,
            text: text_area,
            body,
            annotations: None,
        };
        return (window, Some(cursor));
    }

    // an image file, or an SVG showing its picture: the window shows the image, not any text
    let shows_a_picture = content.view.picture.get();
    if let Some(path) = buffer
        .path()
        .filter(|path| crate::graphics::payload::opens_as_an_image_tab(path) || shows_a_picture)
    {
        let placement = if crate::graphics::enabled() {
            crate::graphics::payload::info(path).map(|payload| {
                let (room_columns, room_rows) =
                    (usize::from(text_area.width), usize::from(text_area.height));
                let (columns, rows, natural) = if shows_a_picture {
                    // an SVG is vector: it fills the window, however small its own size
                    let (columns, rows) = crate::graphics::fill(
                        payload.width,
                        payload.height,
                        room_columns,
                        room_rows,
                    );
                    (columns, rows, false)
                } else {
                    // at its own size, or the whole image shrunk into the window
                    crate::graphics::fit(
                        payload.width,
                        payload.height,
                        room_columns,
                        Some(room_rows),
                    )
                };
                Placement {
                    natural,
                    ..Placement::whole(
                        path.to_path_buf(),
                        text_area.x,
                        text_area.y,
                        columns as u16,
                        rows as u16,
                    )
                }
            })
        } else {
            None
        };
        *content.view.image.borrow_mut() = placement.clone();
        clear(frame, text_area);
        if placement.is_none() {
            // not shown as an image: say so instead of an empty window
            let name = path.file_name().map_or_else(
                || String::from("?"),
                |name| name.to_string_lossy().to_string(),
            );
            frame.render_widget(
                Paragraph::new(vec![Line::from(format!("[image: {name}]"))]),
                text_area,
            );
        }
        let window = WindowLayout {
            id,
            tabs,
            tab_bar: tabs_area,
            text: text_area,
            body: text_area,
            annotations: None,
        };
        return (window, None);
    }
    *content.view.image.borrow_mut() = None;

    if shows_hints {
        start::render(frame, text_area);
        let window = WindowLayout {
            id,
            tabs,
            tab_bar: tabs_area,
            text: text_area,
            body: text_area,
            annotations: None,
        };
        return (window, None);
    }
    let blame = buffer.path().and_then(|path| annotations?.get(path));
    let annotation_width = if blame.is_some() { ANNOTATION_WIDTH } else { 0 };
    let gutter_width = annotation_width + buffer.line_count().to_string().len() + GUTTER_PADDING;
    let [gutter_area, body_area] =
        Layout::horizontal([Constraint::Length(gutter_width as u16), Constraint::Fill(1)])
            .areas(text_area);

    // another window may have shortened the text under this one's cursor
    let cursor = content.view.cursor();
    let line = cursor.line.min(buffer.last_line());
    let cursor = Position::new(line, cursor.col.min(buffer.line_len(line)));
    let folds = &content.view.folds;
    // in a closed fold, the cursor shows at the start of the fold's line
    let cursor_col = if folds.around(cursor.line).is_some() {
        0
    } else {
        screen_width(buffer.line(cursor.line), cursor.col)
    };
    let cursor_row = folds.row_of(cursor.line);
    let mut viewport = content.view.viewport.get();
    if content.view.center_cursor.take() {
        let top = cursor_row.saturating_sub(usize::from(body_area.height) / 2);
        viewport.top = folds.line_at_row(top);
    }
    viewport.follow(
        cursor.line,
        cursor_col,
        (body_area.width.into(), body_area.height.into()),
        buffer.last_line(),
        folds,
    );
    content.view.viewport.set(viewport);

    // the line each row shows, and the last line of a closed fold drawn there
    let mut rows: Vec<(usize, Option<usize>)> = Vec::new();
    let mut next = viewport.top;
    while rows.len() < usize::from(body_area.height) && next < buffer.line_count() {
        match folds.around(next) {
            Some((start, end)) => {
                rows.push((start, Some(end)));
                next = end + 1;
            }
            None => {
                rows.push((next, None));
                next += 1;
            }
        }
    }
    let visible = viewport.top..next;
    let hunks = buffer
        .path()
        .and_then(|path| Some(line_changes?.of(path)))
        .unwrap_or_default();
    let numbers: Vec<Line> = rows
        .iter()
        .map(|&(line, _)| {
            let row = folds.row_of(line);
            let style = if row == cursor_row {
                current_line_number_style()
            } else {
                gutter_style()
            };
            // relative: how many rows away from the cursor's, which keeps its own number
            let shown = if editor.relative_numbers() && row != cursor_row {
                row.abs_diff(cursor_row)
            } else {
                line + 1
            };
            let number = format!(
                "{:>width$}",
                shown,
                width = gutter_width - GUTTER_PADDING - annotation_width
            );
            Line::from(vec![
                annotation(blame, line, annotation_width),
                Span::styled(number, style),
                change_marker(hunks, line),
                Span::raw(" "),
            ])
        })
        .collect();
    let selection = editor.selection().filter(|_| is_active);
    let flash = editor.flash().filter(|_| is_active);
    let jump_labels = editor.jump_labels().filter(|_| is_active);
    let highlights = content.document.highlights(visible.clone());
    // while a pattern is typed, its matches show as it grows; afterwards, the last search's
    let (matches, current_match) = match search_prompt.filter(|_| is_active) {
        Some((prompt, pattern)) => editor.preview_matches(pattern, prompt == '/', visible.clone()),
        None => (
            editor.search_matches(content.document, visible.clone()),
            Some(cursor),
        ),
    };
    let found = Found {
        matches: &matches,
        current: current_match,
    };
    let drawn_text_line = |line: usize| {
        let selection = selection.map(|range| range.on_line(buffer, line));
        let mut styles = line_styles(line, buffer.line_len(line), &highlights, &found, selection);
        if let Some(Flash::Text(range)) = flash
            && let Some(cols) =
                selected_cols(range.on_line(buffer, line), line, buffer.line_len(line))
        {
            for cell in styles.iter_mut().take(cols.end).skip(cols.start) {
                *cell = cell.patch(flash_style());
            }
        }
        if let Some(labels) = jump_labels {
            let text = labelled_line(buffer.line(line), line, labels, &mut styles);
            return drawn_line(
                text.slice(..),
                viewport.left,
                body_area.width.into(),
                &styles,
                editor.shows_whitespace(),
            );
        }
        drawn_line(
            buffer.line(line),
            viewport.left,
            body_area.width.into(),
            &styles,
            editor.shows_whitespace(),
        )
    };
    let text: Vec<Line> = rows
        .iter()
        .map(|&(line, fold_end)| {
            let mut drawn = drawn_text_line(line);
            if let Some(end) = fold_end {
                let hidden = crate::text::counted(end - line + 1, "line");
                drawn
                    .spans
                    .push(Span::styled(format!(" ··· {hidden} "), fold_style()));
            }
            drawn
        })
        .collect();
    frame.render_widget(Paragraph::new(numbers), gutter_area);
    frame.render_widget(Paragraph::new(text), body_area);
    let window = WindowLayout {
        id,
        tabs,
        tab_bar: tabs_area,
        text: text_area,
        body: body_area,
        annotations: blame.map(|_| Rect {
            width: annotation_width as u16,
            ..gutter_area
        }),
    };
    let cursor_at = (
        body_area.x + (cursor_col - viewport.left) as u16,
        body_area.y + (cursor_row - folds.row_of(viewport.top)) as u16,
    );
    (window, Some(cursor_at))
}

/// The first line of the page drawn from the last block of the text that starts at or before
/// `text_line`.
fn page_line_of(sources: &[usize], text_line: usize) -> usize {
    let block = sources.iter().filter(|&&source| source <= text_line).max();
    block
        .and_then(|block| sources.iter().position(|source| source == block))
        .unwrap_or(0)
}

/// A Markdown tab's rendered page in `area`, scrolled to keep the preview's cursor in view,
/// with its selection; returns where the page went and where the cursor is on screen.
fn render_preview(
    frame: &mut Frame,
    buffer: &Buffer,
    preview: &Preview,
    flash: Option<Flash>,
    area: Rect,
    root: Option<&Path>,
) -> (Rect, (u16, u16)) {
    let [_, body] = Layout::horizontal([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let page = markdown::page(buffer, body.width.into(), root);
    // the cursor moves over the page's text as it was last drawn
    let drawn = (buffer.revision(), usize::from(body.width));
    if preview.drawn.get() != Some(drawn) {
        preview.drawn.set(Some(drawn));
        *preview.lines.borrow_mut() = page.lines.iter().map(Line::to_string).collect();
        *preview.sources.borrow_mut() = page.sources.clone();
        *preview.links.borrow_mut() = page.links.clone();
        *preview.anchors.borrow_mut() = page.anchors.clone();
        *preview.page_images.borrow_mut() = page.images.clone();
    }
    let height = usize::from(body.height);
    // just opened: at the heading a link asked for, or the page's line for the text's
    let heading = preview.going_to.take().map(|anchor| {
        let found = page.anchors.iter().find(|(name, _)| *name == anchor);
        found.map_or(0, |(_, line)| *line)
    });
    let opening = preview.opening_at.take();
    let at = heading
        .map(|line| (line, 0))
        .or_else(|| opening.map(|text_line| (page_line_of(&page.sources, text_line), height / 4)));
    if let Some((line, above)) = at {
        let cursor = Position::new(line, 0);
        preview.cursor.set(cursor);
        preview.opened.set(Some(cursor));
        preview.top.set(line.saturating_sub(above));
    }
    let last = page.lines.len().saturating_sub(1);
    let cursor = preview.cursor.get();
    let cursor = Position::new(cursor.line.min(last), cursor.col);
    let top = preview
        .top
        .get()
        .min(cursor.line)
        .max((cursor.line + 1).saturating_sub(height));
    preview.top.set(top);
    // a selection, or what a yank just copied
    let (selected, style) = match flash {
        Some(Flash::Page(start, end, linewise)) => (Some((start, end, linewise)), flash_style()),
        _ => (preview.selected(), selection_style()),
    };
    let lines: Vec<Line> = page
        .lines
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(index, line)| match selected {
            Some((start, end, linewise)) if (start.line..=end.line).contains(&index) => {
                let from = if linewise || index > start.line {
                    0
                } else {
                    start.col
                };
                let to = if linewise || index < end.line {
                    usize::MAX
                } else {
                    end.col + 1
                };
                with_style_on(line, from..to, style)
            }
            _ => line.clone(),
        })
        .collect();
    clear(frame, area);
    frame.render_widget(Paragraph::new(lines), body);
    // the images' cells for the terminal to draw, squeezed to what stays visible
    *preview.images.borrow_mut() = image_placements(&page.images, top, height, body);
    let text = preview.lines.borrow();
    let before: String = text
        .get(cursor.line)
        .map(|line| line.chars().take(cursor.col).collect())
        .unwrap_or_default();
    let column = (UnicodeWidthStr::width(before.as_str()) as u16).min(body.width.saturating_sub(1));
    (body, (body.x + column, body.y + (cursor.line - top) as u16))
}

/// The images the preview draws now: one per image partly or fully inside the view. A partly
/// scrolled image shows only its rows inside the window, at their true size, so it neither
/// spills over the tab bar, the status bar or the window below, nor squashes.
fn image_placements(
    images: &[markdown::PageImage],
    top: usize,
    height: usize,
    body: Rect,
) -> Vec<Placement> {
    images
        .iter()
        .filter_map(|image| {
            let from = image.line.max(top);
            let to = (image.line + image.height).min(top + height);
            let room = usize::from(body.width).saturating_sub(image.col);
            (from < to && room > 0).then(|| Placement {
                path: image.path.clone(),
                x: body.x + image.col as u16,
                y: body.y + (from - top) as u16,
                width: image.width.min(room) as u16,
                height: image.height as u16,
                rows: (from - image.line) as u16..(to - image.line) as u16,
                natural: image.natural,
            })
        })
        .collect()
}

/// The `prompt` + `text` window of `width` screen columns that keeps the cursor (the char
/// offset `cursor` into `text`) in sight: what to show, and the cursor's column within it.
/// A wide char (日) takes two columns, as it does on screen.
pub(super) fn input_window(
    width: usize,
    prompt: &str,
    text: &str,
    cursor: usize,
) -> (String, String, u16) {
    let w = |c: char| char_width(c, 0);
    let prompt_width: usize = prompt.chars().map(w).sum();
    let cursor_column = prompt_width + text.chars().take(cursor).map(w).sum::<usize>();
    // the window starts late enough that the cursor is the last column, or at the start
    let start = cursor_column.saturating_sub(width.saturating_sub(1));
    let mut shown_prompt = String::new();
    let mut shown_text = String::new();
    let mut column = 0;
    for (c, is_text) in prompt
        .chars()
        .map(|c| (c, false))
        .chain(text.chars().map(|c| (c, true)))
    {
        let cw = w(c);
        if column >= start && column + cw <= start + width {
            if is_text {
                shown_text.push(c);
            } else {
                shown_prompt.push(c);
            }
        } else if column >= start + width {
            break;
        }
        column += cw;
    }
    let column = (cursor_column - start).min(width.saturating_sub(1)) as u16;
    (shown_prompt, shown_text, column)
}

/// `prompt` in grey, then `text` with its cursor; when the two are wider than `area`, the
/// window scrolls to keep the cursor in sight.
fn input(frame: &mut Frame, area: Rect, prompt: &str, text: &str, cursor: usize) {
    let (shown_prompt, shown_text, column) =
        input_window(usize::from(area.width), prompt, text, cursor);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(shown_prompt, theme::hint_style()),
            Span::raw(shown_text),
        ])),
        area,
    );
    frame.set_cursor_position((area.x + column, area.y));
}

/// A popup `width` × `height` cells (at most the screen's), centred across `screen`; `top`
/// gets the rows left free and says how many go above it.
fn popup_area(screen: Rect, width: u16, height: u16, top: impl Fn(u16) -> u16) -> Rect {
    let (width, height) = (width.min(screen.width), height.min(screen.height));
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + top(screen.height - height);
    Rect::new(x, y, width, height)
}

/// Empties `area` back to the theme's base colours (not the terminal's).
fn clear(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
    frame.buffer_mut().set_style(area, theme::base_style());
}

/// Clears `area` and draws a popup's rounded frame on it, `title` in its top edge (none if
/// empty); returns the area inside the frame.
fn popup_frame(frame: &mut Frame, area: Rect, title: &str) -> Rect {
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border_style())
        .style(theme::popup_style());
    if !title.is_empty() {
        // its own colour: the title sits on the border, whose colour it would take
        let style = theme::TITLE_STYLE.fg(theme::active().foreground);
        block = block.title(Span::styled(title.to_string(), style));
    }
    let inner = block.inner(area);
    clear(frame, area);
    frame.render_widget(block, area);
    inner
}

/// `line` with `style` patched onto its chars in `chars` (an empty line gets one cell).
fn with_style_on(
    line: &Line<'static>,
    chars: std::ops::Range<usize>,
    style: Style,
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut at = 0;
    for span in &line.spans {
        let mut plain = String::new();
        let mut styled = String::new();
        for c in span.content.chars() {
            if chars.contains(&at) {
                if !plain.is_empty() {
                    spans.push(Span::styled(std::mem::take(&mut plain), span.style));
                }
                styled.push(c);
            } else {
                if !styled.is_empty() {
                    spans.push(Span::styled(
                        std::mem::take(&mut styled),
                        span.style.patch(style),
                    ));
                }
                plain.push(c);
            }
            at += 1;
        }
        spans.push(Span::styled(plain, span.style));
        spans.push(Span::styled(styled, span.style.patch(style)));
    }
    spans.retain(|span| !span.content.is_empty());
    if at == 0 {
        spans.push(Span::styled(" ", style));
    }
    Line::from(spans)
}

/// What `<Tab>` goes through on the command line, over the status bar as Neovim's wildmenu
/// draws it, the one shown marked; it starts late enough to show that one.
fn render_completions(frame: &mut Frame, words: &[String], shown: Option<usize>, area: Rect) {
    let width = |word: &String| word.chars().map(|c| char_width(c, 0)).sum::<usize>() + 2;
    let mut first = 0;
    if let Some(shown) = shown {
        while words[first..=shown].iter().map(width).sum::<usize>() > area.width.into() {
            first += 1;
        }
    }
    let spans: Vec<Span> = words
        .iter()
        .enumerate()
        .skip(first)
        .map(|(index, word)| {
            let style = if Some(index) == shown {
                selection_style()
            } else {
                Style::new()
            };
            Span::styled(format!(" {word} "), style)
        })
        .collect();
    clear(frame, area);
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(status_style()),
        area,
    );
}

/// A `:` command or `/` pattern being typed, with the cursor at its end.
fn render_command_line(frame: &mut Frame, prompt: char, input: &str, area: Rect) {
    let text = format!("{prompt}{input}");
    let width: usize = text.chars().map(|c| char_width(c, 0)).sum();
    let cursor_x = width.min(area.width.saturating_sub(1).into()) as u16;
    frame.render_widget(Paragraph::new(text), area);
    frame.set_cursor_position((area.x + cursor_x, area.y));
}

fn render_status(
    frame: &mut Frame,
    editor: &Editor,
    mode: Mode,
    pending: &[Key],
    git: Option<&GitStatus>,
    area: Rect,
) -> Option<Rect> {
    let buffer = editor.buffer();
    let name = buffer.path().map_or_else(
        || "[No Name]".to_string(),
        |path| path.display().to_string(),
    );
    let dirty = if buffer.is_dirty() { " [+]" } else { "" };
    // the branch sits between the mode and the file, like a breadcrumb
    let branch = git.map_or_else(String::new, |status| {
        // incoming and outgoing commits
        let count = |arrow: char, count: usize| {
            if count > 0 {
                format!(" {arrow}{count}")
            } else {
                String::new()
            }
        };
        let (incoming, outgoing) = (count('↓', status.behind), count('↑', status.ahead));
        format!(" {BRANCH_ICON} {}{incoming}{outgoing} ", status.branch)
    });
    let mode_label = format!(" {} ", mode.label());
    let branch_area = (!branch.is_empty()).then(|| {
        let x = area.x + mode_label.chars().count() as u16;
        Rect::new(x, area.y, branch.chars().count() as u16, 1)
    });
    let left = Line::from(vec![
        Span::styled(mode_label, mode_style()),
        Span::styled(branch, branch_style()),
        Span::raw(format!(" {name}{dirty}")),
    ]);
    let cursor = editor.cursor().pos;
    let language = editor.language_name().unwrap_or("Plain text");
    let recording = editor
        .recording_macro()
        .map_or_else(String::new, |register| format!("recording @{register}  "));
    let right = format!(
        "{recording}{}  {language}  {}:{} ",
        pending_keys(pending),
        cursor.line + 1,
        cursor.col + 1
    );
    // the right side keeps its width; a long file name is cut instead of covering it
    let [left_area, right_area] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(right.chars().count() as u16),
    ])
    .areas(area);

    frame.render_widget(Paragraph::new(left).style(status_style()), left_area);
    frame.render_widget(Paragraph::new(right).style(status_style()), right_area);
    branch_area
}

/// `line` while `s` / `S` labels show: dimmed, its matches lit, each label over the char
/// after its match (`S`: also over its node's first char), past the end if need be.
fn labelled_line(
    text: RopeSlice,
    line: usize,
    labels: &JumpLabels,
    styles: &mut Vec<Style>,
) -> Rope {
    for style in styles.iter_mut() {
        *style = style.patch(jump_backdrop_style());
    }
    let mut chars: Vec<char> = text.chars().collect();
    let mut placed = Vec::new();
    for target in &labels.targets {
        if labels.nodes && target.start.line == line {
            placed.push((target.start.col, target.label));
        }
        if !labels.nodes && target.start.line == line {
            for style in styles
                .iter_mut()
                .take(target.end.col)
                .skip(target.start.col)
            {
                *style = style.patch(jump_match_style());
            }
        }
        if target.end.line == line {
            placed.push((target.end.col, target.label));
        }
    }
    for (col, label) in placed {
        if chars.len() <= col {
            chars.resize(col + 1, ' ');
        }
        chars[col] = label;
        if styles.len() <= col + 1 {
            styles.resize(col + 2, Style::new());
        }
        styles[col] = jump_label_style();
    }
    Rope::from(chars.into_iter().collect::<String>())
}

/// Pending keys as typed, like vim's `showcmd`.
fn pending_keys(pending: &[Key]) -> String {
    pending
        .iter()
        .map(|key| match key.code {
            // a space would show as nothing, so <Space> (the leader) gets a visible mark
            KeyCode::Char(' ') => '␣',
            KeyCode::Char(c) => c,
            _ => '?',
        })
        .collect()
}

/// Screen columns taken by the first `chars` chars of `line`.
fn screen_width(line: RopeSlice, chars: usize) -> usize {
    line.chars()
        .take(chars)
        .fold(0, |col, c| col + char_width(c, col))
}

/// Char columns of `line` inside the selection; past the text when its line break is selected.
/// A block is first cut to the line with `Range::on_line`.
pub(super) fn selected_cols(
    range: Range,
    line: usize,
    len: usize,
) -> Option<std::ops::Range<usize>> {
    match range {
        Range::Lines { first, last } => (first..=last).contains(&line).then_some(0..len + 1),
        Range::Chars { start, end } => {
            if line < start.line || line > end.line {
                return None;
            }
            let from = if line == start.line { start.col } else { 0 };
            let to = if line == end.line { end.col } else { len + 1 };
            (from < to).then_some(from..to)
        }
        Range::Block { .. } => None,
    }
}

/// The part of `line` between screen columns `left` and `left + width`, tabs expanded, each
/// char drawn in its style from `styles`. `styles` has one more entry than the line has chars:
/// the line break, drawn as one cell when it has a background (it is selected).
fn visible_line(line: RopeSlice, left: usize, width: usize, styles: &[Style]) -> Line<'static> {
    drawn_line(line, left, width, styles, false)
}

/// `visible_line`, with spaces and tabs drawn as faint `·` and `→` when `whitespace` is set.
fn drawn_line(
    line: RopeSlice,
    left: usize,
    width: usize,
    styles: &[Style],
    whitespace: bool,
) -> Line<'static> {
    let mut segments: Vec<(String, Style)> = Vec::new();
    let mut push = |text: &str, style: Style| match segments.last_mut() {
        Some((last, last_style)) if *last_style == style => last.push_str(text),
        _ => segments.push((text.to_string(), style)),
    };
    let mut col = 0;
    for (index, c) in line.chars().enumerate() {
        let char_width = char_width(c, col);
        if col >= left + width {
            break;
        }
        if col >= left && col + char_width <= left + width {
            let style = styles[index];
            match c {
                ' ' if whitespace => push(WHITESPACE_SPACE, style.patch(whitespace_style())),
                '\t' if whitespace => {
                    push(WHITESPACE_TAB, style.patch(whitespace_style()));
                    push(&" ".repeat(char_width - 1), style);
                }
                '\t' => push(&" ".repeat(char_width), style),
                c if c.is_control() => push(&UNPRINTABLE.to_string(), style),
                c => push(&c.to_string(), style),
            }
        }
        col += char_width;
    }
    let line_break = styles[line.len_chars()];
    if line_break.bg.is_some() && (left..left + width).contains(&col) {
        push(" ", line_break);
    }
    Line::from(
        segments
            .into_iter()
            .map(|(text, style)| Span::styled(text, style))
            .collect::<Vec<_>>(),
    )
}

/// The style of each char of `line` (and its line break): syntax colours, then the selection.
/// The first row to show so that `selected` is in a window of `height` rows, moving as
/// little as possible from `top`.
pub(super) fn scrolled_to(top: usize, selected: usize, height: usize) -> usize {
    if height == 0 || selected < top {
        selected
    } else if selected >= top + height {
        selected + 1 - height
    } else {
        top
    }
}

/// Search matches on screen, and where the current one starts.
struct Found<'a> {
    matches: &'a [(Position, Position)],
    current: Option<Position>,
}

fn line_styles(
    line: usize,
    len: usize,
    highlights: &[HighlightSpan],
    found: &Found,
    selection: Option<Range>,
) -> Vec<Style> {
    let mut styles = vec![Style::new(); len + 1];
    for span in highlights {
        if span.start.line > line || span.end.line < line {
            continue;
        }
        let from = if span.start.line == line {
            span.start.col
        } else {
            0
        };
        let to = if span.end.line == line {
            span.end.col
        } else {
            len
        };
        let style = theme::style_for(span.name);
        for cell in &mut styles[from.min(len)..to.min(len)] {
            *cell = cell.patch(style);
        }
    }
    for &(start, end) in found.matches.iter().filter(|(start, _)| start.line == line) {
        let style = if found.current == Some(start) {
            current_match_style()
        } else {
            search_match_style()
        };
        for cell in &mut styles[start.col.min(len)..end.col.min(len)] {
            *cell = cell.patch(style);
        }
    }
    if let Some(cols) = selection.and_then(|range| selected_cols(range, line, len)) {
        for cell in &mut styles[cols.start.min(len + 1)..cols.end.min(len + 1)] {
            *cell = cell.patch(selection_style());
        }
    }
    styles
}

fn char_width(c: char, col: usize) -> usize {
    match c {
        '\t' => TAB_STOP - col % TAB_STOP,
        c if c.is_control() => 1,
        c => c.width().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::QueryInput;
    use crate::project::FileFilter;
    use crate::search::FileSearch;
    use crate::testing::editor_after;
    use crate::text::Buffer;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ropey::Rope;

    fn shown(line: RopeSlice, left: usize, width: usize) -> String {
        let styles = vec![Style::new(); line.len_chars() + 1];
        let line = visible_line(line, left, width, &styles);
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn a_press_on_a_git_panel_divider_or_row_is_understood() {
        let dir = crate::testing::git_repository("panel-mouse", &[("a.txt", "1\n")]);
        let panel = crate::git_panel::GitPanel::open(&dir, None).unwrap();
        let editor = editor_after(Buffer::from_text("a"), "");
        let mut terminal = Terminal::new(TestBackend::new(140, 12)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    git_panel: Some(&panel),
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let on = |x, y| layout.target_at(&editor, x, y);
        use crate::git_panel::Divider::*;
        assert_eq!(
            on(31, 5),
            MouseTarget::GitEdge {
                divider: Left,
                at: 31
            }
        );
        assert_eq!(
            on(94, 5),
            MouseTarget::GitEdge {
                divider: Right,
                at: 94
            }
        );
        assert_eq!(
            on(10, 5),
            MouseTarget::GitRow {
                pane: crate::git_panel::Pane::Branches,
                line: 3,
            },
            "a row of the Branches pane"
        );
        assert_eq!(
            on(60, 6),
            MouseTarget::GitRow {
                pane: crate::git_panel::Pane::Log,
                line: 4,
            },
            "a row of the Log"
        );
        assert_eq!(
            on(10, 1),
            MouseTarget::PopupRow(1),
            "a pane's title row is not one of its list"
        );
    }

    /// The screen as text, one string per row.
    fn screen(editor: &Editor, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &Screen::of(editor));
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        crate::testing::screen_rows(buffer)
    }

    #[test]
    fn messages_stay_visible_with_a_long_file_name() {
        let long_path = format!("/{}/file.txt", "very-long-directory".repeat(10));
        let buffer = Buffer::open(std::path::Path::new(&long_path)).unwrap();
        let editor = editor_after(buffer, "<C-c>");
        let rows = screen(&editor, 60, 6);
        assert!(rows[5].starts_with("Type :qa"), "{rows:#?}");
        assert!(rows[4].ends_with("1:1 "), "{rows:#?}");
    }

    #[test]
    fn the_message_line_tells_where_the_link_at_the_cursor_goes() {
        let buffer = Buffer::open(std::path::Path::new("/nowhere/notes.md")).unwrap();
        let mut editor = editor_after(buffer, "i[site](https://x.dev) plain<Esc>gg<Tab>");
        // opening the page tells its keys, until the next key clears the message line
        let rows = screen(&editor, 40, 6);
        assert!(rows[5].starts_with("Page: / search"), "{rows:#?}");
        editor.clear_status();
        let rows = screen(&editor, 40, 6);
        assert!(rows[5].starts_with("↗ https://x.dev"), "{rows:#?}");
    }

    #[test]
    fn an_image_partly_scrolled_out_shows_only_its_rows_inside_the_window() {
        let image = || markdown::PageImage {
            path: std::path::PathBuf::from("a.png"),
            line: 4,
            col: 0,
            width: 9,
            height: 9,
            skip: 4..13,
            natural: false,
        };
        let body = Rect::new(1, 2, 40, 30);
        let shown = |top, height| {
            image_placements(&[image()], top, height, body)
                .into_iter()
                .map(|placed| (placed.y, placed.height, placed.rows))
                .collect::<Vec<_>>()
        };
        // fully inside: the image's own rows, at its own place
        assert_eq!(shown(0, 30), [(6, 9, 0..9)]);
        // scrolled partway past the top: its last 5 rows, from the window's first row, not
        // above it over the tab bar
        assert_eq!(shown(8, 30), [(2, 9, 4..9)]);
        // cut by the window's bottom: its first 3 rows, not over the status bar
        assert_eq!(shown(0, 7), [(6, 9, 0..3)]);
        // fully out: gone
        assert_eq!(shown(13, 30), []);
        // beside text, it starts at its own column
        let beside = markdown::PageImage { col: 7, ..image() };
        let placed = image_placements(&[beside], 0, 30, body);
        assert_eq!((placed[0].x, placed[0].width), (8, 9));
    }

    #[test]
    fn scrolling_the_preview_with_j_moves_the_view() {
        let dir = crate::testing::TempDir::new("preview-scroll");
        let path = dir.join("page.md");
        let text = (0..40)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        std::fs::write(&path, &text).unwrap();
        // the page is built while drawing, so one frame comes before the keys
        let mut session =
            crate::session::Session::new(editor_after(Buffer::open(&path).unwrap(), "<Tab>"));
        screen(session.editor(), 40, 12);
        session.press("20j");
        screen(session.editor(), 40, 12);
        let top = session.editor().view().preview.as_ref().unwrap().top.get();
        assert!(top > 0, "the view followed the cursor past the first lines");
    }

    #[test]
    fn an_image_file_tab_shows_the_image() {
        if !crate::graphics::enabled() {
            return;
        }
        let dir = crate::testing::TempDir::new("image-tab");
        let path = dir.join("a.png");
        std::fs::write(&path, crate::graphics::payload::png_bytes(80, 40)).unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "");
        screen(&editor, 40, 12);
        let placements = editor.image_placements();
        assert_eq!(placements.len(), 1);
        assert_eq!(placements[0].path, path);
        assert!(placements[0].width <= 40);
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_tab_shows_its_picture_only_when_it_is_asked_for() {
        if !crate::graphics::enabled() {
            return;
        }
        let dir = crate::testing::TempDir::new("svg-tab");
        let path = dir.join("a.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"/>"##,
        )
        .unwrap();
        // the markup is what an SVG tab shows until <Tab> asks for the picture
        let editor = editor_after(Buffer::open(&path).unwrap(), "");
        screen(&editor, 40, 12);
        assert!(editor.image_placements().is_empty());
        let editor = editor_after(Buffer::open(&path).unwrap(), "<Tab>");
        screen(&editor, 40, 12);
        let placements = editor.image_placements();
        assert_eq!(placements.len(), 1);
        assert_eq!(placements[0].path, path);
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_tab_fills_the_window_however_small_its_drawing_is() {
        if !crate::graphics::enabled() {
            return;
        }
        let dir = crate::testing::TempDir::new("svg-tab-fill");
        let path = dir.join("icon.svg");
        let icon = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>"#;
        std::fs::write(&path, icon).unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "<Tab>");
        screen(&editor, 80, 12);
        let placements = editor.image_placements();
        // 24 px would be 3×2 cells; the window's rows hold it, square, at 9×18 px a cell
        let text_rows = placements[0].height;
        assert!(text_rows >= 8, "{:?}", placements[0]);
        assert_eq!(placements[0].width, text_rows * 2);
        assert!(!placements[0].natural);
    }

    #[test]
    fn the_preview_opens_where_the_text_was() {
        let buffer = Buffer::open(std::path::Path::new("/nowhere/notes.md")).unwrap();
        let typed = "i# Title<CR><CR>para one<CR><CR>## Second<CR><CR>last<Esc>kk<Tab>";
        let editor = editor_after(buffer, typed);
        let rows = screen(&editor, 30, 14);
        let content = editor.window(editor.active_window());
        let preview = content.view.preview.as_ref().unwrap();
        // the text's cursor was on "## Second": so is the page's
        let cursor = preview.cursor.get();
        assert_eq!(cursor, Position::new(5, 0));
        assert_eq!(preview.lines.borrow()[cursor.line], "Second");
        assert!(rows.iter().any(|row| row.contains("Second")), "{rows:#?}");
        assert_eq!(
            page_line_of(&[0, 0, 2, 4, 4, 6], 5),
            3,
            "inside a block: its start"
        );
        assert_eq!(
            page_line_of(&[2, 2], 0),
            0,
            "before the first block: the top"
        );
    }

    #[test]
    fn a_markdown_tab_shows_its_page_with_a_cursor_and_a_selection() {
        let buffer = Buffer::open(std::path::Path::new("/nowhere/notes.md")).unwrap();
        let mut editor = editor_after(buffer, "i# Title<CR><CR>- item<Esc>gg<Tab>");
        let draw = |editor: &Editor| {
            let mut terminal = Terminal::new(TestBackend::new(40, 7)).unwrap();
            let mut layout = ScreenLayout::default();
            terminal
                .draw(|frame| layout = render(frame, &Screen::of(editor)))
                .unwrap();
            let screen = terminal.backend().buffer().clone();
            let cursor = terminal.get_cursor_position().unwrap();
            (screen, cursor, layout)
        };
        let (screen, cursor, layout) = draw(&editor);
        let row = |y: u16| crate::testing::screen_row(&screen, y);
        assert!(row(1).starts_with(" Title "), "{}", row(1));
        assert!(row(2).starts_with(" ═════"), "{}", row(2));
        assert!(row(4).starts_with(" • item"), "{}", row(4));
        assert_eq!((cursor.x, cursor.y), (1, 1), "the cursor on the page");

        // a click lands on the page; a selection is highlighted
        let window = editor.active_window();
        let MouseTarget::Text(_, at) = layout.target_at(&editor, 3, 4) else {
            panic!("a click on the page");
        };
        assert_eq!(at, crate::text::Position::new(3, 2));
        editor.click(at);
        editor.select_to(at, crate::text::Position::new(3, 5));
        let (screen, cursor, _) = draw(&editor);
        let selected: String = (0..40)
            .filter(|&x| screen[(x, 4)].bg == selection_style().bg.unwrap())
            .map(|x| screen[(x, 4)].symbol().to_string())
            .collect();
        assert_eq!(selected, "item");
        assert_eq!((cursor.x, cursor.y), (6, 4));
        assert_eq!(editor.active_window(), window);
    }

    #[test]
    fn a_yank_lights_up_what_it_copied_for_a_moment() {
        let mut editor = editor_after(Buffer::from_text("one two\nthree"), "yy");
        let lit = |editor: &Editor| -> Vec<String> {
            let mut terminal = Terminal::new(TestBackend::new(20, 5)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, &Screen::of(editor));
                })
                .unwrap();
            let screen = terminal.backend().buffer();
            (1..3)
                .map(|y| {
                    (0..20)
                        .filter(|&x| screen[(x, y)].bg == flash_style().bg.unwrap())
                        .map(|x| screen[(x, y)].symbol().to_string())
                        .collect()
                })
                .collect()
        };
        assert_eq!(
            lit(&editor),
            ["one two ", ""],
            "the whole line, as V shows it"
        );
        let now = std::time::Instant::now();
        assert!(!editor.expire_flash(now), "not yet");
        assert!(editor.expire_flash(now + std::time::Duration::from_millis(200)));
        assert_eq!(lit(&editor), ["", ""], "then it goes out");

        let editor = editor_after(Buffer::from_text("one two\nthree"), "yw");
        assert_eq!(lit(&editor), ["one ", ""], "only what was copied");
        let editor = editor_after(Buffer::from_text("one two\nthree"), "dd");
        assert_eq!(editor.flash(), None, "a delete doesn't light up");
    }

    #[test]
    fn an_empty_window_shows_the_main_keys_until_you_type() {
        let shows_hints = |editor: &Editor| {
            let rows = screen(editor, 100, 14);
            rows.iter().any(|row| row.contains("Search Everywhere"))
        };
        let empty = editor_after(Buffer::default(), "");
        let rows = screen(&empty, 100, 14);
        let hint = rows.iter().position(|row| row.contains("Git")).unwrap();
        assert!(rows[hint].contains("<Space>gg"), "{rows:#?}");
        assert!(
            rows[1].contains("Project") && rows[1].contains("Global"),
            "two columns of tips: {rows:#?}"
        );
        assert!(
            !rows.iter().any(|row| row.contains("<M-")),
            "no Alt keys: {rows:#?}"
        );
        assert!(
            rows[0].trim().is_empty(),
            "centred, not at the top: {rows:#?}"
        );
        assert!(
            shows_hints(&editor_after(Buffer::default(), ":")),
            "a command keeps them"
        );
        assert!(
            !shows_hints(&editor_after(Buffer::default(), "i")),
            "typing hides them"
        );
        assert!(!shows_hints(&editor_after(Buffer::default(), "ix<Esc>")));
        assert!(!shows_hints(&editor_after(Buffer::from_text("a"), "")));
    }

    #[test]
    fn images_hide_while_something_covers_the_windows() {
        let editor = editor_after(Buffer::from_text("a"), "");
        let keymap = crate::vim::default_keymap();
        let guide =
            crate::which_key::guide(&keymap, Mode::Normal, &crate::testing::keys(" g")).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| layout = render(frame, &Screen::of(&editor)))
            .unwrap();
        assert!(layout.shows_images());
        terminal
            .draw(|frame| {
                let screen = Screen {
                    which_key: Some(&guide),
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        assert!(
            !layout.shows_images(),
            "the guide is drawn over the windows"
        );
    }

    #[test]
    fn the_leaders_guide_sits_bottom_right_and_its_rows_are_clickable() {
        let editor = editor_after(Buffer::from_text("a"), "");
        let keymap = crate::vim::default_keymap();
        let guide =
            crate::which_key::guide(&keymap, Mode::Normal, &crate::testing::keys(" g")).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    which_key: Some(&guide),
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = crate::testing::screen_rows(buffer);
        let title = rows
            .iter()
            .position(|row| row.contains("<Space>g"))
            .unwrap();
        assert!(
            rows[title].trim_end().ends_with('╮'),
            "at the right: {rows:#?}"
        );
        assert!(
            rows[17].trim_end().ends_with('╯'),
            "above the status bar: {rows:#?}"
        );
        let git = rows
            .iter()
            .position(|row| row.contains("g → Git Panel"))
            .unwrap();
        assert!(
            rows.iter().any(|row| row.contains("h → +hunks")),
            "{rows:#?}"
        );
        let index = guide
            .items
            .iter()
            .position(|item| item.label == "Git Panel")
            .unwrap();
        assert_eq!(
            layout.target_at(&editor, 58, git as u16),
            MouseTarget::WhichKey(index)
        );
    }

    #[test]
    fn typed_keys_show_a_space_as_a_visible_mark() {
        let editor = editor_after(Buffer::from_text("a"), "");
        let pending = crate::testing::keys(" g");
        let mut terminal = Terminal::new(TestBackend::new(40, 4)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    pending: &pending,
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let status: String = crate::testing::screen_row(buffer, 2);
        assert!(status.contains("␣g"), "{status:?}");
    }

    #[test]
    fn an_empty_window_shows_no_tab() {
        let tab_bar = |editor: &Editor| screen(editor, 60, 12)[0].clone();
        let empty = editor_after(Buffer::default(), "");
        assert!(
            !tab_bar(&empty).contains("[No Name]"),
            "{}",
            tab_bar(&empty)
        );
        let typed = editor_after(Buffer::default(), "ix<Esc>");
        assert!(tab_bar(&typed).contains("[No Name]"), "{}", tab_bar(&typed));
    }

    /// Which cells of each text row (below the tab bar) are selected, as `#` and `.`.
    fn highlighted(editor: &Editor, width: u16, rows: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, rows + 3)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &Screen::of(editor));
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        (1..=rows)
            .map(|y| {
                (0..width)
                    .map(|x| {
                        if buffer[(x, y)].bg == selection_style().bg.unwrap() {
                            '#'
                        } else {
                            '.'
                        }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_char_selection_is_highlighted() {
        let editor = editor_after(
            Buffer::from_text(
                "abcd
ef",
            ),
            "lvlj",
        );
        // gutter is 3 cells ("1  "); the first line's break is selected too
        assert_eq!(highlighted(&editor, 9, 2), ["....####.", "...##...."]);
    }

    #[test]
    fn a_line_selection_covers_whole_lines() {
        let editor = editor_after(
            Buffer::from_text(
                "ab

cd",
            ),
            "Vj",
        );
        assert_eq!(
            highlighted(&editor, 7, 3),
            ["...###.", "...#...", "......."]
        );
    }

    #[test]
    fn line_numbers_count_from_the_cursor_line_until_toggled() {
        let text = "a\nb\nc\nd";
        let rows = screen(&editor_after(Buffer::from_text(text), "jj"), 20, 7);
        let numbers: Vec<&str> = rows[1..5].iter().map(|row| row[..3].trim()).collect();
        assert_eq!(numbers, ["2", "1", "3", "1"]);
        let editor = editor_after(Buffer::from_text(text), "jj uL");
        let rows = screen(&editor, 20, 7);
        let numbers: Vec<&str> = rows[1..5].iter().map(|row| row[..3].trim()).collect();
        assert_eq!(numbers, ["1", "2", "3", "4"]);
        assert_eq!(editor.status(), Some("Line numbers"));
    }

    #[test]
    fn jump_labels_cover_the_char_after_each_match_over_dimmed_text() {
        let editor = editor_after(Buffer::from_text("foo fox\nfoo"), "sfo");
        let rows = screen(&editor, 20, 6);
        // labels a and s over the chars after "fo"; the cursor's own match gets none
        assert!(rows[1].ends_with("foo foa          "), "{rows:#?}");
        assert!(rows[2].ends_with("fos              "), "{rows:#?}");
        let (label, matched) = (jump_label_style().bg, jump_match_style().bg);
        assert_eq!(
            backgrounds(&Screen::of(&editor), 12, 0),
            [None, None, None, None, matched, matched, label, None, None]
        );
    }

    #[test]
    fn a_closed_fold_is_one_row_saying_how_many_lines_it_hides() {
        // without a grammar, the indented lines fold under the line before them
        let editor = editor_after(Buffer::from_text("a\n  b\n  c\nd\ne"), "zcj");
        let rows = screen(&editor, 30, 6);
        assert!(rows[1].starts_with("1  a ··· 3 lines"), "{rows:#?}");
        // relative numbers count the fold as one row
        assert!(rows[2].starts_with("4  d"), "{rows:#?}");
        assert!(rows[3].starts_with("1  e"), "{rows:#?}");
        let layout = layout_of(&editor, None, 30, 6);
        assert_eq!(
            layout.target_at(&editor, 3, 3),
            MouseTarget::Text(1, Position::new(4, 0))
        );
        // the cursor is drawn on the fold's row when it is inside
        let editor = editor_after(Buffer::from_text("a\n  b\n  c\nd\ne"), "jjzc");
        let mut terminal = Terminal::new(TestBackend::new(30, 6)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &Screen::of(&editor));
            })
            .unwrap();
        let cursor = terminal.get_cursor_position().unwrap();
        assert_eq!((cursor.x, cursor.y), (3, 1));
    }

    #[test]
    fn scrolling_counts_a_closed_fold_as_one_row() {
        // 40 indented lines under the first; 10 more after them
        let mut lines = vec!["top".to_string()];
        lines.extend((0..40).map(|n| format!("  {n}")));
        lines.extend((0..10).map(|n| format!("end {n}")));
        let text = lines.join("\n");
        // G: the last line is the 12th row, so the view needn't move
        let editor = editor_after(Buffer::from_text(&text), "zcG");
        let rows = screen(&editor, 30, 16);
        assert!(rows[1].contains("top ··· 41 lines"), "{rows:#?}");
        assert!(rows[11].contains("end 9"), "{rows:#?}");
        // Ctrl+D goes half the test's 21-row window down: 10 rows, the fold being one
        let editor = editor_after(Buffer::from_text(&text), "zc<C-d>");
        assert_eq!(editor.cursor().pos.line, 41 + 9);
    }

    #[test]
    fn whitespace_shows_as_faint_dots_and_arrows_once_toggled() {
        let text = "a b\n\tc";
        let plain = screen(&editor_after(Buffer::from_text(text), ""), 20, 6);
        assert!(
            plain[1].contains("a b") && !plain[1].contains('·'),
            "{plain:#?}"
        );
        let editor = editor_after(Buffer::from_text(text), " uW");
        assert!(editor.shows_whitespace());
        let rows = screen(&editor, 20, 6);
        assert!(rows[1].contains("a·b"), "{rows:#?}");
        let tab = format!("→{}c", " ".repeat(TAB_STOP - 1));
        assert!(rows[2].contains(&tab), "{rows:#?}");
        // the text itself is untouched, and the same keys hide them again
        assert_eq!(editor.buffer().text(), text);
        let editor = editor_after(Buffer::from_text(text), " uW uW");
        assert!(!screen(&editor, 20, 6)[1].contains('·'));
        assert_eq!(editor.status(), Some("Whitespace hidden"));
    }

    #[test]
    fn a_block_selection_covers_the_same_columns_on_each_line() {
        let editor = editor_after(Buffer::from_text("abcd\nx\nabcd"), "l<C-v>jjl");
        assert_eq!(
            highlighted(&editor, 8, 3),
            ["....##..", "........", "....##.."]
        );
    }

    #[test]
    fn code_is_drawn_in_its_syntax_colours() {
        let path = std::env::temp_dir().join(format!("yked-colours-{}.rs", std::process::id()));
        std::fs::write(&path, "fn main() {}\n").unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "");
        std::fs::remove_file(&path).unwrap();

        let mut terminal = Terminal::new(TestBackend::new(30, 4)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &Screen::of(&editor));
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        // below the tab bar; the gutter takes 3 cells, so `fn` starts at x = 3
        assert_eq!(screen[(3, 1)].fg, theme::style_for("keyword").fg.unwrap());
        assert_eq!(screen[(6, 1)].fg, theme::style_for("function").fg.unwrap());
        let status: String = crate::testing::screen_row(screen, 2);
        assert!(status.contains("Rust"), "{status}");
    }

    #[test]
    fn selection_shows_over_syntax_colours() {
        let path = std::env::temp_dir().join(format!("yked-select-{}.rs", std::process::id()));
        std::fs::write(&path, "fn main() {}\n").unwrap();
        let editor = editor_after(Buffer::open(&path).unwrap(), "vl");
        std::fs::remove_file(&path).unwrap();

        let mut terminal = Terminal::new(TestBackend::new(30, 4)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, &Screen::of(&editor));
            })
            .unwrap();
        let cell = &terminal.backend().buffer()[(3, 1)];
        assert_eq!(cell.bg, selection_style().bg.unwrap());
        assert_eq!(cell.fg, theme::style_for("keyword").fg.unwrap());
    }

    #[test]
    fn git_colours_file_names_and_the_status_bar_shows_the_branch() {
        let root = crate::testing::TempDir::new("ui-git");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "").unwrap();
        std::fs::write(root.join("notes.txt"), "").unwrap();
        let tree = crate::project::ProjectTree::open(&root).unwrap();
        let status = GitStatus::parse(
            &root,
            b"# branch.head feature\0# branch.ab +1 -3\0\
              1 .M N... 100644 100644 100644 aa bb src/main.rs\0? notes.txt\0",
        );
        let editor = editor_after(Buffer::open(&root.join("notes.txt")).unwrap(), "");
        let mut terminal = Terminal::new(TestBackend::new(70, 6)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    project: Some(ProjectPanel {
                        tree: &tree,
                        has_focus: false,
                    }),
                    git: Some(&status),
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        let colour_of = |y: u16, text: &str| {
            let x = row(y).find(text).expect(text);
            let x = row(y)[..x].chars().count() as u16;
            screen[(x, y)].fg
        };

        // the folder holding a change is modified too
        assert_eq!(colour_of(1, "src"), theme::git_color(FileStatus::Modified));
        assert_eq!(
            colour_of(2, "notes.txt"),
            theme::git_color(FileStatus::Untracked)
        );
        assert_eq!(
            colour_of(0, "notes.txt"),
            theme::git_color(FileStatus::Untracked)
        );
        let status_bar = row(4);
        let branch = status_bar
            .find(&format!("{BRANCH_ICON} feature ↓3 ↑1"))
            .expect("branch");
        assert!(status_bar.find("NORMAL").unwrap() < branch, "{status_bar}");
        // the file's path comes after the branch
        assert!(status_bar[branch..].contains("↑1  /"), "{status_bar}");
    }

    #[test]
    fn gutter_marks_added_modified_and_deleted_lines() {
        let hunks = [
            Hunk {
                lines: 0..0,
                kind: HunkKind::Deleted,
            },
            Hunk {
                lines: 1..3,
                kind: HunkKind::Added,
            },
            Hunk {
                lines: 3..4,
                kind: HunkKind::Modified,
            },
            Hunk {
                lines: 6..6,
                kind: HunkKind::Deleted,
            },
        ];
        let marks: Vec<String> = (0..7)
            .map(|line| change_marker(&hunks, line).content.to_string())
            .collect();
        assert_eq!(marks, ["▔", "▎", "▎", "▎", " ", "▁", " "]);
        let colour = |line| change_marker(&hunks, line).style.fg;
        assert_eq!(colour(1), Some(theme::git_color(FileStatus::Added)));
        assert_eq!(colour(3), Some(theme::git_color(FileStatus::Modified)));
        assert_eq!(colour(5), Some(theme::git_color(FileStatus::Deleted)));
    }

    #[test]
    fn the_commit_message_shows_its_mode_and_selection() {
        let mut panel = crate::commit::CommitPanel::default();
        panel.message_box_mut().set_text("Fix the parser");
        panel.edit_message(true);
        let mut main = editor_after(Buffer::from_text("x"), "");
        for key in crate::testing::keys("<Esc>bve") {
            assert!(panel.message_box_mut().key(key, &mut main));
        }
        let mut terminal = Terminal::new(TestBackend::new(100, 16)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    commit: Some(CommitView {
                        panel: &panel,
                        has_focus: true,
                    }),
                    mode: Mode::CommitMessage,
                    ..Screen::of(&main)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let rows: Vec<String> = crate::testing::screen_rows(screen);
        let line = rows
            .iter()
            .position(|row| row.contains("Fix the parser"))
            .unwrap();
        assert!(rows.iter().any(|row| row.contains("VISUAL")), "{rows:#?}");
        let byte = rows[line].find("parser").unwrap();
        let x = rows[line][..byte].chars().count() as u16;
        let selected: String = (x..x + 7)
            .filter(|&col| screen[(col, line as u16)].bg == selection_style().bg.unwrap())
            .map(|col| screen[(col, line as u16)].symbol())
            .collect();
        assert_eq!(selected, "parser");
    }

    #[test]
    fn the_commit_window_shows_groups_ticks_message_and_buttons() {
        let dir = crate::testing::git_repository("ui-commit", &[("a.txt", "a\n")]);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("a.txt"), "a2\n").unwrap();
        std::fs::write(dir.join("src/new.rs"), "\n").unwrap();
        let mut panel = crate::commit::CommitPanel::default();
        panel.update(&dir, &crate::git::status(&dir).unwrap());
        panel.refresh_preview(&dir, false);
        panel.message_box_mut().set_text("Fix");
        let editor = editor_after(Buffer::from_text("x"), "");
        let mut terminal = Terminal::new(TestBackend::new(100, 16)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    commit: Some(CommitView {
                        panel: &panel,
                        has_focus: true,
                    }),
                    mode: Mode::CommitFiles,
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        let rows: Vec<String> = (0..16).map(row).collect();
        let at = |text: &str| rows.iter().position(|row| row.contains(text));

        // a dialog over the editor, with the title in its border
        assert!(rows[0].contains("╭ Commit "), "{rows:#?}");
        assert!(rows[1].contains("│ ▾ Changes 1 file"), "{rows:#?}");
        assert!(rows[at("[x]").unwrap()].contains("a.txt"), "{rows:#?}");
        assert!(at("▾ Unversioned Files").unwrap() < at("new.rs").unwrap());
        assert!(rows[at("new.rs").unwrap()].contains("[ ]"), "{rows:#?}");
        // the file under its folder's title, which ticks the folder (nothing of it is in
        // yet) and says how many files it holds
        assert!(rows[at("src/").unwrap()].contains("[ ] src/"), "{rows:#?}");
        assert!(
            rows[at("src/").unwrap()].contains("src/ 1 file"),
            "{rows:#?}"
        );
        assert!(at("src/").unwrap() < at("new.rs").unwrap());
        assert!(at(" Fix").is_some(), "{rows:#?}");
        let buttons = at("Amend").unwrap();
        assert!(rows[buttons].contains("[ ] Amend") && rows[buttons].contains("Commit"));
        assert!(rows[buttons].contains("& Push"), "{rows:#?}");
        assert!(rows[buttons + 1].contains("╰"), "{rows:#?}");

        // the mouse: a file's name selects it, its [x] ticks it; a folder title's [x] ticks
        // the folder as <Space> does, its name selects; a group title is none of these
        let target = |row: &str, column_of: &str| {
            let y = at(row).unwrap();
            let x = rows[y].find(column_of).unwrap();
            let x = rows[y][..x].chars().count() as u16;
            layout.target_at(&editor, x, y as u16)
        };
        let file = |row, on_tick| MouseTarget::CommitFile { row, on_tick };
        assert_eq!(target("│   [x]", "a.txt"), file(0, false));
        assert_eq!(target("│   [x]", "[x]"), file(0, true));
        assert_eq!(target("src/", "[ ]"), file(1, true));
        assert_eq!(target("src/", "src/"), file(1, false));
        assert_eq!(target("new.rs", "[ ]"), file(2, true));
        assert_eq!(target("new.rs", "new.rs"), file(2, false));
        let y = at("new.rs").unwrap();
        let tick = rows[y].find("[ ]").unwrap() as u16;
        assert_eq!(
            layout.target_at(&editor, tick - 3, y as u16),
            file(2, false),
            "a click on a nested file's indent selects, it does not tick"
        );
        assert!(matches!(
            target("▾ Changes", "Changes"),
            MouseTarget::PopupRow(_)
        ));
        assert_eq!(layout.target_at(&editor, 0, 15), MouseTarget::Nothing);
        // the diff's tick column: a click there is on that diff line
        let removed = at(" 1   - a").unwrap();
        let x = rows[removed].find(" 1   - a").unwrap();
        let x = rows[removed][..x].chars().count() as u16 - 4;
        assert_eq!(
            layout.target_at(&editor, x, removed as u16),
            MouseTarget::CommitDiffLine(0)
        );

        // the selected file's diff on the right: a.txt's line 1 went from a to a2
        assert!(rows[1].contains("│ a.txt  +1 -1"), "{rows:#?}");
        let removed = at("- a").unwrap();
        assert!(rows[removed].contains(" 1   - a"), "{rows:#?}");
        assert!(rows[removed + 1].contains("   1 + a2"), "{rows:#?}");
        let x = rows[removed + 1].find("+ a2").unwrap();
        let x = rows[removed + 1][..x].chars().count() as u16;
        assert_eq!(
            screen[(x, removed as u16 + 1)].bg,
            Color::Rgb(0x29, 0x44, 0x36)
        );
    }

    #[test]
    fn the_project_tree_is_drawn_left_of_the_editor() {
        let root = crate::testing::TempDir::new("ui-tree");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("README.md"), "").unwrap();
        let tree = crate::project::ProjectTree::open(&root).unwrap();
        let editor = editor_after(Buffer::from_text("hello"), "");
        let panel = ProjectPanel {
            tree: &tree,
            has_focus: true,
        };
        let mut terminal = Terminal::new(TestBackend::new(60, 6)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    project: Some(panel),
                    mode: Mode::ProjectTree,
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        let folder = root.file_name().unwrap().to_string_lossy();

        assert!(
            row(0).starts_with(&format!(" Project: {folder}")),
            "{}",
            row(0)
        );
        let folder_icon = icons::for_folder(false).0;
        let file_icon = icons::for_file("README.md").0;
        assert!(
            row(1).starts_with(&format!(" ▸ {folder_icon} src ")),
            "{}",
            row(1)
        );
        assert!(
            row(2).starts_with(&format!("   {file_icon} README.md ")),
            "{}",
            row(2)
        );
        assert_eq!(screen[(1, 1)].bg, selection_style().bg.unwrap());
        // the editor starts after the tree and its separator
        assert_eq!(screen[(31, 1)].symbol(), "│");
        let editor_part: String = row(1).chars().skip(32).collect();
        assert!(editor_part.contains("hello"), "{}", row(1));
        assert!(row(4).contains("PROJECT"), "{}", row(4));
    }

    fn layout_of(
        editor: &Editor,
        project: Option<ProjectPanel>,
        width: u16,
        height: u16,
    ) -> ScreenLayout {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    project,
                    ..Screen::of(editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        layout
    }

    #[test]
    fn mouse_positions_map_to_text_with_tabs_and_wide_chars() {
        // line 1 is "a\tb日c": a, a tab to column 2, b, 日 two columns wide, c
        let editor = editor_after(Buffer::from_text("x\na\tb日c"), "");
        let layout = layout_of(&editor, None, 30, 6);
        // the text starts after the 3-column gutter, one row below the tab bar
        let at = |x, y| layout.target_at(&editor, x, y);
        assert_eq!(at(3, 2), MouseTarget::Text(1, Position::new(1, 0)));
        assert_eq!(at(4, 2), MouseTarget::Text(1, Position::new(1, 1)));
        assert_eq!(at(5, 2), MouseTarget::Text(1, Position::new(1, 2)));
        assert_eq!(at(6, 2), MouseTarget::Text(1, Position::new(1, 3)));
        assert_eq!(at(7, 2), MouseTarget::Text(1, Position::new(1, 3)));
        assert_eq!(at(8, 2), MouseTarget::Text(1, Position::new(1, 4)));
        assert_eq!(at(20, 2), MouseTarget::Text(1, Position::new(1, 5)));
        // the gutter means the start of the line; rows below the text mean its last line
        assert_eq!(at(0, 1), MouseTarget::Text(1, Position::new(0, 0)));
        assert_eq!(at(3, 3), MouseTarget::Text(1, Position::new(1, 0)));
        assert_eq!(at(3, 5), MouseTarget::Nothing);
        // a drag that leaves the text keeps to its nearest edge
        assert_eq!(layout.text_position(&editor, 1, 3, 0), Position::new(0, 0));
    }

    #[test]
    fn mouse_positions_follow_horizontal_scroll() {
        let long = "0123456789".repeat(5);
        let editor = editor_after(Buffer::from_text(&long), "45l");
        let layout = layout_of(&editor, None, 20, 4);
        let left = editor.view().viewport.get().left;
        assert!(left > 0);
        assert_eq!(
            layout.target_at(&editor, 3, 1),
            MouseTarget::Text(1, Position::new(0, left))
        );
    }

    #[test]
    fn annotations_are_coloured_by_age_and_clickable() {
        let commit = |hash: char, line: usize, time: u32| {
            let hash = hash.to_string().repeat(40);
            format!(
                "{hash} {line} {line} 1\nauthor ann\nauthor-time {time}\n\
                 author-tz +0000\nsummary s\n\tx\n"
            )
        };
        let output = [commit('a', 1, 1000), commit('b', 2, 2000)].concat();
        let blame = crate::git::blame::from_porcelain(&output);
        let old = annotation(Some(&blame), 0, ANNOTATION_WIDTH);
        let new = annotation(Some(&blame), 1, ANNOTATION_WIDTH);
        assert_eq!(old.style.fg, Some(annotation_ages()[4]), "the oldest: grey");
        assert_eq!(
            new.style.fg,
            Some(annotation_ages()[0]),
            "the newest: bright"
        );
        assert!(old.content.starts_with("1970-01-01 ann"));

        let path = std::path::Path::new("/nowhere/a.txt");
        let editor = editor_after(Buffer::open(path).unwrap(), "ix<CR>x<Esc>");
        let annotations = HashMap::from([(path.to_path_buf(), blame)]);
        let mut terminal = Terminal::new(TestBackend::new(60, 6)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    annotations: Some(&annotations),
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let window = editor.active_window();
        // the annotation column comes first, then the line numbers and the text
        assert_eq!(
            layout.target_at(&editor, 3, 2),
            MouseTarget::Annotation(window, 1)
        );
        assert!(matches!(
            layout.target_at(&editor, 30, 1),
            MouseTarget::Text(..)
        ));
    }

    #[test]
    fn mouse_positions_map_to_tabs_and_tree_rows() {
        let root = crate::testing::TempDir::new("ui-mouse");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("a.txt"), "").unwrap();
        std::fs::write(root.join("b.txt"), "").unwrap();
        let tree = crate::project::ProjectTree::open(&root).unwrap();
        let keys = format!(":e {}<CR>", root.join("b.txt").display());
        let editor = editor_after(Buffer::open(&root.join("a.txt")).unwrap(), &keys);
        let panel = ProjectPanel {
            tree: &tree,
            has_focus: false,
        };
        let layout = layout_of(&editor, Some(panel), 70, 8);
        let at = |x, y| layout.target_at(&editor, x, y);
        // tree rows start below its header; the editor's tabs start after the tree
        assert_eq!(at(2, 1), MouseTarget::TreeRow(0));
        assert_eq!(at(2, 3), MouseTarget::TreeRow(2));
        assert_eq!(at(33, 0), MouseTarget::Tab(1, 0));
        assert_eq!(at(42, 0), MouseTarget::Tab(1, 1));
        assert_eq!(at(69, 0), MouseTarget::Nothing);
        assert!(matches!(at(36, 1), MouseTarget::Text(1, _)));
        assert_eq!(at(31, 4), MouseTarget::TreeEdge(31), "the tree's edge");

        // a wider tree moves its edge, but the editor keeps some room
        let mut tree = tree;
        tree.set_width(60);
        let panel = ProjectPanel {
            tree: &tree,
            has_focus: false,
        };
        let layout = layout_of(&editor, Some(panel), 70, 8);
        assert_eq!(layout.target_at(&editor, 49, 4), MouseTarget::TreeEdge(49));
    }

    #[test]
    fn search_everywhere_draws_over_everything() {
        let root = crate::testing::TempDir::new("ui-search");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "").unwrap();
        std::fs::write(root.join("notes.txt"), "").unwrap();
        let mut search = FileSearch::open(&root, FileFilter::default());
        for c in "main".chars() {
            search.type_char(c);
        }
        let editor = editor_after(Buffer::from_text("text underneath"), "");
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let popup = Popup::Everywhere(Box::new(crate::popup::Everywhere {
                    tab: crate::popup::EverywhereTab::Files,
                    files: search,
                    text: crate::find_in_files::FindInFiles::open(
                        &root,
                        None,
                        FileFilter::default(),
                    ),
                    title: None,
                }));
                let screen = Screen {
                    popup: Some(&popup),
                    mode: Mode::Popup,
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row = |y: u16| crate::testing::screen_row(screen, y);
        let text: Vec<String> = (0..24).map(row).collect();
        let at = |needle: &str| text.iter().position(|line| line.contains(needle));

        let header = at(" Files ").unwrap_or_else(|| panic!("{text:#?}"));
        assert!(text[header + 1].contains(" main"), "{}", text[header + 1]);
        assert!(text[header + 1].contains("2 files"), "{}", text[header + 1]);
        let result = at("main.rs  src").expect("result row");
        assert_eq!(result, header + 3);
        assert!(text.iter().all(|line| !line.contains("2 lines")));
        assert_eq!(
            layout.target_at(&editor, 20, result as u16),
            MouseTarget::PopupRow(0)
        );
        assert_eq!(layout.target_at(&editor, 1, 1), MouseTarget::Nothing);
        assert!(row(22).contains("SEARCH"), "{}", row(22));
    }

    /// The background of each cell of text row `row` (below the tab bar), from column 3 on;
    /// None where it is the editor's own.
    fn backgrounds(screen: &Screen, width: u16, row: u16) -> Vec<Option<Color>> {
        let mut terminal = Terminal::new(TestBackend::new(width, row + 4)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, screen);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let plain = theme::active().editor_background;
        (3..width)
            .map(|x| {
                let bg = buffer[(x, row + 1)].bg;
                (bg != plain).then_some(bg)
            })
            .collect()
    }

    #[test]
    fn search_matches_are_highlighted_and_the_current_one_stands_out() {
        let editor = editor_after(Buffer::from_text("ab xab ab"), "/ab<CR>");
        let found = backgrounds(&Screen::of(&editor), 12, 0);
        let (dim, bright) = (search_match_style().bg, current_match_style().bg);
        assert_eq!(
            found,
            [dim, dim, None, None, bright, bright, None, dim, dim]
        );

        let cleared = editor_after(Buffer::from_text("ab xab ab"), "/ab<CR><Esc>");
        assert!(
            backgrounds(&Screen::of(&cleared), 12, 0)
                .iter()
                .all(Option::is_none)
        );
    }

    #[test]
    fn matches_show_while_the_pattern_is_typed() {
        let editor = editor_after(Buffer::from_text("ab xab"), "");
        let screen = Screen {
            search_prompt: Some(('/', "ab")),
            ..Screen::of(&editor)
        };
        let (dim, bright) = (search_match_style().bg, current_match_style().bg);
        assert_eq!(
            backgrounds(&screen, 9, 0),
            [dim, dim, None, None, bright, bright]
        );
        let rows = {
            let mut terminal = Terminal::new(TestBackend::new(20, 5)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, &screen);
                })
                .unwrap();
            let buffer = terminal.backend().buffer().clone();
            (0..5)
                .map(|y| (0..20).map(|x| buffer[(x, y)].symbol()).collect::<String>())
                .collect::<Vec<_>>()
        };
        assert!(rows[4].starts_with("/ab "), "{rows:#?}");
    }

    #[test]
    fn find_in_files_shows_results_and_a_preview() {
        let root = crate::testing::TempDir::new("ui-find");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("src/lib.rs"),
            "fn first() {}\n\n    let total = sum(1);\n",
        )
        .unwrap();
        let mut find = crate::find_in_files::FindInFiles::open(&root, None, FileFilter::default());
        for c in "sum".chars() {
            find.type_char(c);
        }
        find.wait();
        let popup = Popup::Text(Box::new(find));
        let editor = editor_after(Buffer::from_text("under"), "");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut layout = ScreenLayout::default();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    popup: Some(&popup),
                    mode: Mode::Popup,
                    ..Screen::of(&editor)
                };
                layout = render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let text: Vec<String> = crate::testing::screen_rows(screen);
        let at = |needle: &str| text.iter().position(|line| line.contains(needle));

        let title = at("Find in Files").expect("title");
        assert!(text[title + 1].contains("Cc"), "{}", text[title + 1]);
        assert!(
            text[title + 2].contains("1 match in 1 file"),
            "{}",
            text[title + 2]
        );
        let result = title + 4;
        assert!(
            text[result].contains("let total = sum(1);"),
            "{}",
            text[result]
        );
        assert!(text[result].contains("lib.rs 3"), "{}", text[result]);
        assert!(at("─ src/lib.rs ").is_some(), "{text:#?}");
        let preview = at("3  ").filter(|&row| row > result).expect("preview line");
        assert!(
            text[preview].contains("let total = sum(1);"),
            "{}",
            text[preview]
        );
        // the selected row is blue, and its match stays marked on top
        let column = |needle: &str| {
            let byte = text[result].find(needle).unwrap();
            text[result][..byte].chars().count() as u16
        };
        let row = result as u16;
        assert_eq!(
            screen[(column("let"), row)].bg,
            selection_style().bg.unwrap()
        );
        assert_eq!(
            screen[(column("sum"), row)].bg,
            search_match_style().bg.unwrap()
        );
        assert_eq!(
            layout.target_at(&editor, column("let"), row),
            MouseTarget::PopupRow(0)
        );
    }

    fn popup_screen(popup: &Popup, width: u16, height: u16) -> Vec<String> {
        let editor = editor_after(Buffer::from_text(""), "");
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    popup: Some(popup),
                    mode: Mode::Popup,
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        crate::testing::screen_rows(screen)
    }

    #[test]
    fn the_find_popups_show_tips_until_there_is_something_to_list() {
        use crate::find_in_files::FindInFiles;
        let root = crate::testing::TempDir::new("ui-tips");
        let has = |rows: &[String], text: &str| rows.iter().any(|row| row.contains(text));

        let mut popup = Popup::Text(Box::new(FindInFiles::open(
            &root,
            None,
            FileFilter::default(),
        )));
        let rows = popup_screen(&popup, 120, 40);
        assert!(has(&rows, "Tips"), "{rows:#?}");
        let regex_row = rows.iter().find(|row| row.contains("Ctrl+G")).unwrap();
        assert!(regex_row.contains(".*  off"), "{regex_row}");
        assert!(has(&rows, r"fn \w+"), "{rows:#?}");
        assert!(!has(&rows, "Replacing"), "only in Replace in Files");

        // the state follows the toggle; a bad pattern keeps the tips
        let Popup::Text(find) = &mut popup else {
            unreachable!()
        };
        find.toggle(|options| options.regex = true);
        find.type_char('(');
        let rows = popup_screen(&popup, 120, 40);
        let regex_row = rows.iter().find(|row| row.contains("Ctrl+G")).unwrap();
        assert!(regex_row.contains(".*  on"), "{regex_row}");

        // a good query lists results instead
        let Popup::Text(find) = &mut popup else {
            unreachable!()
        };
        find.backspace();
        find.type_char('x');
        let rows = popup_screen(&popup, 120, 40);
        assert!(!has(&rows, "Tips"), "{rows:#?}");

        let replace = FindInFiles::open_replace(&root, None, FileFilter::default());
        let rows = popup_screen(&Popup::Text(Box::new(replace)), 120, 40);
        assert!(has(&rows, "Replacing"), "{rows:#?}");
        assert!(has(&rows, "${1}x"), "{rows:#?}");

        // Search Everywhere's Text tab too
        let mut everywhere = crate::popup::Everywhere::new(&root, FileFilter::default());
        everywhere.tab = crate::popup::EverywhereTab::Text;
        let rows = popup_screen(&Popup::Everywhere(Box::new(everywhere)), 120, 40);
        assert!(has(&rows, "Ctrl+T"), "{rows:#?}");
    }

    #[test]
    fn replace_in_files_shows_the_replacement_and_scope() {
        let root = crate::testing::TempDir::new("ui-replace");
        std::fs::create_dir_all(root.join("src")).unwrap();
        let mut find = crate::find_in_files::FindInFiles::open_replace(
            &root,
            Some(root.join("src")),
            FileFilter::default(),
        );
        find.type_char('x');
        find.next_field();
        find.type_char('y');
        find.toggle_directory();
        let popup = Popup::Text(Box::new(find));
        let editor = editor_after(Buffer::from_text(""), "");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    popup: Some(&popup),
                    mode: Mode::Popup,
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let text: Vec<String> = crate::testing::screen_rows(screen);
        let title = text
            .iter()
            .position(|line| line.contains("Replace in Files"))
            .expect("title");
        assert!(
            text[title + 1].contains("In Project"),
            "{}",
            text[title + 1]
        );
        assert!(
            text[title + 1].contains("Directory: src"),
            "{}",
            text[title + 1]
        );
        assert!(text[title + 3].contains("↳ y"), "{}", text[title + 3]);
        assert!(
            text[title + 3].contains("Ctrl+A replace all"),
            "{}",
            text[title + 3]
        );
    }

    #[test]
    fn the_help_lists_sections_keys_and_descriptions() {
        let popup = Popup::Help(crate::help::Help::open_at("Split windows"));
        let editor = editor_after(Buffer::from_text(""), "");
        let mut terminal = Terminal::new(TestBackend::new(110, 40)).unwrap();
        terminal
            .draw(|frame| {
                let screen = Screen {
                    popup: Some(&popup),
                    mode: Mode::Popup,
                    ..Screen::of(&editor)
                };
                render(frame, &screen);
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let text: Vec<String> = crate::testing::screen_rows(screen);
        let shown = text.join("\n");
        let at = |needle: &str| text.iter().position(|line| line.contains(needle));
        assert!(at("Help: keys and commands").is_some(), "{shown}");
        // the list on the left marks the section shown, the keys on the right start with it
        assert!(at("▸ Split windows").is_some(), "{shown}");
        let title = at("│ Split windows").expect(&shown);
        assert!(text[title].contains("NORMAL"), "{shown}");
        assert!(at("  Start here").is_some(), "{shown}");
        // a long entry goes on in its own columns, inside the popup
        let row = at("Ctrl+W +  Ctrl+W -").expect(&shown);
        assert!(
            text[row].contains("make the window a line taller"),
            "{shown}"
        );
        assert!(text[row + 1].contains("count: that many)"), "{shown}");
        let row = at("Ctrl+<Up>  Ctrl+<Down>").expect(&shown);
        assert!(text[row + 1].contains("Ctrl+<Right>"), "{shown}");
        assert!(at("keys").is_some(), "{shown}");
    }

    #[test]
    fn the_command_line_shows_what_is_typed() {
        let editor = editor_after(Buffer::from_text("a"), ":wq");
        let rows = screen(&editor, 30, 5);
        assert!(rows[4].starts_with(":wq "), "{rows:#?}");
        assert!(rows[3].contains("COMMAND"), "{rows:#?}");
    }

    #[test]
    fn tab_on_the_command_line_lists_the_matches_over_the_status_bar() {
        let editor = editor_after(Buffer::from_text("a"), ":q<Tab><Tab>");
        let rows = screen(&editor, 30, 5);
        assert_eq!(rows[3].trim_end(), " qall  quit", "{rows:#?}");
        assert!(rows[4].starts_with(":quit "), "{rows:#?}");
        // a long list starts late enough to show the one chosen
        let keys = format!(":{}", "<Tab>".repeat(5));
        let editor = editor_after(Buffer::from_text("a"), &keys);
        let rows = screen(&editor, 20, 5);
        assert!(rows[3].contains(" copy "), "{rows:#?}");
        assert!(rows[4].starts_with(":copy "), "{rows:#?}");
    }

    #[test]
    fn tabs_show_every_open_file_and_unsaved_changes() {
        let dir = crate::testing::TempDir::new("tabs");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["one.txt", "two.txt", "sub/one.txt"] {
            std::fs::write(dir.join(name), "x\n").unwrap();
        }
        let keys = format!(
            ":e {}<CR>x:e {}<CR>",
            dir.join("two.txt").display(),
            dir.join("sub/one.txt").display()
        );
        let editor = editor_after(Buffer::open(&dir.join("one.txt")).unwrap(), &keys);

        let tabs = &screen(&editor, 80, 4)[0];
        let icon = icons::for_file("one.txt").0;
        let folder = dir.file_name().unwrap().to_string_lossy();
        assert!(
            tabs.starts_with(&format!(" {icon} one.txt ({folder})  {icon} two.txt ● ")),
            "{tabs}"
        );
        assert!(tabs.contains(&format!(" {icon} one.txt (sub) ")), "{tabs}");
    }

    #[test]
    fn split_windows_are_drawn_side_by_side_with_a_divider() {
        let editor = editor_after(Buffer::from_text("ab\ncd"), "<C-w>vjx");
        let rows = screen(&editor, 21, 6);
        // numbers count from each window's own cursor: line 1 on the left, line 2 on the right
        assert_eq!(rows[1], "1  ab     │1  ab     ");
        assert_eq!(rows[2], "1  d      │2  d      ");

        let layout = layout_of(&editor, None, 21, 6);
        let [left, right] = editor.layout().windows()[..] else {
            panic!("two windows")
        };
        let at = |x, y| layout.target_at(&editor, x, y);
        assert_eq!(at(3, 1), MouseTarget::Text(left, Position::new(0, 0)));
        assert_eq!(at(14, 2), MouseTarget::Text(right, Position::new(1, 0)));
        assert!(matches!(at(12, 0), MouseTarget::Tab(window, 0) if window == right));
        // the divider moves the right window's left edge; a window below moves by its tab bar
        let edge = |window, vertical, at| MouseTarget::WindowEdge {
            window,
            vertical,
            at,
        };
        assert_eq!(at(10, 1), edge(right, true, 10));
        let editor = editor_after(Buffer::from_text("ab\ncd"), "<C-w>s");
        let layout = layout_of(&editor, None, 21, 8);
        let [_, below] = editor.layout().windows()[..] else {
            panic!("two windows")
        };
        assert_eq!(layout.target_at(&editor, 20, 3), edge(below, false, 3));
    }

    #[test]
    fn tabs_expand_to_the_next_stop() {
        let line = Rope::from_str("a\tb\tc");
        assert_eq!(screen_width(line.slice(..), 2), 2);
        assert_eq!(shown(line.slice(..), 0, 80), "a b c");
    }

    #[test]
    fn wide_chars_take_two_columns() {
        let line = Rope::from_str("日本x");
        assert_eq!(screen_width(line.slice(..), 2), 4);
        assert_eq!(shown(line.slice(..), 2, 3), "本x");
    }

    #[test]
    fn horizontal_scroll_drops_chars_cut_at_the_edges() {
        let line = Rope::from_str("日本語");
        assert_eq!(shown(line.slice(..), 1, 3), "本");
    }

    #[test]
    fn control_chars_are_shown_as_placeholders() {
        let line = Rope::from_str("a\u{1b}b");
        assert_eq!(shown(line.slice(..), 0, 80), "a\u{fffd}b");
    }
}
