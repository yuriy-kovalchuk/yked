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
    }
    for buffer in buffers {
        editor.open(buffer);
    }
    editor.switch_tab(0);
    let mut session = Session::new(editor);
    if let Some(tree) = project {
        session = session.with_project(tree);
    }
    session = session.with_git();
    if let Some(home) = crate::recent::yked_home() {
        session = session
            .with_recent_files(home.join("recent"))
            .with_prompt_history(home.join("history"));
    }
    let mut terminal = ratatui::init();
    // yked takes the mouse, so a drag selects inside one panel instead of across the screen;
    // a paste arrives as one event rather than as keys, which would autoindent each line
    execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
    let restore_terminal = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // best effort while panicking: there is nowhere left to report a failure to
        let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
        restore_terminal(info);
    }));
    let result = event_loop(&mut terminal, session);
    execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste)?;
    ratatui::restore();
    execute!(io::stdout(), SetCursorStyle::DefaultUserShape)?;
    result
}

fn event_loop(terminal: &mut DefaultTerminal, mut session: Session) -> io::Result<()> {
    let mut shown_mode = None;

    while !session.editor().should_quit() {
        session.update_line_changes();
        let guide = session.which_key(Instant::now());
        let screen = Screen {
            editor: session.editor(),
            pending: session.pending(),
            project: session.project().map(|tree| ProjectPanel {
                tree,
                has_focus: session.focus() == Focus::Project,
            }),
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
        let refresh = if session.is_busy() {
            Some(BACKGROUND_REFRESH)
        } else {
            session.is_watching().then_some(WATCH_REFRESH)
        };
        let guide = session.which_key_wait(Instant::now());
        let wait = refresh.into_iter().chain(guide).min();
        if let Some(wait) = wait
            && !event::poll(wait)?
        {
            if session.tick() || guide.is_some() {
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
            at: mouse.column,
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
        | Mode::DiffView
        | Mode::MergeView
        | Mode::GitPanel
        | Mode::MarkdownPreview => SetCursorStyle::SteadyBlock,
    }
}
