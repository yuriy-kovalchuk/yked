//! Changes since the last commit: going through them, the side-by-side diff, rolling back.

use std::path::{Path, PathBuf};

use super::blame::{BlameFor, BlameRead};
use super::popups::PREVIEW_SCROLL;
use super::{Focus, Session, relative_name};
use crate::action::DiffAction;
use crate::diff_view::{DiffView, Right};
use crate::git::{self, LineChanges};
use crate::text::Position;

impl Session {
    /// Lines changed since the last commit, while the project is in a repository.
    pub fn line_changes(&self) -> Option<&LineChanges> {
        self.git_status().map(|_| &self.line_changes)
    }

    /// Works out again the changed lines of every file shown whose text has changed.
    pub fn update_line_changes(&mut self) {
        let Some(git) = &self.git else {
            return;
        };
        let Some(status) = git.status() else {
            return;
        };
        if status.commit != self.annotations.commit {
            self.annotations.commit = status.commit.clone();
            for path in self.annotations.files.keys() {
                self.annotations.reads.retain(|read| read.path != *path);
                let read = BlameRead::start(git.root(), path, BlameFor::Update);
                self.annotations.reads.push(read);
            }
        }
        for window in self.editor.layout().windows() {
            let buffer = self.editor.window(window).document.buffer();
            if let Some(path) = buffer.path() {
                self.line_changes
                    .update(git.root(), status, path, buffer.revision(), || {
                        buffer.text()
                    });
                if let Some(blame) = self.annotations.files.get_mut(path) {
                    blame.follow(buffer.revision(), || format!("{}\n", buffer.text()));
                }
            }
        }
    }

    /// `]h` / `[h`: the cursor goes to the start of the next or previous changed block,
    /// wrapping around the file.
    pub(super) fn next_hunk(&mut self, forward: bool) {
        self.update_line_changes();
        let line = self.editor.cursor().pos.line;
        let Some(path) = self.editor.buffer().path() else {
            return;
        };
        let starts: Vec<usize> = self
            .line_changes
            .of(path)
            .iter()
            .map(|hunk| hunk.lines.start)
            .collect();
        let target = if forward {
            starts
                .iter()
                .find(|&&start| start > line)
                .or(starts.first())
        } else {
            starts
                .iter()
                .rev()
                .find(|&&start| start < line)
                .or(starts.last())
        };
        match target {
            Some(&start) => self.editor.go_to(Position::new(start, 0)),
            None => self
                .editor
                .show_message("No changes since the last commit".to_string()),
        }
    }

    /// `]H` / `[H`: the cursor goes to the start of the last or first changed block.
    pub(super) fn edge_hunk(&mut self, last: bool) {
        self.update_line_changes();
        let Some(path) = self.editor.buffer().path() else {
            return;
        };
        let hunks = self.line_changes.of(path);
        let edge = if last { hunks.last() } else { hunks.first() };
        match edge.map(|hunk| hunk.lines.start) {
            Some(start) => self.editor.go_to(Position::new(start, 0)),
            None => self
                .editor
                .show_message("No changes since the last commit".to_string()),
        }
    }

    /// `ih` needs the current file's changed lines, which the session works out.
    pub(super) fn hand_changed_lines(&mut self) {
        self.update_line_changes();
        let changed = self.editor.buffer().path().map_or_else(Vec::new, |path| {
            let hunks = self.line_changes.of(path).iter();
            let lines = hunks.map(|hunk| hunk.lines.clone());
            lines.filter(|lines| !lines.is_empty()).collect()
        });
        self.editor.set_changed_lines(changed);
    }

    /// `<Space>ghp`: the diff of the file, at the change under the cursor.
    pub(super) fn preview_hunk(&mut self) {
        let Some((path, title, base)) = self.edited_file_at_head("Diff") else {
            return;
        };
        let mut view = DiffView::new(&path, title, Right::Editor, &base, &self.edited_text());
        if view.show_change_at(self.editor.cursor().pos.line) {
            self.open_diff(view);
        } else {
            self.editor
                .show_message("No change at the cursor".to_string());
        }
    }

    /// The file being edited against the last commit: its full path, its title and its
    /// text at HEAD (empty when not committed yet). None, with the reason shown, otherwise.
    fn edited_file_at_head(&mut self, what: &str) -> Option<(PathBuf, String, String)> {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message(format!("{what}: not in a git repository"));
            return None;
        };
        let Some(path) = self
            .editor
            .buffer()
            .path()
            .and_then(|path| path.canonicalize().ok())
        else {
            self.editor
                .show_message(format!("{what}: the file isn't saved yet"));
            return None;
        };
        let Ok(relative) = path.strip_prefix(&root) else {
            self.editor
                .show_message(format!("{what}: the file is outside the repository"));
            return None;
        };
        let spec = format!("HEAD:{}", relative.to_string_lossy());
        let base = git::run(&root, &["show", &spec]).unwrap_or_default();
        let Ok(base) = String::from_utf8(base) else {
            self.editor
                .show_message(format!("{what}: Binary file: no text to compare"));
            return None;
        };
        let title = relative_name(&root, &path);
        Some((path, title, base))
    }

    /// The editor's text as git has files: with its final line break, which it keeps aside.
    pub(super) fn edited_text(&self) -> String {
        format!("{}\n", self.editor.buffer().text())
    }

    /// `<Space>gd`: the file being edited, unsaved edits and all, against the last commit.
    pub(super) fn open_file_diff(&mut self) {
        let Some((path, title, base)) = self.edited_file_at_head("Diff") else {
            return;
        };
        let view = DiffView::new(&path, title, Right::Editor, &base, &self.edited_text());
        self.open_diff(view);
    }

    /// `<Space>ghr` / `<Space>ghR`: the change under the cursor, or every change in the file,
    /// goes back to the last commit's text, as one edit that `u` undoes.
    pub(super) fn roll_back(&mut self, whole_file: bool) {
        let Some((_, _, base)) = self.edited_file_at_head("Roll back") else {
            return;
        };
        let current = self.edited_text();
        let rows = git::side_by_side(&base, &current);
        let blocks = git::change_blocks(&rows);
        let old: Vec<String> = base.lines().map(str::to_string).collect();
        if whole_file {
            if blocks.is_empty() {
                self.editor
                    .show_message("No changes since the last commit".to_string());
                return;
            }
            let line_count = self.editor.buffer().line_count();
            self.editor.replace_line_range(0..line_count, &old);
            return;
        }
        let line = self.editor.cursor().pos.line;
        // a deletion shows on the line before it (or on the first line)
        let under_cursor = blocks.iter().find(|block| {
            block.new.contains(&line)
                || (block.new.is_empty()
                    && (block.new.start == line + 1 || block.new.start == line))
        });
        match under_cursor {
            Some(block) => self
                .editor
                .replace_line_range(block.new.clone(), &old[block.old.clone()]),
            None => self
                .editor
                .show_message("No change at the cursor".to_string()),
        }
    }

    pub(super) fn open_diff(&mut self, view: DiffView) {
        self.diff_view = Some(view);
        self.focus_before_diff = self.focus;
        self.focus = Focus::Diff;
    }

    pub(super) fn diff_action(&mut self, action: DiffAction) {
        let Some(view) = &mut self.diff_view else {
            return;
        };
        match action {
            // the question's answer: x again does it, anything else doesn't
            _ if view.is_asking => {
                view.is_asking = false;
                if action == DiffAction::AskRollBack {
                    self.roll_back_in_diff();
                }
            }
            DiffAction::Next { forward } => {
                if !view.next(forward) {
                    self.editor
                        .show_message("No changes since the last commit".to_string());
                }
            }
            DiffAction::Side { right } => view.sideways.scroll(right),
            DiffAction::ToggleWhole => view.toggle_whole(),
            // on disk there is no undo
            DiffAction::AskRollBack
                if view.right == Right::WorkingTree && view.current_block().is_some() =>
            {
                view.is_asking = true;
            }
            DiffAction::AskRollBack => self.roll_back_in_diff(),
            DiffAction::HalfPage { down } => {
                let half_page = PREVIEW_SCROLL as isize;
                view.scroll_by(if down { half_page } else { -half_page });
            }
            DiffAction::ToEnd { bottom } => view.scroll_to_end(bottom),
            DiffAction::Change { forward } => {
                if !view.jump_to_change(forward) {
                    self.editor
                        .show_message("No changes since the last commit".to_string());
                }
            }
            DiffAction::RollBack => self.roll_back_in_diff(),
            DiffAction::Close => {
                self.diff_view = None;
                self.focus = self.focus_before_diff;
            }
        }
    }

    /// `>>` in the diff viewer: the current change goes back to the last commit's text in the
    /// editor, and the view shows the result.
    fn roll_back_in_diff(&mut self) {
        let Some(view) = &self.diff_view else {
            return;
        };
        if view.right == Right::Commit {
            self.editor
                .show_message("Roll back: this is a commit; history stays as it is".to_string());
            return;
        }
        let Some(block) = view.current_block() else {
            self.editor
                .show_message("Roll back: go to a change first (j)".to_string());
            return;
        };
        if view.right == Right::WorkingTree {
            self.roll_back_on_disk();
            return;
        }
        let lines = view.old_lines(block.old.clone()).to_vec();
        self.editor.replace_line_range(block.new.clone(), &lines);
        let current = self.edited_text();
        if let Some(view) = &mut self.diff_view {
            *view = view.with_current(&current);
        }
    }

    /// `>>` in the diff viewer opened from the Commit dialog: the current change goes back to
    /// the last commit's text in the file on disk; open tabs reload and the view follows.
    fn roll_back_on_disk(&mut self) {
        let Some(view) = &self.diff_view else {
            return;
        };
        let Some(block) = view.current_block().cloned() else {
            return;
        };
        let lines = view.old_lines(block.old.clone()).to_vec();
        let path = view.path.clone();
        // git works on files: the file's unsaved edits are saved first
        self.editor.save_file(&path, false);
        let current = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.editor.show_message(format!("Roll back: {error}"));
                return;
            }
        };
        if !view_shows(&self.diff_view, &current) {
            // saving (or another program) changed the file: show it as it is now
            if let Some(view) = &mut self.diff_view {
                *view = view.with_current(&current);
            }
            self.editor.show_message(
                "Roll back: the file changed; check the diff and press >> again".to_string(),
            );
            return;
        }
        let rolled_back = replace_lines(&current, block.new.clone(), &lines);
        if let Err(error) = std::fs::write(&path, &rolled_back) {
            self.editor.show_message(format!("Roll back: {error}"));
            return;
        }
        self.editor.reload_changed_files();
        if let Some(view) = &mut self.diff_view {
            *view = view.with_current(&rolled_back);
        }
        if let Some(root) = self.git_root().map(Path::to_path_buf) {
            self.commit.refresh_preview(&root, true);
            self.commit.count_in_background();
        }
    }
}

/// Whether the diff viewer shows `text` on its right side.
fn view_shows(view: &Option<DiffView>, text: &str) -> bool {
    view.as_ref().is_some_and(|view| view.shows(text))
}

/// `text` with lines `range` replaced by `lines`, keeping its line endings (`\r\n` or `\n`)
/// and whether it ends with one.
pub(super) fn replace_lines(text: &str, range: std::ops::Range<usize>, lines: &[String]) -> String {
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut all: Vec<&str> = text.lines().collect();
    all.splice(range, lines.iter().map(String::as_str));
    let mut joined = all.join(ending);
    if !joined.is_empty() && (text.ends_with('\n') || text.is_empty()) {
        joined.push_str(ending);
    }
    joined
}
