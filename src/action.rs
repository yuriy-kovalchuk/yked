//! What a key can ask for. `Action` is the editor's; the windows each have their own
//! (`ProjectAction`, `PopupAction`, `CommitAction`, `GitAction`, `MergeAction`, `DiffAction`,
//! `PreviewAction`).

use crate::commit::Pane;
use crate::editor::Direction;
use crate::git::remote::Operation;
use crate::input::Key;
use crate::merge_view::Resolution;
use crate::vim::ex::ExCommand;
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
    /// `<Space>`: ticks or unticks the file or folder, or in the diff the change or line.
    Toggle,
    /// `a`: every file of the group, changes or new files.
    ToggleGroup,
    /// `l`: opens the selected file in the editor; on a folder: opens or closes it.
    Open,
    /// `h`: closes an open folder; on a file or a closed one: selects the folder above.
    CloseOrUp,
    /// `<Tab>`: the files, the diff, the message.
    NextPane,
    /// `i`: to the message; `<Esc>` in its Normal mode: to the files.
    Focus(Pane),
    /// `v` in the diff: line by line, or whole changes.
    ToggleByLine,
    /// `<Esc>` in the diff.
    Back,
    /// `<C-a>` / `A`: Amend on or off.
    ToggleAmend,
    /// `<C-c>` / `c`: commits the ticked files.
    Commit,
    /// `<C-p>` / `P`: commits the ticked files, then pushes.
    CommitAndPush,
    /// `<CR>`: the selected file in the side-by-side diff viewer; on a folder: opens or
    /// closes it.
    ShowDiff,
    /// `d`: the selected file back to the last commit, once confirmed.
    RollBack,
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
    /// `<Tab>`: Branches, Log, Files, Diff.
    NextPane,
    /// `<CR>`: only a branch's commits (again: all), a commit's files, a file's diff.
    Open,
    /// `<Space>`: what can be done with the branch, tag, remote or commit.
    Actions,
    /// `l` / `h` among the files: opens a folder, closes it or goes to the one above.
    Fold { open: bool },
    /// `n`: a new branch, tag or remote, as the group the selection is in; from a commit, a
    /// branch.
    New,
    /// `/`: typing filters the log.
    Filter,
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
    /// `<Esc>`: from the diff to the files, from those to the log; there it closes.
    Back,
    /// `q`.
    Close,
}

/// What keys do in a Markdown preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    /// `hjkl` and the arrows.
    Move(Direction),
    /// `v` / `V`: select chars or lines (again: stop).
    Select { linewise: bool },
    /// `y`: copy the selection, or the code block at the cursor when there is none.
    Yank,
    /// `<Esc>`: no selection.
    Cancel,
}

/// What the side-by-side diff viewer's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffAction {
    /// `j` / `k`: the next or previous change, through a tall one first.
    Next { forward: bool },
    /// `h` / `l`: long lines to the right or left.
    Side { right: bool },
    /// `z`: every line, or long unchanged stretches folded.
    ToggleWhole,
    /// `<C-d>` / `<C-u>`: half a page down or up.
    HalfPage { down: bool },
    /// `gg` / `G`.
    ToEnd { bottom: bool },
    /// `]c` / `[c`, `]h` / `[h`: the next or previous changed block.
    Change { forward: bool },
    /// `>>` / `do`: the current change goes back to the last commit's text.
    RollBack,
    /// `x`: the same, asking first when it would change the file on disk.
    AskRollBack,
    /// `q` / `<Esc>`.
    Close,
}

/// What the merge window's keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeAction {
    /// `>>` / `<<`: the current change takes yours or theirs (both, after both).
    Take { yours: bool },
    /// `y` / `t` / `b` / `x`: yours, theirs, both or neither.
    Choose(Resolution),
    /// `u`: the last choice is taken back.
    Undo,
    /// `j` / `k`, `]c` / `[c`.
    Change { forward: bool },
    /// `h` / `l`: long lines to the right or left.
    Side { right: bool },
    /// `<C-d>` / `<C-u>`.
    HalfPage { down: bool },
    /// `gg` / `G`.
    ToEnd { bottom: bool },
    /// `<C-s>`: the result becomes the file's resolution.
    Save,
    /// `<CR>`: saves too, or answers that leaving is meant.
    Confirm,
    /// `q` / `<Esc>`: back to the Conflicts dialog, nothing saved; asks when choices were made.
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
    /// The text search's Cc, W and .* buttons.
    ToggleMatchCase,
    ToggleWholeWords,
    ToggleRegex,
    /// The text search's scope: the whole project or the active file's folder.
    ToggleDirectory,
    /// Tab: Search Everywhere's other tab, or Replace in Files' other input.
    NextTab,
    ReplaceSelected,
    ReplaceAll,
}

/// What a fold key does, at the cursor's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldCommand {
    /// `za`: open the closed fold, or close the open one.
    Toggle,
    /// `zo`: open the closed fold (one level).
    Open,
    /// `zO`: open the closed fold and every fold inside it.
    OpenRecursive,
    /// `zv`: open every fold the cursor is in, so its line shows.
    OpenAround,
    /// `zc`: close the innermost open fold.
    Close,
    /// `zR` / `zM`: open / close every fold.
    OpenAll,
    CloseAll,
    /// `zj` / `zk`: to the next fold's first line / the previous fold's last.
    NextStart,
    PreviousEnd,
    /// `[z` / `]z`: to the first / last line of the fold the cursor is in.
    CurrentStart,
    CurrentEnd,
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

/// Where `p` / `P` leave the cursor and how they indent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutStyle {
    /// `p` / `P`: on the pasted text.
    Plain,
    /// `gp` / `gP`: just after the pasted text.
    CursorAfter,
    /// `]p` / `[p`: whole lines take the cursor line's indent.
    MatchIndent,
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
    /// `Ctrl+W` in INSERT mode: the word before the cursor goes, not past where typing began.
    DeleteWordBefore,
    /// `Ctrl+U` in INSERT mode: back to where typing began, the indent or the line's start.
    DeleteLineBefore,
    /// `Ctrl+R {reg}` in INSERT mode: the register's text typed in.
    InsertRegister(char),
    /// `Ctrl+O` in INSERT mode: one NORMAL mode command, then back to typing.
    InsertModeCommand,
    /// The Tab key: spaces up to the next tab stop.
    InsertTab,
    /// Text pasted into the terminal, all at once and without autoindent.
    Paste(String),
    /// `o`/`O`: a new line below or above, with the current line's indent, in Insert mode.
    OpenLine {
        above: bool,
    },
    /// `J`: `count` lines (at least two) become one; in Visual mode, the selected lines.
    /// `gJ` (`spaces` false) joins them as they are, adding and removing no spaces.
    JoinLines {
        count: Option<usize>,
        spaces: bool,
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
        style: PutStyle,
    },
    /// `Ctrl+A` / `Ctrl+X`: adds `delta` to the number at or after the cursor; in Visual
    /// mode, to the first number of each selected line (`progressive`, `g Ctrl+A`: `delta`
    /// times the line's place in the selection).
    AddToNumber {
        delta: i64,
        progressive: bool,
    },
    /// `gv`: the last Visual selection again.
    SelectLastSelection,
    /// `gi`: INSERT mode where it was last left.
    InsertWhereLeft,
    /// `g;` / `g,`: to an older / newer place in the list of changes.
    ChangeListJump {
        older: bool,
    },
    /// `Ctrl+^`: back to the file this window showed before this one.
    AlternateFile,
    /// `m{mark}`: remembers the cursor's place as `mark`.
    SetMark(char),
    /// `gx`: opens the web address under the cursor in the browser (the session carries
    /// it out).
    OpenUrlUnderCursor,
    /// `gf`: opens the file whose name is under the cursor (the session carries it out).
    OpenFileUnderCursor,
    /// A `:` command given by a key (`ZZ` is `:x`, `ZQ` is `:q!`).
    Command(ExCommand),
    /// `o` in Visual mode: the cursor jumps to the other end of the selection.
    SwapSelectionEnds,
    /// `O` in Visual block mode: the cursor goes to the other corner on its line.
    SwapBlockCorner,
    /// `I` / `A` (`append`) in Visual block mode: typing at the block's left edge / after
    /// its right edge, on each of its lines.
    BlockInsert {
        append: bool,
    },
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
    /// `<leader>uW`: an indent's spaces and tabs shown as `·` and `→`, or hidden again.
    ToggleWhitespace,
    /// `<leader>uL`: line numbers relative to the cursor's line, or counted from the top.
    ToggleRelativeNumbers,
    /// `<leader>up`: brackets and quotes typed in pairs, or one at a time.
    ToggleAutoPairs,
    /// `Alt+J` / `Alt+K` (`down` false): the cursor's line, or the selected lines, swap with
    /// the line below / above, and are indented again.
    MoveLines {
        down: bool,
    },
    /// The command palette's: the spaces and tabs at the end of every line go.
    TrimTrailingSpaces,
    /// `gco` / `gcO` (`above`): a new comment line below / above, typing after its marker.
    AddCommentLine {
        above: bool,
    },
    /// `<leader>bo`: closes the window's other tabs (keeping those with unsaved changes).
    CloseOtherTabs,
    /// A key while `s` / `S` labels show: a label, more of the pattern, `<CR>` or `<Esc>`.
    JumpLabelKey(Key),
    /// A key while `:s/…/…/c` asks about a match: `y`, `n`, `a`, `q`, `l` or `<Esc>`.
    SubstituteAnswer(Key),
    /// A key while a file with kept unsaved text is offered: `Some(true)` loads it,
    /// `Some(false)` drops it, `None` (any other key) leaves both alone.
    RecoveryAnswer(Option<bool>),
    /// `<C-w>_` / `<C-w>|` (`vertical`): the window as tall / as wide as it can be.
    MaximizeWindow {
        vertical: bool,
    },
    /// `<C-w>x`: the window trades places with the next one.
    ExchangeWindow,
    /// `<C-w>r` / `<C-w>R`: the windows of the split move one place on / back.
    RotateWindows {
        forward: bool,
    },
    /// `<C-w>H` / `J` / `K` / `L`: the window moves to that side, as wide or tall as all.
    MoveWindowToEdge(Direction),
    /// `]h` / `[h`: the next or previous block of lines changed since the last commit
    /// (the session carries it out; it knows the changes).
    NextHunk {
        forward: bool,
    },
    /// `]H` / `[H`: the last or first block of lines changed since the last commit.
    EdgeHunk {
        last: bool,
    },
    /// `<Space>ghp`: the file's diff against the last commit, at the change under the cursor.
    PreviewHunk,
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
    /// `<Space>ga` / `<Space>ghB`: who last changed each line, beside the line numbers (again:
    /// hide it); `<Space>ghb`: a card about the cursor's line.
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
    },
    /// `*` / `#`: searches for the whole word under the cursor; `g*` / `g#` also for it
    /// inside longer words.
    SearchWordUnderCursor {
        forward: bool,
        whole_word: bool,
    },
    /// Esc in Normal mode and `:noh`: match highlighting off until the next search.
    ClearSearchHighlight,
    /// Opens `:help`.
    OpenHelp,
    /// Opens Search Everywhere on the project's files.
    OpenSearch,
    /// `<leader>fr`: a list of the files opened lately, last first.
    OpenRecentFiles,
    /// `<Space>us` / `:settings`: the panel of the project's toggles, kept in its `.yked` folder.
    OpenSettings,
    /// `<leader>,`: a list of the open files, the one shown before this first.
    OpenTabSwitcher,
    /// `<Space>sw`: the text search for the word under the cursor (in Visual mode, the
    /// selection).
    SearchWordInFiles,
    /// `<Space>sb`: the text search over the current file only.
    SearchFileLines,
    /// `<Space>sR`: the last Search Everywhere or Replace in Files popup again, as it was left.
    ResumeSearch,
    /// `<Space>sc`: the `:` commands run before, to run one again.
    OpenCommandHistory,
    /// `Ctrl+P`, `Ctrl+Shift+P` / `<Space>sC`: the command palette.
    OpenPalette,
    /// `q{reg}`: the keys typed from now until `q` go into the register (the session
    /// records them).
    RecordMacro(char),
    /// `@{reg}` (`@@`: the last one played): the register's keys typed again, `count` times;
    /// the session plays them.
    PlayMacro {
        register: char,
        count: Option<usize>,
    },
    /// Opens Search Everywhere on its Text tab: text search across the project.
    OpenFindInFiles,
    /// Opens Replace in Files: the text search with a replacement.
    OpenReplaceInFiles,
    /// Keys in a popup (Search Everywhere, Replace in Files); the session carries these out.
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
    /// `<Up>` / `<Down>` on the command line (`prefix`: only the commands starting with what
    /// was typed), `Ctrl+P` / `Ctrl+N` (all of them): an earlier (`back`) or later command.
    CommandLineHistory {
        back: bool,
        prefix: bool,
    },
    /// `<Tab>` on the command line: the next command name or file it can end in.
    CompleteCommandLine,
    /// Shows a message in the status bar.
    Notify(&'static str),
    /// `Ctrl+O`: back to where the last jump came from.
    JumpBack,
    /// `Ctrl+I` (and `<Tab>` on a file that isn't Markdown): forward again after `Ctrl+O`.
    JumpForward,
    /// `za` `zo` `zc` `zO` `zv` `zM` `zR` `zj` `zk` `[z` `]z`: folds.
    Fold(FoldCommand),
    /// Scrolls the active window.
    Scroll {
        scroll: Scroll,
        count: Option<usize>,
    },
    /// Ctrl+Z and `:suspend`: hands the terminal back to the shell until `fg`.
    Suspend,
}
