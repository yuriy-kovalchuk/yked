use crate::editor::Direction;
use crate::git::remote::Operation;
use crate::vim::{Mode, Motion, Operator, TextObject};

/// What the Project tool window's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectAction {
    Down,
    Up,
    First,
    Last,
    /// `l`: opens a file, expands a folder, or steps into an open one.
    Open,
    /// Enter: opens a file, or opens or closes a folder.
    Toggle,
    /// `h`: closes a folder, or steps out to the one holding the selection.
    Close,
    /// `q`: hides the tool window.
    Hide,
    /// `<C-v>` / `<C-s>`: opens a file in a new window beside / below the focused one.
    OpenInSplit {
        vertical: bool,
    },
    /// `a`: a new file, or folder (a name ending in `/`), where the selection is.
    Add,
    /// `r`: renames the selected file or folder.
    Rename,
    /// `d`: deletes the selected file or folder, once confirmed.
    Delete,
    /// `y`: copies the selected file or folder, until pasted or copied over.
    Copy,
    /// `x`: cuts the selected file or folder, to move it on paste.
    Cut,
    /// `p`: pastes what `y` copied or `x` cut into the selected folder, or beside the
    /// selected file.
    Paste,
    /// `u`: reads the folders again.
    Refresh,
    /// `H`: hidden files (`.env`, `.config/`) shown and searched, or not.
    ToggleHidden,
    /// `I`: files git ignores (`target/`, `*.log`) shown and searched, or not.
    ToggleIgnored,
}

/// What the Commit tool window's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitAction {
    Down,
    Up,
    /// `<Space>`: ticks or unticks the selected file; on a folder title: every file under
    /// it in that group.
    Toggle,
    /// `<CR>` / `l`: opens the selected file in the editor; on a folder title: opens or
    /// closes it.
    Open,
    /// `<Tab>` / `i`: keys go to the message.
    EditMessage,
    /// `<Tab>` in the message, or `<Esc>` in its Normal mode: back to the file list.
    LeaveMessage,
    /// `h`: on an open folder title, closes it; on a file or a closed title, selects the
    /// folder title above it.
    CloseOrUp,
    /// `<C-a>` / `A`: Amend on or off.
    ToggleAmend,
    /// `<C-c>` / `c`: commits the ticked files.
    Commit,
    /// `<C-p>` / `P`: commits the ticked files, then pushes.
    CommitAndPush,
    /// `<CR>`: the selected file in the side-by-side diff viewer; on a folder title: opens
    /// or closes it.
    ShowDiff,
    /// `d`: the selected file back to the last commit, once confirmed.
    RollBack,
    /// `]c` / `[c`: the next or previous change of the previewed file becomes current.
    Chunk {
        forward: bool,
    },
    /// `x`: the current change in or out of the commit (a partial commit of the file).
    ToggleChunk,
    /// `J` / `K`: the next or previous changed line of the previewed file becomes current.
    Line {
        forward: bool,
    },
    /// `X`: just the current line in or out of the commit.
    ToggleLine,
    /// `<C-d>` / `<C-u>`: scrolls the diff preview half a page down or up.
    ScrollPreview {
        down: bool,
    },
    /// `q` / `<Esc>`: closes the dialog, keeping ticks and message.
    Close,
}

/// What the Git panel's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitAction {
    /// `j` / `k`, in the focused pane.
    Move { down: bool },
    /// `<C-d>` / `<C-u>`.
    HalfPage { down: bool },
    /// `gg` / `G`.
    ToEnd { bottom: bool },
    /// `<Tab>`: Branches, Log, Files.
    NextPane,
    /// `<CR>`: a branch's actions, a commit's files, a file's diff.
    Open,
    /// `/`: typing filters the log.
    Filter,
    /// `<Space>` on a branch or tag: the log shows only its commits (again: every branch).
    FilterBranch,
    /// `t` on a commit: give it a tag; its name is typed in the Branches popup.
    TagCommit,
    /// `P`: send the branch over what is on the remote, after asking.
    ForcePush,
    /// `<CR>` / `<Esc>` while filtering: keep the filter, or clear it.
    StopFilter { is_kept: bool },
    /// `<BS>` while filtering.
    Backspace,
    /// Left / Right / Home / End while filtering: the cursor in the filter, `chars` at a
    /// time (Home / End as the two extremes).
    MoveCursor { chars: isize },
    /// `q` / `<Esc>`.
    Close,
}

/// What keys do in a Markdown preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    /// `hjkl` and the arrows.
    Move(Direction),
    /// `v` / `V`: select chars or lines (again: stop).
    Select { linewise: bool },
    /// `y`: copy the selection.
    Yank,
    /// `<Esc>`: no selection.
    Cancel,
}

/// What the side-by-side diff viewer's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffAction {
    /// `j` / `k`: a row down or up.
    Scroll { down: bool },
    /// `<C-d>` / `<C-u>`: half a page down or up.
    HalfPage { down: bool },
    /// `gg` / `G`.
    ToEnd { bottom: bool },
    /// `]c` / `[c`, `]h` / `[h`: the next or previous changed block.
    Change { forward: bool },
    /// `>>` / `do`: the current change goes back to the last commit's text.
    RollBack,
    /// `q` / `<Esc>`.
    Close,
}

/// What the merge window's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeAction {
    /// `>>` / `<<`: the current change takes yours or theirs (both, after both).
    Take { yours: bool },
    /// `x`: neither side.
    Ignore,
    /// `]c` / `[c`.
    Change { forward: bool },
    /// `j` / `k`.
    Scroll { down: bool },
    /// `<C-d>` / `<C-u>`.
    HalfPage { down: bool },
    /// `gg` / `G`.
    ToEnd { bottom: bool },
    /// `<C-s>`: the result becomes the file's resolution.
    Save,
    /// `q` / `<Esc>`: back to the Conflicts dialog, nothing saved.
    Close,
}

/// What a popup's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupAction {
    Down,
    Up,
    Open,
    Close,
    Backspace,
    DeleteWord,
    Clear,
    /// Left / Right move the popup input's cursor by `chars`; Home / End come in as the
    /// two extremes (isize::MIN / isize::MAX).
    MoveCursor {
        chars: isize,
    },
    /// Find in Files' Cc, W and .* buttons.
    ToggleMatchCase,
    ToggleWholeWords,
    ToggleRegex,
    /// Find in Files' scope: the whole project or the active file's folder.
    ToggleDirectory,
    /// Tab: Search Everywhere's other tab, or Replace in Files' other input.
    NextTab,
    ReplaceSelected,
    ReplaceAll,
}

/// Vim's scrolling keys, in the active window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// `Ctrl+D` / `Ctrl+U`: half a window (a count: that many lines), the cursor moving as far.
    HalfPage {
        down: bool,
    },
    /// `Ctrl+F` / `Ctrl+B`: a window less two lines (a count: that many times).
    Page {
        down: bool,
    },
    /// `Ctrl+E` / `Ctrl+Y`: the view a line (a count: that many), the cursor kept on screen.
    Line {
        down: bool,
    },
    /// `zt` / `zz` / `zb`: the cursor's line (a count: that line) at the top, middle or
    /// bottom of the window.
    CursorToTop,
    CursorToMiddle,
    CursorToBottom,
}

/// Everything the editor can be asked to do. Keys map to these; the editor carries them out.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Move {
        motion: Motion,
        count: Option<usize>,
    },
    SetMode(Mode),
    /// Typed text; goes into the buffer, or the command line in Command mode.
    InsertChar(char),
    InsertNewline,
    /// The Tab key: spaces up to the next tab stop.
    InsertTab,
    /// Text pasted into the terminal, all at once and without autoindent.
    Paste(String),
    /// `o`/`O`: a new line below or above, with the current line's indent, in Insert mode.
    OpenLine {
        above: bool,
    },
    /// `J`: `count` lines (at least two) become one; in Visual mode, the selected lines.
    JoinLines {
        count: Option<usize>,
    },
    /// `~`: swaps the case of `count` chars and moves past them; in Visual mode, the selection.
    ToggleCase {
        count: Option<usize>,
    },
    /// `r{char}`: `count` chars become `ch`; in Visual mode, every selected char.
    ReplaceChar {
        ch: char,
        count: Option<usize>,
    },
    DeleteBackward,
    /// The char under the cursor; in Insert mode the line break counts as one.
    DeleteForward,
    /// An operator over the text a motion moves across (`dw`, `c$`, `x` = `dl`).
    Operate {
        operator: Operator,
        motion: Motion,
        count: Option<usize>,
        register: Option<char>,
    },
    /// An operator over `count` whole lines from the cursor's (`dd`, `3yy`).
    OperateLines {
        operator: Operator,
        count: Option<usize>,
        register: Option<char>,
    },
    /// An operator over a text object (`diw`, `ci(`).
    OperateTextObject {
        operator: Operator,
        object: TextObject,
        around: bool,
        count: Option<usize>,
        register: Option<char>,
    },
    /// In Visual mode: select a text object (`viw`, `vip`).
    SelectTextObject {
        object: TextObject,
        around: bool,
        count: Option<usize>,
    },
    /// An operator over the Visual selection; `linewise` takes its whole lines (`D`, `Y`).
    OperateSelection {
        operator: Operator,
        register: Option<char>,
        linewise: bool,
    },
    /// `p`/`P`; in Visual mode it replaces the selection.
    Put {
        before: bool,
        count: Option<usize>,
        register: Option<char>,
    },
    /// `o` in Visual mode: the cursor jumps to the other end of the selection.
    SwapSelectionEnds,
    NextTab,
    PreviousTab,
    /// `<Tab>` on a Markdown file: its rendered page instead of its text, or the text again;
    /// on any other file it is `Ctrl+I`, as terminals send the same key for both.
    TogglePreview,
    /// Keys in a Markdown preview.
    Preview(PreviewAction),
    /// `<C-w>v` / `<C-w>s`: a new window on the same file, beside or below this one.
    SplitWindow {
        vertical: bool,
    },
    /// `<C-w>c`: closes the window; its tabs join the window that takes focus.
    CloseWindow,
    /// `<C-w>o`: closes every other window.
    OnlyWindow,
    /// `<C-w>h` ... `<C-h>` ...: the window in that direction (`<C-h>` at the leftmost goes
    /// on to the Project tool window).
    FocusWindow(Direction),
    /// `<C-w>w`: the next window, wrapping around.
    NextWindow,
    /// `<C-w>+` / `<C-w>-` (taller, shorter), `<C-w>>` / `<C-w><` (wider, narrower), and
    /// LazyVim's `<C-Up>` ... `<C-Right>`: the window grows by `cells` (shrinks when
    /// negative), across (`vertical`) or down.
    ResizeWindow {
        vertical: bool,
        cells: i16,
    },
    /// `<C-w>=`: every window the same size again.
    EqualizeWindows,
    /// `]h` / `[h`: the next or previous block of lines changed since the last commit
    /// (the session carries it out; it knows the changes).
    NextHunk {
        forward: bool,
    },
    /// Keys in the Project tool window; the session carries these out.
    Project(ProjectAction),
    /// Shows and focuses the Project tool window, or hides it when it has focus.
    ToggleProject,
    /// Keys in the Commit dialog; the session carries these out.
    Commit(CommitAction),
    /// `<Space>gc`, `c` in the Git panel: opens the Commit dialog, or closes it.
    ToggleCommit,
    /// `<Space>gd`: the current file against the last commit, side by side.
    OpenDiff,
    /// `<Space>gb`, or a click on the branch: the Git Branches popup.
    OpenBranches,
    /// `<Space>gu` Update Project, `<Space>gp` Push: in the background.
    Remote(Operation),
    /// `<Space>gm`: the Conflicts dialog.
    OpenConflicts,
    /// `<Space>gg`: the Git panel; `<Space>gf`: the current file's history in it.
    OpenGit {
        is_file_history: bool,
    },
    /// Keys in the Git panel; the session carries these out.
    Git(GitAction),
    /// `<Space>ghB`: who last changed each line, beside the line numbers (again: hide it);
    /// `<Space>ghb`: the commit of the cursor's line, in the message line.
    Blame {
        is_whole_file: bool,
    },
    /// Keys in the merge window; the session carries these out.
    Merge(MergeAction),
    /// Keys in the diff viewer; the session carries these out.
    Diff(DiffAction),
    /// `gx` / `<CR>` on a Markdown preview: follows the link at the cursor (the session
    /// carries it out: it opens files and the browser).
    FollowLink,
    /// `<Space>ghr` / `<Space>ghR`: the change under the cursor, or the whole file, goes back
    /// to the last commit's text (the session carries it out).
    RollBack {
        whole_file: bool,
    },
    FocusEditor,
    /// After `/pattern<CR>` (or `?`): the pattern `n` and the motion that follows look for.
    /// An empty pattern keeps the last one, as `//` does in vim.
    SetSearch {
        pattern: String,
        forward: bool,
    },
    /// `*` / `#`: searches for the whole word under the cursor.
    SearchWordUnderCursor {
        forward: bool,
    },
    /// Esc in Normal mode and `:noh`: match highlighting off until the next search.
    ClearSearchHighlight,
    /// Opens `:help`.
    OpenHelp,
    /// Opens Search Everywhere on the project's files.
    OpenSearch,
    /// Opens Find in Files: text search across the project.
    OpenFindInFiles,
    /// Opens Replace in Files: Find in Files with a replacement.
    OpenReplaceInFiles,
    /// Keys in a popup (Search Everywhere, Find in Files); the session carries these out.
    Popup(PopupAction),
    Undo,
    Redo,
    /// `.`: carried out by the session, which has the keys of the last change.
    RepeatChange {
        count: Option<usize>,
    },
    Save,
    /// Runs the `:` command typed on the command line.
    ExecuteCommandLine,
    /// Shows a message in the status bar.
    Notify(&'static str),
    /// `Ctrl+O`: back to where the last jump came from.
    JumpBack,
    /// `Ctrl+I` (and `<Tab>` on a file that isn't Markdown): forward again after `Ctrl+O`.
    JumpForward,
    /// Scrolls the active window.
    Scroll {
        scroll: Scroll,
        count: Option<usize>,
    },
    /// Ctrl+Z and `:suspend`: hands the terminal back to the shell until `fg`.
    Suspend,
}
