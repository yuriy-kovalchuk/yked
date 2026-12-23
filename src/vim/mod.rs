//! Vim behaviour: modes, motions, operators, registers and the default key bindings.
//!
//! Adding a motion: a `Motion` variant, its arm in `Motion::apply` and `Motion::kind` (complex
//! ones get a file in `motion/`), a binding in `bindings.rs`, and test rows.

mod bindings;
pub mod comment;
pub mod ex;
pub mod format;
pub mod indent;
mod motion;
pub mod number;
mod operator;
pub mod register;
mod scan;
pub mod search;
mod text_object;

pub use bindings::{LEADER, default_keymap};
pub use motion::{Find, FindKind, Motion, MotionContext, WordKind, first_non_blank, word_class};
pub use operator::{Operator, Range};
pub use text_object::{BracketKind, QuoteKind, TextObject};

use crate::text::Buffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    /// Typing over the text (`R`): each char typed takes the place of the one under the
    /// cursor.
    Replace,
    /// Typing a `:` command on the bottom line.
    Command,
    /// Selecting chars (`v`).
    Visual,
    /// Selecting whole lines (`V`).
    VisualLine,
    /// Selecting a rectangle (`Ctrl+V`).
    VisualBlock,
    /// Only a keymap layer: the keys typed after an operator (`iw` in `diw`). The editor
    /// itself is never in this mode.
    OperatorPending,
    /// The keymap layer of the Project tool window, while it has focus.
    ProjectTree,
    /// The keymap layer of the Search Everywhere and Replace in Files popups: typed text goes
    /// into the query.
    Popup,
    /// The keymap layer of the Commit tool window's file list.
    CommitFiles,
    /// The keymap layer of the Commit window's diff.
    CommitDiff,
    /// The keymap layer of the Commit tool window's message: typed text goes into it.
    CommitMessage,
    /// The keymap layer of the side-by-side diff viewer.
    DiffView,
    /// The keymap layer of the three-pane merge window.
    MergeView,
    /// The keymap layer of the Git panel.
    GitPanel,
    /// The keymap layer of the Git panel's log filter: typed text goes into it.
    GitFilter,
    /// The keymap layer of a Markdown preview, while the editor is in Normal mode.
    MarkdownPreview,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERT",
            Mode::Replace => "REPLACE",
            Mode::Command => "COMMAND",
            Mode::Visual => "VISUAL",
            Mode::VisualLine => "V-LINE",
            Mode::VisualBlock => "V-BLOCK",
            Mode::OperatorPending => "O-PENDING",
            Mode::ProjectTree => "PROJECT",
            Mode::Popup => "SEARCH",
            Mode::CommitFiles => "COMMIT",
            Mode::CommitDiff => "CHANGES",
            Mode::CommitMessage => "MESSAGE",
            Mode::DiffView => "DIFF",
            Mode::MergeView => "MERGE",
            Mode::GitPanel => "GIT",
            Mode::GitFilter => "FILTER",
            Mode::MarkdownPreview => "PREVIEW",
        }
    }

    pub fn is_visual(self) -> bool {
        matches!(self, Mode::Visual | Mode::VisualLine | Mode::VisualBlock)
    }

    /// Whether digits typed before a command are a count (in Insert mode they are text).
    pub fn takes_count(self) -> bool {
        matches!(
            self,
            Mode::Normal
                | Mode::Visual
                | Mode::VisualLine
                | Mode::VisualBlock
                | Mode::ProjectTree
                | Mode::CommitFiles
                | Mode::CommitDiff
                | Mode::DiffView
                | Mode::MergeView
                | Mode::GitPanel
                | Mode::MarkdownPreview
        )
    }

    /// Whether unbound printable keys are typed as text.
    pub fn types_text(self) -> bool {
        matches!(
            self,
            Mode::Insert
                | Mode::Replace
                | Mode::Command
                | Mode::Popup
                | Mode::CommitMessage
                | Mode::GitFilter
        )
    }

    /// Whether keys type into the buffer: Insert and Replace mode, which end the same way.
    pub fn is_typing(self) -> bool {
        matches!(self, Mode::Insert | Mode::Replace)
    }

    /// Insert and Replace mode can sit after the last char of a line; other modes stay on
    /// a char.
    fn allows_cursor_past_end(self) -> bool {
        self.is_typing()
    }
}

/// The rightmost column the cursor may occupy on `line` in `mode`.
pub fn last_col(buffer: &Buffer, line: usize, mode: Mode) -> usize {
    let len = buffer.line_len(line);
    if mode.allows_cursor_past_end() {
        len
    } else {
        len.saturating_sub(1)
    }
}
