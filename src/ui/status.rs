//! The bottom of the screen: the status bar, the `:` line and its completions.

use std::path::Path;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::palettes::Palette;
use super::popup_frame::clear;
use super::text_line::{char_width, selection_style};
use super::{palettes, theme};
use crate::editor::Editor;
use crate::git::Status as GitStatus;
use crate::input::Key;
use crate::vim::Mode;

const CRUMB_SEPARATOR: &str = " › ";

pub(super) const BRANCH_ICON: &str = "\u{e725}";

/// Where the link at a Markdown preview's cursor goes, in the message line.
pub(super) fn link_hint_style() -> Style {
    Style::new().fg(theme::active().muted)
}

pub(super) fn status_style() -> Style {
    Style::new().bg(theme::active().panel_background)
}

/// The folders before the file's name in the status bar.
fn crumb_style() -> Style {
    Style::new().fg(theme::active().muted)
}

/// The mode label in the status bar, in a colour for each kind of mode.
pub(super) fn mode_style(p: Palette, mode: Mode) -> Style {
    let background = match mode {
        Mode::Normal | Mode::OperatorPending => p.mode_background,
        Mode::Insert => p.mode_insert_background,
        Mode::Replace => p.mode_replace_background,
        Mode::Visual | Mode::VisualLine | Mode::VisualBlock => p.mode_visual_background,
        Mode::Command => p.mode_command_background,
        Mode::ProjectTree
        | Mode::Popup
        | Mode::CommitFiles
        | Mode::CommitDiff
        | Mode::CommitMessage
        | Mode::DiffView
        | Mode::MergeView
        | Mode::GitPanel
        | Mode::GitFilter
        | Mode::MarkdownPreview => p.mode_panel_background,
    };
    let text = if background == p.mode_background {
        p.mode_text
    } else {
        palettes::text_on(background)
    };
    Style::new()
        .fg(text)
        .bg(background)
        .add_modifier(Modifier::BOLD)
}

pub(super) fn progress_style() -> Style {
    Style::new().fg(theme::active().muted)
}

fn branch_style() -> Style {
    let p = theme::active();
    Style::new().fg(p.text_bright).bg(p.active_background)
}

/// What `<Tab>` goes through on the command line, over the status bar as Neovim's wildmenu
/// draws it, the one shown marked; it starts late enough to show that one.
pub(super) fn render_completions(
    frame: &mut Frame,
    words: &[String],
    shown: Option<usize>,
    area: Rect,
) {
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
pub(super) fn render_command_line(frame: &mut Frame, prompt: char, input: &str, area: Rect) {
    let text = format!("{prompt}{input}");
    let width: usize = text.chars().map(|c| char_width(c, 0)).sum();
    let cursor_x = width.min(area.width.saturating_sub(1).into()) as u16;
    frame.render_widget(Paragraph::new(text), area);
    frame.set_cursor_position((area.x + cursor_x, area.y));
}

/// Where the file is, for the status bar: the folders down to it from the project's (`yked ›
/// src › `), and its name. A file outside the project shows its path as it was opened.
fn breadcrumb(path: Option<&Path>, root: Option<&Path>) -> (String, String) {
    let Some(path) = path else {
        return (String::new(), "[No Name]".to_string());
    };
    let full = path.canonicalize().ok();
    let inside = full
        .as_deref()
        .zip(root)
        .and_then(|(full, root)| Some((root.file_name()?, full.strip_prefix(root).ok()?)));
    let Some((project, inside)) = inside else {
        return (String::new(), path.display().to_string());
    };
    let mut parts: Vec<String> = std::iter::once(project)
        .chain(inside.iter())
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let name = parts.pop().unwrap_or_default();
    let folders = parts
        .iter()
        .map(|part| format!("{part}{CRUMB_SEPARATOR}"))
        .collect();
    (folders, name)
}

pub(super) fn render_status(
    frame: &mut Frame,
    editor: &Editor,
    (mode, label): (Mode, &str),
    pending: &[Key],
    git: Option<&GitStatus>,
    root: Option<&Path>,
    area: Rect,
) -> Option<Rect> {
    let buffer = editor.buffer();
    let (folders, name) = breadcrumb(buffer.path(), root);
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
    let mode_label = format!(" {label} ");
    let branch_area = (!branch.is_empty()).then(|| {
        let x = area.x + mode_label.chars().count() as u16;
        Rect::new(x, area.y, branch.chars().count() as u16, 1)
    });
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

    // folders go, the outermost first, before the file's name is cut
    let taken = [mode_label.as_str(), &branch, &name, dirty]
        .iter()
        .map(|text| text.width())
        .sum::<usize>()
        + 1;
    let room = usize::from(left_area.width).saturating_sub(taken);
    let mut folders = folders.as_str();
    while folders.width() > room {
        folders = folders
            .split_once(CRUMB_SEPARATOR)
            .map_or("", |(_, rest)| rest);
    }
    let left = Line::from(vec![
        Span::styled(mode_label, mode_style(theme::active(), mode)),
        Span::styled(branch, branch_style()),
        Span::styled(format!(" {folders}"), crumb_style()),
        Span::raw(format!("{name}{dirty}")),
    ]);
    frame.render_widget(Paragraph::new(left).style(status_style()), left_area);
    frame.render_widget(Paragraph::new(right).style(status_style()), right_area);
    branch_area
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
