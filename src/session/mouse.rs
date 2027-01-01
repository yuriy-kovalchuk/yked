//! The mouse: what a press, a drag or the wheel does to what is under it.

use std::time::{Duration, Instant};

use ratatui::crossterm::event::KeyCode;

use super::{Focus, Session};
use crate::action::{CommitAction, GitAction, PopupAction, ProjectAction};
use crate::commit::Pane as CommitPane;
use crate::editor::WindowId;
use crate::git_panel::{Divider, Pane};
use crate::input::Key;
use crate::text::Position;
use crate::vim::Mode;

/// Two presses on the same spot within this make a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// Lines (or tree rows) one turn of the mouse wheel moves.
const SCROLL_LINES: isize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Drag,
    Release,
    ScrollUp,
    ScrollDown,
}

/// What the mouse is over, as the screen layout tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseTarget {
    /// A place in a window's text.
    Text(WindowId, Position),
    /// A window's tab.
    Tab(WindowId, usize),
    TreeRow(usize),
    /// A result in the Search Everywhere popup.
    PopupRow(usize),
    /// The branch in the status bar.
    Branch,
    /// The Project tool window's edge, or the column a drag of it has reached.
    TreeEdge(u16),
    /// A key in the leader's guide.
    WhichKey(usize),
    /// The git blame column of a window, beside line `usize`.
    Annotation(WindowId, usize),
    /// The edge before a window (the divider on its left when `vertical`, otherwise its tab
    /// bar past the tabs), or the column or row `at` a drag of it has reached.
    WindowEdge {
        window: WindowId,
        vertical: bool,
        at: u16,
    },
    /// A line between two of the Git panel's panes, or the column or row a drag of it has
    /// reached.
    GitEdge {
        divider: crate::git_panel::Divider,
        at: u16,
    },
    /// A line of one of the Git panel's panes; `line` counts from the start of that pane's list,
    /// which is the row the panel itself numbers.
    GitRow {
        pane: crate::git_panel::Pane,
        line: usize,
    },
    /// A file or folder in the Commit dialog, or its tick.
    CommitFile {
        row: usize,
        on_tick: bool,
    },
    /// A line (an index into its lines) of the Commit dialog's diff, or its tick.
    CommitDiffLine {
        line: usize,
        on_tick: bool,
    },
    /// The Commit dialog's message.
    CommitMessage,
    /// A key named along the bottom of the Commit dialog or the Git panel: a click presses it.
    Key(Key),
    Nothing,
}

/// What a press grabbed, until the button is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    /// Text, from where the press was.
    Text(Position),
    /// The Project tool window's edge.
    TreeEdge,
    /// A window's edge: the left one when true, otherwise the top one.
    WindowEdge(WindowId, bool),
    /// One of the Git panel's dividers.
    GitDivider(Divider),
}

/// What the mouse is in the middle of.
#[derive(Debug, Default)]
pub(super) struct Mouse {
    drag: Option<Drag>,
    /// The last press, to tell a double click.
    last_press: Option<(Instant, MouseTarget)>,
}

/// One thing the mouse did.
#[derive(Clone, Copy)]
struct Event {
    kind: MouseKind,
    target: MouseTarget,
    at: Instant,
    /// The second press of a double click: the same place, pressed again in time.
    is_double_click: bool,
}

impl Mouse {
    fn event(&self, kind: MouseKind, target: MouseTarget, at: Instant) -> Event {
        let is_double_click = kind == MouseKind::Press
            && self
                .last_press
                .is_some_and(|(before, last)| last == target && at - before < DOUBLE_CLICK);
        Event {
            kind,
            target,
            at,
            is_double_click,
        }
    }

    /// Remembers a press. A double click ends the run, so a third press starts over.
    fn note(&mut self, event: Event) {
        if event.kind == MouseKind::Press {
            self.last_press = (!event.is_double_click).then_some((event.at, event.target));
        }
    }
}

impl Session {
    /// Whether a drag in the text is going on; it keeps selecting even outside the text.
    pub fn is_selecting_text(&self) -> bool {
        matches!(self.mouse.drag, Some(Drag::Text(_)))
    }

    /// Whether a drag of the Project tool window's edge is going on; it follows the mouse
    /// anywhere.
    pub fn is_resizing_tree(&self) -> bool {
        self.mouse.drag == Some(Drag::TreeEdge)
    }

    /// The window whose edge is being dragged, and whether it is its left edge.
    pub fn resizing_window(&self) -> Option<(WindowId, bool)> {
        match self.mouse.drag {
            Some(Drag::WindowEdge(window, vertical)) => Some((window, vertical)),
            _ => None,
        }
    }

    /// The Git panel's divider being dragged, if any.
    pub fn resizing_git(&self) -> Option<Divider> {
        match self.mouse.drag {
            Some(Drag::GitDivider(divider)) => Some(divider),
            _ => None,
        }
    }

    /// A mouse event over `target`; `text_height` is how many lines of text are shown.
    pub fn handle_mouse(
        &mut self,
        kind: MouseKind,
        target: MouseTarget,
        now: Instant,
        text_height: usize,
    ) {
        self.mouse(kind, target, now, text_height);
        self.note_recent_file();
        self.follow_current_file();
    }

    fn mouse(&mut self, kind: MouseKind, target: MouseTarget, now: Instant, text_height: usize) {
        if self.editor.mode() == Mode::Command {
            return;
        }
        let event = self.mouse.event(kind, target, now);
        if self.guide_mouse(event) {
            return;
        }
        // the keys along the bottom of the diff, the merge window and the Conflicts dialog
        let has_keys = self.diff_view.is_some() || self.popup.is_some();
        if has_keys && let (MouseKind::Press, MouseTarget::Key(key)) = (kind, target) {
            self.handle_key(key);
            return;
        }
        // what lies on top takes the mouse; the merge window covers the Conflicts dialog, which
        // is still open
        if let Some(view) = &mut self.merge_view {
            if let Some(rows) = wheel_rows(kind) {
                view.scroll_by(rows);
            }
        } else if self.popup.is_some() {
            self.popup_mouse(event);
        } else if self.git_panel_press(event) {
            // it was about the panel's dividers, lines or keys
        } else if let Some(view) = &mut self.diff_view {
            if let Some(rows) = wheel_rows(kind) {
                view.scroll_by(rows);
            }
        } else if self.is_commit_shown {
            self.commit_mouse(event);
        } else if let Some(panel) = &mut self.git_panel {
            if let Some(rows) = wheel_rows(kind) {
                match target {
                    MouseTarget::GitRow { pane, .. } => panel.move_in(pane, rows),
                    _ => panel.move_by(rows),
                }
            }
        } else {
            self.window_mouse(event, text_height);
            self.tree_mouse(event);
            if kind == MouseKind::Release {
                self.mouse.drag = None;
            }
            self.mouse.note(event);
        }
    }

    /// The leader's guide: a click on a key types it, which is all the click does; a click
    /// anywhere else drops the keys typed.
    fn guide_mouse(&mut self, event: Event) -> bool {
        if event.kind != MouseKind::Press {
            return false;
        }
        let Some(guide) = self.which_key(event.at) else {
            return false;
        };
        let MouseTarget::WhichKey(index) = event.target else {
            self.dispatcher.cancel();
            return false;
        };
        if let Some(item) = guide.items.get(index) {
            self.handle_key(item.key);
        }
        true
    }

    /// The Git panel's dividers, lines and keys; false when the mouse did something else.
    fn git_panel_press(&mut self, event: Event) -> bool {
        let Event { kind, target, .. } = event;
        // a press on a divider grabs it; the drag that follows moves it, wherever the mouse goes
        if kind == MouseKind::Press
            && let MouseTarget::GitEdge { divider, .. } = target
        {
            self.dispatcher.cancel();
            self.mouse.drag = Some(Drag::GitDivider(divider));
            return true;
        }
        if let Some(Drag::GitDivider(grabbed)) = self.mouse.drag {
            match (kind, target) {
                (MouseKind::Drag, MouseTarget::GitEdge { divider, at }) if divider == grabbed => {
                    if let Some(panel) = &mut self.git_panel {
                        panel.drag_divider(grabbed, at);
                    }
                }
                (MouseKind::Release, _) => self.mouse.drag = None,
                _ => {}
            }
            return true;
        }
        // a click on a line of the Git panel: that pane takes focus and the line under the
        // mouse is selected; a double click opens a file's diff, else what can be done with it
        if kind == MouseKind::Press
            && let MouseTarget::GitRow { pane, line } = target
        {
            self.dispatcher.cancel();
            if let Some(panel) = &mut self.git_panel {
                panel.click(pane, line);
            }
            if event.is_double_click {
                self.git_action(match pane {
                    Pane::Branches | Pane::Log => GitAction::Actions,
                    Pane::Files | Pane::Diff => GitAction::Open,
                });
            }
            self.mouse.note(event);
            return true;
        }
        if self.focus == Focus::Git
            && let (MouseKind::Press, MouseTarget::Key(key)) = (kind, target)
        {
            self.handle_key(key);
            return true;
        }
        false
    }

    /// The editor's windows: their text, tabs, edges and blame column, and the status bar.
    fn window_mouse(&mut self, event: Event, text_height: usize) {
        match (event.kind, event.target) {
            (MouseKind::Press, MouseTarget::Text(window, pos)) => {
                self.dispatcher.cancel();
                self.focus = Focus::Editor;
                self.editor.focus_window_id(window);
                if event.is_double_click {
                    self.editor.select_word_at(pos);
                } else {
                    self.editor.click(pos);
                    self.mouse.drag = Some(Drag::Text(pos));
                }
            }
            (MouseKind::Drag, MouseTarget::Text(_, pos)) => {
                if let Some(Drag::Text(anchor)) = self.mouse.drag {
                    self.editor.select_to(anchor, pos);
                }
            }
            (MouseKind::ScrollUp, MouseTarget::Text(window, _)) => {
                self.editor.focus_window_id(window);
                self.editor.scroll_by(-SCROLL_LINES, text_height)
            }
            (MouseKind::ScrollDown, MouseTarget::Text(window, _)) => {
                self.editor.focus_window_id(window);
                self.editor.scroll_by(SCROLL_LINES, text_height)
            }
            (MouseKind::Press, MouseTarget::Tab(window, index)) => {
                self.dispatcher.cancel();
                self.editor.activate(window, index);
                self.focus = Focus::Editor;
            }
            (
                MouseKind::Press,
                MouseTarget::WindowEdge {
                    window, vertical, ..
                },
            ) => {
                self.dispatcher.cancel();
                self.mouse.drag = Some(Drag::WindowEdge(window, vertical));
            }
            (
                MouseKind::Drag,
                MouseTarget::WindowEdge {
                    window,
                    vertical,
                    at,
                },
            ) if self.mouse.drag == Some(Drag::WindowEdge(window, vertical)) => {
                self.editor.drag_window_edge(window, vertical, at);
            }
            (MouseKind::Press, MouseTarget::Annotation(window, line)) => {
                self.dispatcher.cancel();
                self.show_annotated_commit(window, line);
            }
            (MouseKind::Press, MouseTarget::Branch) => {
                self.dispatcher.cancel();
                self.open_branches();
            }
            // a click (not a drag) on a link in a Markdown preview follows it
            (MouseKind::Release, MouseTarget::Text(_, pos))
                if self.mouse.drag == Some(Drag::Text(pos)) && self.editor.is_previewing() =>
            {
                self.follow_link(false);
            }
            _ => {}
        }
    }

    /// The Project tool window: its edge and its rows.
    fn tree_mouse(&mut self, event: Event) {
        match (event.kind, event.target) {
            (MouseKind::Press, MouseTarget::TreeEdge(_)) => {
                self.dispatcher.cancel();
                self.mouse.drag = Some(Drag::TreeEdge);
            }
            (MouseKind::Drag, MouseTarget::TreeEdge(column))
                if self.mouse.drag == Some(Drag::TreeEdge) =>
            {
                if let Some(tree) = &mut self.project {
                    // the edge is the tool window's last column
                    tree.set_width(column + 1);
                }
            }
            (MouseKind::Press, MouseTarget::TreeRow(row)) => {
                self.dispatcher.cancel();
                if let Some(tree) = self.project_mut() {
                    tree.select(row);
                    self.focus = Focus::Project;
                }
                if event.is_double_click {
                    self.project_action(ProjectAction::Toggle);
                }
            }
            (MouseKind::ScrollUp, MouseTarget::TreeRow(_)) => {
                self.move_tree_selection(-SCROLL_LINES)
            }
            (MouseKind::ScrollDown, MouseTarget::TreeRow(_)) => {
                self.move_tree_selection(SCROLL_LINES)
            }
            _ => {}
        }
    }

    /// In the Commit dialog: a click selects a file (and leaves the message), one on its
    /// checkbox ticks it, a double click shows its diff, the wheel moves through the files.
    /// A click outside the dialog closes it, as the other popups do.
    fn commit_mouse(&mut self, event: Event) {
        let Event { kind, target, .. } = event;
        match (kind, target) {
            (MouseKind::Press, MouseTarget::CommitFile { row, on_tick }) => {
                self.commit.select(row);
                self.commit_action(CommitAction::Focus(CommitPane::Files));
                if on_tick {
                    self.commit_action(CommitAction::Toggle);
                } else if event.is_double_click {
                    self.commit_action(CommitAction::ShowDiff);
                }
            }
            (MouseKind::Press, MouseTarget::CommitDiffLine { line, on_tick }) => {
                self.commit.focus(CommitPane::Diff);
                if on_tick {
                    self.commit.toggle_line_at(line);
                } else {
                    self.commit.diff.select_line(line);
                }
            }
            (MouseKind::Press, MouseTarget::CommitMessage) => {
                self.commit.focus(CommitPane::Message)
            }
            (MouseKind::Press, MouseTarget::Key(key)) => self.handle_key(key),
            (MouseKind::ScrollUp | MouseKind::ScrollDown, MouseTarget::CommitDiffLine { .. }) => {
                self.commit.scroll_preview(wheel_rows(kind).unwrap_or(0))
            }
            (MouseKind::Press, MouseTarget::Nothing) => self.close_commit(),
            (MouseKind::ScrollUp | MouseKind::ScrollDown, MouseTarget::CommitFile { .. }) => {
                self.commit.move_by(wheel_rows(kind).unwrap_or(0));
                self.refresh_commit_preview();
            }
            _ => {}
        }
        self.mouse.note(event);
    }

    /// Inside the popup: a click selects, a double click opens, the wheel scrolls. A click
    /// anywhere else closes it.
    fn popup_mouse(&mut self, event: Event) {
        let Event { kind, target, .. } = event;
        // a click elsewhere takes a question back
        if kind == MouseKind::Press && self.answer_popup_question(Key::plain(KeyCode::Esc)) {
            return;
        }
        let Some(popup) = &mut self.popup else {
            return;
        };
        match (kind, target) {
            (MouseKind::Press, MouseTarget::PopupRow(row)) => {
                popup.select(row);
                if event.is_double_click {
                    self.popup_action(PopupAction::Open);
                }
            }
            (MouseKind::Press, _) => self.popup_action(PopupAction::Close),
            (MouseKind::ScrollUp, MouseTarget::PopupRow(_)) => popup.move_by(-SCROLL_LINES),
            (MouseKind::ScrollDown, MouseTarget::PopupRow(_)) => popup.move_by(SCROLL_LINES),
            _ => {}
        }
        self.mouse.note(event);
        self.preview_theme();
    }
}

/// The rows a turn of the mouse wheel moves: up is back; None for other mouse events.
fn wheel_rows(kind: MouseKind) -> Option<isize> {
    match kind {
        MouseKind::ScrollUp => Some(-SCROLL_LINES),
        MouseKind::ScrollDown => Some(SCROLL_LINES),
        _ => None,
    }
}
