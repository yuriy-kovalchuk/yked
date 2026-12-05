//! LazyVim's flash: `s` labels every match on screen of what is typed next, and a label jumps
//! there; `S` labels the syntax nodes around the cursor, and a label selects one. Both work
//! after an operator too (`ds{label}`, `yS{label}`).

use ratatui::crossterm::event::KeyCode;

use super::Editor;
use crate::input::Key;
use crate::text::Position;
use crate::vim::{Mode, Motion, Operator, Range};

/// The labels, in the order the nearest targets get them (flash's own).
const LABELS: &str = "asdfghjklqwertyuiopzxcvbnm";

/// What the labels are on while they show.
#[derive(Debug, Clone, Default)]
pub struct JumpLabels {
    /// What was typed after `s`; empty for `S`.
    pub pattern: String,
    /// `S`: the targets are syntax nodes, and a label selects one.
    pub nodes: bool,
    pub targets: Vec<Target>,
    /// The operator waiting for the jump, and its register.
    pending: Option<(Operator, Option<char>)>,
}

/// A labelled place: from `start` to `end` (exclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub start: Position,
    pub end: Position,
    pub label: char,
}

impl Editor {
    /// The labels shown, while the editor waits for one.
    pub fn jump_labels(&self) -> Option<&JumpLabels> {
        self.jump_labels.as_ref()
    }

    /// `s` / `S` (`nodes`), after `operator` if one waits.
    pub(super) fn start_jump_labels(
        &mut self,
        nodes: bool,
        pending: Option<(Operator, Option<char>)>,
    ) {
        let mut labels = JumpLabels {
            nodes,
            pending,
            ..JumpLabels::default()
        };
        if nodes {
            let spans = self.doc.nodes_around(self.view.cursor.pos);
            if spans.is_empty() {
                self.status = Some("No syntax tree for this file".to_string());
                return;
            }
            labels.targets = spans
                .into_iter()
                .zip(LABELS.chars())
                .map(|((start, end), label)| Target { start, end, label })
                .collect();
        }
        self.jump_labels = Some(labels);
    }

    /// A key while labels show: a label jumps, other chars narrow the matches, `<BS>` takes one
    /// back, `<CR>` jumps to the nearest, `<Esc>` gives up.
    pub(super) fn jump_label_key(&mut self, key: Key) {
        let Some(labels) = &mut self.jump_labels else {
            return;
        };
        match key.code {
            KeyCode::Enter => {
                let first = labels.targets.first().copied();
                match first {
                    Some(target) => self.jump_to_target(target),
                    None => self.jump_labels = None,
                }
            }
            KeyCode::Backspace if !labels.nodes => {
                labels.pattern.pop();
                self.label_matches();
            }
            KeyCode::Char(c) if key.modifiers.is_empty() => {
                if let Some(&target) = labels.targets.iter().find(|target| target.label == c) {
                    self.jump_to_target(target);
                } else if !labels.nodes {
                    labels.pattern.push(c);
                    self.label_matches();
                    // nothing matches what was typed: flash ends
                    if self
                        .jump_labels
                        .as_ref()
                        .is_some_and(|labels| labels.targets.is_empty())
                    {
                        self.jump_labels = None;
                    }
                }
            }
            _ => self.jump_labels = None,
        }
    }

    /// The pattern's matches in the window, the nearest first, each with a label that can't
    /// be the next char of any of them (so typing goes on narrowing).
    fn label_matches(&mut self) {
        let cursor = self.view.cursor.pos;
        let (top, bottom) = self.window_lines();
        let folds = self.view.folds.clone();
        let Some(labels) = &mut self.jump_labels else {
            return;
        };
        labels.targets.clear();
        if labels.pattern.is_empty() {
            return;
        }
        // smart case, as LazyVim's search
        let ignore_case = !labels.pattern.chars().any(char::is_uppercase);
        let fold = |c: char| {
            if ignore_case {
                c.to_ascii_lowercase()
            } else {
                c
            }
        };
        let pattern: Vec<char> = labels.pattern.chars().map(fold).collect();
        let mut found = Vec::new();
        let mut next_chars = Vec::new();
        for line in top..=bottom.min(self.doc.buffer.last_line()) {
            // a closed fold shows its first line only
            if folds.around(line).is_some_and(|(start, _)| start != line) {
                continue;
            }
            let text: Vec<char> = self.doc.buffer.line(line).chars().map(fold).collect();
            for col in 0..text.len() {
                if text[col..].starts_with(&pattern) {
                    let start = Position::new(line, col);
                    let end = Position::new(line, col + pattern.len());
                    if start != cursor {
                        found.push((start, end));
                    }
                    if let Some(&next) = text.get(col + pattern.len()) {
                        next_chars.push(next.to_ascii_lowercase());
                    }
                }
            }
        }
        found.sort_by_key(|(start, _)| {
            (
                start.line.abs_diff(cursor.line),
                start.col.abs_diff(cursor.col),
            )
        });
        let free = LABELS.chars().filter(|label| !next_chars.contains(label));
        labels.targets = found
            .into_iter()
            .zip(free)
            .map(|((start, end), label)| Target { start, end, label })
            .collect();
    }

    /// The label's target: the cursor goes there, or the waiting operator acts up to it; a
    /// syntax node is selected, or the operator acts on it.
    fn jump_to_target(&mut self, target: Target) {
        let Some(labels) = self.jump_labels.take() else {
            return;
        };
        match (labels.nodes, labels.pending) {
            (false, None) => self.move_cursor(Motion::JumpTo(target.start), None),
            (false, Some((operator, register))) => {
                self.operate_motion(operator, Motion::JumpTo(target.start), None, register);
            }
            (true, None) => {
                if !self.mode.is_visual() {
                    self.set_mode(Mode::Visual);
                }
                self.view.anchor = target.start;
                let last = self
                    .doc
                    .buffer
                    .position_of(self.doc.buffer.char_index(target.end) - 1);
                self.place_cursor(last);
            }
            (true, Some((operator, register))) => {
                let range = Range::Chars {
                    start: target.start,
                    end: target.end,
                };
                self.operate(operator, range, register, target.start);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, type_keys};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn s_labels_the_matches_of_what_is_typed_and_a_label_jumps_there() {
        // the nearest match gets `a`; `s` would continue "fo" to "foo", so it isn't a label
        let editor = editor_after(Buffer::from_text("foo fox\nfoo"), "sfo");
        let labels = editor.jump_labels().expect("labels show");
        let shown: Vec<_> = labels
            .targets
            .iter()
            .map(|target| (target.start.line, target.start.col, target.label))
            .collect();
        assert_eq!(shown, [(0, 4, 'a'), (1, 0, 's')]);
        assert_normal(&[
            ("|foo fox\nfoo", "sfoa", "foo |fox\nfoo"),
            ("|foo fox\nfoo", "sfos", "foo fox\n|foo"),
            ("|foo fox\nfoo", "sfox<CR>", "foo |fox\nfoo"),
            // nothing matches: no jump
            ("|foo", "szz", "|foo"),
            ("|foo fox", "sfo<Esc>", "|foo fox"),
            // after an operator: up to the target, as d/pattern
            ("|foo fox", "dsfoa", "|fox"),
        ]);
        assert_eq!(
            type_keys("|ab ab", "vsaba"),
            ("ab |ab".to_string(), Mode::Visual)
        );
    }

    /// The marked text and mode after typing `keys` into `text` in a Rust file.
    fn in_rust(text: &str, keys: &str) -> (String, Mode) {
        let (mut buffer, pos) = crate::testing::parse_marked(text);
        buffer.set_path(std::path::PathBuf::from("x.rs"));
        let mut session =
            crate::session::Session::new(crate::editor::Editor::with_cursor(buffer, pos));
        session.press(keys);
        let editor = session.editor();
        (
            crate::testing::marked(editor.buffer(), editor.cursor().pos),
            editor.mode(),
        )
    }

    #[test]
    fn capital_s_labels_the_syntax_nodes_around_the_cursor() {
        // a: `a`, s: `(a, b)`, d: `f(a, b)`, f: the statement
        let (_, mode) = in_rust("f(|a, b);", "Ss");
        assert_eq!(mode, Mode::Visual);
        let editor = {
            let (mut buffer, pos) = crate::testing::parse_marked("f(|a, b);");
            buffer.set_path(std::path::PathBuf::from("x.rs"));
            let mut session =
                crate::session::Session::new(crate::editor::Editor::with_cursor(buffer, pos));
            session.press("Ss");
            session.into_editor()
        };
        let selection = editor.selection().expect("a selection");
        assert_eq!(
            selection,
            crate::vim::Range::Chars {
                start: crate::text::Position::new(0, 1),
                end: crate::text::Position::new(0, 7),
            }
        );
        assert_eq!(
            in_rust("f(|a, b);", "dSs"),
            ("f|;".to_string(), Mode::Normal)
        );
        assert_eq!(
            in_rust("f(|a, b);", "dSd"),
            ("|;".to_string(), Mode::Normal)
        );
        // no grammar: nothing to label
        let editor = editor_after(Buffer::from_text("a"), "S");
        assert!(editor.jump_labels().is_none());
        assert_eq!(editor.status(), Some("No syntax tree for this file"));
    }
}
