//! Drawing the editor. Reads state, never changes it (apart from where the view is scrolled).

mod blame;
mod branches;
mod change_tree;
mod command_picker;
mod commit;
mod conflicts;
mod diagram;
mod diff;
mod diff_pane;
mod file_dialog;
mod find;
mod git;
mod help;
mod icons;
mod language_picker;
mod markdown;
mod merge;
mod name_picker;
mod page;
mod palette;
pub mod palettes;
mod popup_frame;
mod project;
mod screen_layout;
mod search;
mod settings;
mod start;
mod status;
mod tabs;
mod text_line;
pub mod theme;
mod theme_picker;
mod which_key;
mod window;

pub use commit::CommitView;
pub use project::ProjectPanel;
pub use screen_layout::ScreenLayout;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::diff_view::DiffView;
use crate::editor::{Area, Editor};
use crate::git::blame::Blame;
use crate::git::{LineChanges, Status as GitStatus};
use crate::git_panel::GitPanel;
use crate::input::Key;
use crate::merge_view::MergeView;
use crate::popup::Popup;
use crate::vim::Mode;
use crate::which_key::Guide;

use popup_frame::clear;
use status::{
    link_hint_style, progress_style, render_command_line, render_completions, render_status,
};
use window::render_window;

/// Columns the editor keeps when the Project tool window's edge is dragged right.
const MIN_EDITOR_WIDTH: u16 = 20;

fn divider_style() -> Style {
    Style::new().fg(theme::active().border)
}
const DIVIDER: &str = "│";

/// Everything one frame shows.
pub struct Screen<'a> {
    pub editor: &'a Editor,
    /// Keys of the command being typed.
    pub pending: &'a [Key],
    /// The Project tool window, while it is shown.
    pub project: Option<ProjectPanel<'a>>,
    /// The project's top folder: a preview shows no images from outside of it.
    pub root: Option<&'a Path>,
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
            root: None,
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
        progress: _,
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
    let cursor_at = render_windows(frame, screen, editor_area, &mut layout);

    let root = project.map(|panel| panel.tree.root());
    let shown_popup = popup.filter(|_| mode == Mode::Popup);
    let label = shown_popup.map_or(mode.label(), Popup::label);
    layout.branch = render_status(
        frame,
        editor,
        (mode, label),
        pending,
        git,
        root,
        status_area,
    );
    if let Some((words, shown)) = editor.command_completions() {
        render_completions(frame, words, shown, status_area);
    }
    render_message_row(frame, screen, message_area);
    // with the tree focused there is no text cursor; its selection shows where you are
    let types_a_line = search_prompt.is_some() || editor.mode() == Mode::Command;
    if let Some(cursor) = cursor_at.filter(|_| editor_has_focus(mode) && !types_a_line) {
        frame.set_cursor_position(cursor);
    }
    if let Some(guide) = guide {
        layout.which_key = which_key::render(frame, guide, main_area);
    }
    if let Some(panel) = git_panel {
        layout.git = Some(git::render(frame, panel, frame.area()));
        layout.popup_rows = Some((frame.area(), 0));
    }
    if let Some(view) = commit {
        let drawn = commit::render(frame, view, git, frame.area());
        // the whole dialog counts as its rows: a click inside stays, one outside closes it
        layout.popup_rows = Some((drawn.area, 0));
        if diff.is_none() && popup.is_none() && merge.is_none() {
            layout.commit = Some(drawn);
        }
    }
    if let Some(view) = diff {
        layout.keys = diff::render(frame, view, frame.area());
        layout.popup_rows = Some((frame.area(), 0));
    }
    if let Some(popup) = popup {
        render_popup(frame, popup, git, cursor_at, main_area, &mut layout);
    }
    if let Some(view) = merge {
        layout.keys = merge::render(frame, view, frame.area());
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

/// Draws the editor's windows in `windows_area`; returns where the active one's cursor is.
fn render_windows(
    frame: &mut Frame,
    screen: &Screen,
    windows_area: Rect,
    layout: &mut ScreenLayout,
) -> Option<(u16, u16)> {
    let editor = screen.editor;
    let mut cursor_at = None;
    editor.windows_area.set(to_area(windows_area));
    for (id, area) in editor.layout().arrange(to_area(windows_area)) {
        let area = Rect::new(area.x, area.y, area.width, area.height);
        let (window, cursor) = render_window(frame, editor, id, area, screen);
        if id == editor.active_window() {
            cursor_at = cursor;
        }
        // side-by-side windows have a column between them
        if area.right() < windows_area.right() {
            let divider = vec![Line::raw(DIVIDER); area.height.into()];
            let column = Rect::new(area.right(), area.y, 1, area.height);
            frame.render_widget(Paragraph::new(divider).style(divider_style()), column);
            layout.dividers.push(column);
        }
        layout.windows.push(window);
    }

    cursor_at
}

/// The last row: the line being typed, what runs in the background, or the latest message.
fn render_message_row(frame: &mut Frame, screen: &Screen, area: Rect) {
    let editor = screen.editor;
    if let Some((prompt, pattern)) = screen.search_prompt {
        render_command_line(frame, prompt, pattern, area);
    } else if editor.mode() == Mode::Command {
        render_command_line(frame, ':', editor.command_line(), area);
    } else {
        match screen.progress {
            // background work shows at the bottom of the window
            Some((operation, latest)) => frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("⟳ {operation}… {latest}"),
                    progress_style(),
                )),
                area,
            ),
            None => {
                // on a link in a Markdown preview, where it goes, as a browser's status bar
                let message = match editor.status() {
                    Some(status) => Line::raw(status.to_string()),
                    None => editor.preview_link().map_or_else(Line::default, |target| {
                        Line::styled(format!("↗ {target}"), link_hint_style())
                    }),
                };
                frame.render_widget(Paragraph::new(message), area);
            }
        }
    }
}

/// Draws the popup over everything, and notes where its rows and keys went.
fn render_popup(
    frame: &mut Frame,
    popup: &Popup,
    git: Option<&GitStatus>,
    cursor_at: Option<(u16, u16)>,
    main_area: Rect,
    layout: &mut ScreenLayout,
) {
    let screen_area = frame.area();
    layout.keys.clear();
    let mut with_keys = |(rows, keys): conflicts::Drawn| {
        layout.keys = keys;
        rows
    };
    let rows = match popup {
        Popup::Everywhere(everywhere) => search::render(frame, everywhere, git, screen_area),
        Popup::Replace(find) => with_keys(find::render(frame, find, screen_area)),
        Popup::Help(help) => help::render(frame, help, screen_area),
        Popup::Branches(list) => branches::render(frame, list, screen_area),
        Popup::Conflicts(list) => with_keys(conflicts::render(frame, list, screen_area)),
        Popup::File(dialog) => with_keys(file_dialog::render(frame, dialog, screen_area)),
        Popup::Commands(picker) => command_picker::render(frame, picker, screen_area),
        Popup::Palette(palette) => with_keys(palette::render(frame, palette, screen_area)),
        Popup::Settings(panel) => with_keys(settings::render(frame, panel, screen_area)),
        Popup::Theme { picker, .. } => with_keys(theme_picker::render(frame, picker, screen_area)),
        Popup::Language(picker) => with_keys(language_picker::render(frame, picker, screen_area)),
        Popup::Blame(card) => with_keys(blame::render(frame, card, cursor_at, main_area)),
    };
    layout.popup_rows = Some(rows);
}

/// Whether keys go to the text, not to a tool window or a popup.
fn editor_has_focus(mode: Mode) -> bool {
    !matches!(
        mode,
        Mode::ProjectTree
            | Mode::Popup
            | Mode::CommitFiles
            | Mode::CommitDiff
            | Mode::CommitMessage
            | Mode::DiffView
            | Mode::MergeView
            | Mode::GitPanel
            | Mode::GitFilter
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

#[cfg(test)]
mod tests;
