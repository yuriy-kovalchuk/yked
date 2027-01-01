//! The terminal: setup and teardown around the event loop, and a mouse event turned into a
//! `MouseTarget` by where it landed.

use std::io;
use std::time::{Duration, Instant};

/// How often the screen catches up with background work (Find in Files results).
const BACKGROUND_REFRESH: Duration = Duration::from_millis(50);
/// How often it checks for a new git status while idle.
const WATCH_REFRESH: Duration = Duration::from_millis(250);

use ratatui::DefaultTerminal;
use ratatui::crossterm::cursor::{SetCursorStyle, Show};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{Clear, ClearType, EnterAlternateScreen, enable_raw_mode};

use crate::clipboard::SystemClipboard;
use crate::editor::Editor;
use crate::input::Key;
use crate::project::ProjectTree;
use crate::session::{Focus, MouseKind, MouseTarget, Session};
use crate::text::Buffer;
use crate::ui::{self, CommitView, ProjectPanel, Screen, ScreenLayout};
use crate::vim::Mode;

/// Takes over the terminal, edits `buffers` (one tab each, the first one active) with
/// `project` shown and focused if given, until quit; then hands the terminal back.
pub fn run(buffers: Vec<Buffer>, project: Option<ProjectTree>) -> io::Result<()> {
    let mut buffers = buffers.into_iter();
    let mut editor = Editor::new(
        buffers.next().unwrap_or_default(),
        Box::new(SystemClipboard),
    );
    if let Some(home) = crate::recent::yked_home() {
        editor = editor.with_undo_folder(home.join("undo"));
        editor = editor.with_recovery_folder(home.join("recovery"));
    }
    for buffer in buffers {
        editor.open(buffer);
    }
    editor.switch_tab(0);
    let mut session = Session::new(editor);
    if let Some(home) = crate::recent::yked_home() {
        session = session.with_global_settings(home.join("settings"));
    }
    if let Some(tree) = project {
        session = session.with_project(tree);
    }
    session = session.with_git();
    if let Some(home) = crate::recent::yked_home() {
        session = session
            .with_recent_files(home.join("recent"))
            .with_prompt_history(home.join("history"));
    }
    // the theme the project (or the global settings file) names, drawn from the first frame
    crate::ui::theme::set(crate::ui::theme::named_or_default(
        session.settings().theme(),
    ));
    let mut terminal = ratatui::init();
    // yked takes the mouse, so a drag selects inside one panel instead of across the screen;
    // a paste arrives as one event rather than as keys, which would autoindent each line
    execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
    // the cell size is asked before the event loop starts reading stdin, and only when the
    // window size does not tell it: a terminal that never answers would hold up the start
    if crate::graphics::enabled() && !crate::graphics::cell_size::refresh() {
        crate::graphics::cell_size::query(Duration::from_millis(200));
    }
    on_panic_restore(restore_terminal);
    let result = event_loop(&mut terminal, session);
    restore_terminal();
    result
}

/// Hands the terminal back to the shell. Every step is best effort (no error to report to,
/// and a failure must not skip the next step).
fn restore_terminal() {
    crate::graphics::clear();
    let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    let _ = execute!(io::stdout(), SetCursorStyle::DefaultUserShape);
}

/// Runs `restore` from the panic hook, before the hook it replaces: a release panic aborts,
/// so nothing else ever runs after one.
fn on_panic_restore<F>(restore: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // best effort while panicking: there is nowhere left to report a failure to
        restore();
        previous(info);
    }));
}

fn event_loop(terminal: &mut DefaultTerminal, mut session: Session) -> io::Result<()> {
    let mut shown_mode = None;
    let mut shown_size = None;

    while !session.editor().should_quit() {
        // a new size clears the whole screen, images included: send them again, at the cell
        // size the terminal has now (a font size change is a resize too)
        let size = terminal.size()?;
        if shown_size.is_some_and(|shown| shown != size) {
            crate::graphics::clear();
            crate::graphics::cell_size::refresh();
        }
        shown_size = Some(size);
        session.update_line_changes();
        let guide = session.which_key(Instant::now());
        let screen = Screen {
            editor: session.editor(),
            pending: session.pending(),
            project: session.project().map(|tree| ProjectPanel {
                tree,
                has_focus: session.focus() == Focus::Project,
            }),
            root: session.project_folder(),
            git_panel: session.git_panel(),
            diff: session.diff_view(),
            merge: session.merge_view(),
            commit: session.commit_panel().map(|panel| CommitView {
                panel,
                has_focus: session.focus() == Focus::Commit,
            }),
            popup: session.popup(),
            search_prompt: session.search_prompt(),
            mode: session.input_mode(),
            git: session.git_status(),
            line_changes: session.line_changes(),
            annotations: Some(session.annotations()),
            progress: session.progress(),
            which_key: guide.as_ref(),
        };
        let mut layout = ScreenLayout::default();
        terminal.draw(|frame| layout = ui::render(frame, &screen))?;
        // the images go to the terminal after the frame, and only what changed; the terminal
        // draws them over text, so none while a popup or panel is over the windows
        if layout.shows_images() {
            crate::graphics::sync(&session.editor().image_placements());
        } else {
            crate::graphics::hide();
        }
        let mode = session.cursor_mode();
        if shown_mode != Some(mode) {
            execute!(io::stdout(), cursor_style(mode))?;
            shown_mode = Some(mode);
        }
        handle_next_event(&mut session, &layout)?;
        if session.editor_mut().take_suspend() {
            suspend(terminal)?;
            shown_mode = None;
        }
    }
    Ok(())
}

/// Hands the terminal back to the shell and stops yked, as Ctrl-Z does to other programs; when
/// the shell continues it (`fg`), takes the terminal again and redraws all of it.
fn suspend(terminal: &mut DefaultTerminal) -> io::Result<()> {
    // images do not survive the alternate screen going away; the next frame sends them again
    crate::graphics::clear();
    execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste)?;
    ratatui::try_restore()?;
    execute!(io::stdout(), Show, SetCursorStyle::DefaultUserShape)?;
    // SAFETY: `raise` only sends a signal to this process; it returns once yked is continued
    unsafe { libc::raise(libc::SIGTSTP) };
    enable_raw_mode()?;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste,
        Clear(ClearType::All)
    )?;
    // forget what was drawn, so the next frame draws every cell; not `terminal.clear()`, which
    // waits for the terminal to report the cursor and fails if a slow link answers late
    terminal.swap_buffers();
    Ok(())
}

/// Waits for an event that matters (mouse movement alone doesn't) and handles it. While
/// background work runs or git is watched, it also returns when there is news to draw, and
/// when the leader's guide is due.
fn handle_next_event(session: &mut Session, layout: &ScreenLayout) -> io::Result<()> {
    loop {
        // an image the worker decodes shows as soon as it is ready, not at the next key
        let refresh = if session.is_busy() || crate::graphics::payload::is_decoding() {
            Some(BACKGROUND_REFRESH)
        } else {
            session.is_watching().then_some(WATCH_REFRESH)
        };
        let guide = session.which_key_wait(Instant::now());
        // an animation on screen is drawn again when its next frame is due
        let frame = crate::graphics::next_frame_in();
        let wait = refresh.into_iter().chain(guide).chain(frame).min();
        if let Some(wait) = wait
            && !event::poll(wait)?
        {
            if session.tick() | crate::graphics::payload::take_finished()
                || guide.is_some()
                || frame.is_some()
            {
                return Ok(());
            }
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                session.editor_mut().clear_status();
                session.handle_key(Key::from(key));
                return Ok(());
            }
            Event::Mouse(mouse) => {
                if let Some(kind) = mouse_kind(mouse) {
                    let target = mouse_target(session, layout, kind, mouse);
                    let text_height = match target {
                        MouseTarget::Text(window, _) => layout.text_height(window),
                        _ => 0,
                    };
                    session.handle_mouse(kind, target, Instant::now(), text_height);
                    return Ok(());
                }
            }
            Event::Paste(text) => {
                session.editor_mut().clear_status();
                session.paste(&text);
                return Ok(());
            }
            Event::Resize(..) => return Ok(()),
            _ => {}
        }
    }
}

fn mouse_kind(mouse: MouseEvent) -> Option<MouseKind> {
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => Some(MouseKind::Press),
        MouseEventKind::Drag(MouseButton::Left) => Some(MouseKind::Drag),
        MouseEventKind::Up(MouseButton::Left) => Some(MouseKind::Release),
        MouseEventKind::ScrollUp => Some(MouseKind::ScrollUp),
        MouseEventKind::ScrollDown => Some(MouseKind::ScrollDown),
        _ => None,
    }
}

/// What the mouse points at; a drag that began in the text stays in the text.
fn mouse_target(
    session: &Session,
    layout: &ScreenLayout,
    kind: MouseKind,
    mouse: MouseEvent,
) -> MouseTarget {
    let editor = session.editor();
    if kind == MouseKind::Drag && session.is_resizing_tree() {
        return MouseTarget::TreeEdge(mouse.column);
    }
    if kind == MouseKind::Drag
        && let Some((window, vertical)) = session.resizing_window()
    {
        let at = if vertical { mouse.column } else { mouse.row };
        return MouseTarget::WindowEdge {
            window,
            vertical,
            at,
        };
    }
    if kind == MouseKind::Drag
        && let Some(divider) = session.resizing_git()
    {
        return MouseTarget::GitEdge {
            divider,
            at: divider.position(mouse.column, mouse.row),
        };
    }
    if kind == MouseKind::Drag && session.is_selecting_text() {
        let window = editor.active_window();
        let pos = layout.text_position(editor, window, mouse.column, mouse.row);
        return MouseTarget::Text(window, pos);
    }
    layout.target_at(editor, mouse.column, mouse.row)
}

fn cursor_style(mode: Mode) -> SetCursorStyle {
    match mode {
        Mode::Normal => SetCursorStyle::SteadyBlock,
        Mode::Replace => SetCursorStyle::SteadyUnderScore,
        Mode::Insert | Mode::Command | Mode::Popup | Mode::CommitMessage | Mode::GitFilter => {
            SetCursorStyle::SteadyBar
        }
        Mode::Visual
        | Mode::VisualLine
        | Mode::VisualBlock
        | Mode::OperatorPending
        | Mode::ProjectTree
        | Mode::CommitFiles
        | Mode::CommitDiff
        | Mode::DiffView
        | Mode::MergeView
        | Mode::GitPanel
        | Mode::MarkdownPreview => SetCursorStyle::SteadyBlock,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A panic in any thread must run the restore hook, so the terminal is handed back.
    /// The panic hook is process-wide; only a failing test panics at the same time, and the
    /// original hook is put back before the assertion.
    #[test]
    fn a_panic_restores_the_terminal() {
        let restored = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&restored);
        let previous = std::panic::take_hook();
        // silence the panic print while our hook is chained in front of it
        std::panic::set_hook(Box::new(|_| {}));
        on_panic_restore(move || flag.store(true, Ordering::Relaxed));
        let _ = std::thread::spawn(|| panic!("test panic")).join();
        std::panic::set_hook(previous);
        assert!(restored.load(Ordering::Relaxed));
    }
}
