use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{BracketKind, FindKind, Mode, Motion, Operator, QuoteKind, TextObject, WordKind};
use crate::action::{
    Action, CommitAction, DiffAction, GitAction, MergeAction, PopupAction, PreviewAction,
    ProjectAction,
};
use crate::editor::Direction;
use crate::git::remote::Operation;
use crate::input::{Binding, CharArgument, CountedCommand, Key, Keymap};

/// Motions shared by Normal and Visual mode.
const NORMAL_MOTIONS: [(&str, Motion); 22] = [
    ("h", Motion::Left),
    ("j", Motion::Down),
    ("k", Motion::Up),
    ("l", Motion::Right),
    ("0", Motion::LineStart),
    ("^", Motion::FirstNonBlank),
    ("$", Motion::LineEnd),
    ("gg", Motion::FirstLine),
    ("G", Motion::LastLine),
    ("w", Motion::NextWordStart(WordKind::Word)),
    ("W", Motion::NextWordStart(WordKind::BigWord)),
    ("e", Motion::NextWordEnd(WordKind::Word)),
    ("E", Motion::NextWordEnd(WordKind::BigWord)),
    ("b", Motion::PrevWordStart(WordKind::Word)),
    ("B", Motion::PrevWordStart(WordKind::BigWord)),
    (";", Motion::RepeatFind { reversed: false }),
    (",", Motion::RepeatFind { reversed: true }),
    ("%", Motion::MatchingPair),
    ("}", Motion::NextParagraph),
    ("{", Motion::PrevParagraph),
    ("n", Motion::SearchNext { reversed: false }),
    ("N", Motion::SearchNext { reversed: true }),
];

const FINDS: [(&str, FindKind); 4] = [
    (
        "f",
        FindKind {
            forward: true,
            till: false,
        },
    ),
    (
        "t",
        FindKind {
            forward: true,
            till: true,
        },
    ),
    (
        "F",
        FindKind {
            forward: false,
            till: false,
        },
    ),
    (
        "T",
        FindKind {
            forward: false,
            till: true,
        },
    ),
];

const ARROW_MOTIONS: [(KeyCode, Motion); 6] = [
    (KeyCode::Left, Motion::Left),
    (KeyCode::Right, Motion::Right),
    (KeyCode::Up, Motion::Up),
    (KeyCode::Down, Motion::Down),
    (KeyCode::Home, Motion::LineStart),
    (KeyCode::End, Motion::LineEnd),
];

const EXIT_HINT: &str = "Type :qa and press <Enter> to exit yked";

const VISUAL_MODES: [Mode; 2] = [Mode::Visual, Mode::VisualLine];

/// Operator keys; also bound after an operator, so doubling one (`dd`, `>>`) takes lines.
const OPERATORS: [(&str, Operator); 5] = [
    ("d", Operator::Delete),
    ("c", Operator::Change),
    ("y", Operator::Yank),
    (">", Operator::Indent),
    ("<", Operator::Outdent),
];

/// Operators behind `g`; doubling the last key takes lines (`gUU`, `gcc`), so does `gUgU`.
const G_OPERATORS: [(&str, Operator); 4] = [
    ("gu", Operator::Lowercase),
    ("gU", Operator::Uppercase),
    ("g~", Operator::SwapCase),
    ("gc", Operator::Comment),
];

/// What follows `i`/`a` in a text object. The opening-bracket keys trim the whitespace just
/// inside the brackets for `i`, as LazyVim's mini.ai does; the closing ones don't.
const TEXT_OBJECTS: [(char, TextObject); 18] = [
    ('w', TextObject::Word(WordKind::Word)),
    ('W', TextObject::Word(WordKind::BigWord)),
    ('p', TextObject::Paragraph),
    ('t', TextObject::Tag),
    ('"', TextObject::Quote(QuoteKind::Double)),
    ('\'', TextObject::Quote(QuoteKind::Single)),
    ('`', TextObject::Quote(QuoteKind::Backtick)),
    ('q', TextObject::Quote(QuoteKind::Any)),
    ('(', bracket(BracketKind::Paren, true)),
    (')', bracket(BracketKind::Paren, false)),
    ('[', bracket(BracketKind::Square, true)),
    (']', bracket(BracketKind::Square, false)),
    ('{', bracket(BracketKind::Curly, true)),
    ('}', bracket(BracketKind::Curly, false)),
    ('<', bracket(BracketKind::Angle, true)),
    ('>', bracket(BracketKind::Angle, false)),
    ('b', bracket(BracketKind::Any, false)),
    ('B', bracket(BracketKind::Curly, false)),
];

const fn bracket(kind: BracketKind, trim_inner: bool) -> TextObject {
    TextObject::Bracket { kind, trim_inner }
}

/// The keys yked ships with. Ctrl-S saves in every mode, as in LazyVim.
pub fn default_keymap() -> Keymap {
    let mut keymap = Keymap::default();
    bind_motions(&mut keymap);
    bind_operator_pending(&mut keymap);
    bind_normal(&mut keymap);
    bind_visual(&mut keymap);
    bind_normal_and_visual(&mut keymap);
    bind_scrolling(&mut keymap);
    bind_not_yet(&mut keymap);
    bind_insert(&mut keymap);
    bind_command_line(&mut keymap);
    bind_project(&mut keymap);
    bind_windows(&mut keymap);
    bind_commit(&mut keymap);
    bind_diff(&mut keymap);
    bind_merge(&mut keymap);
    bind_git(&mut keymap);
    bind_preview(&mut keymap);
    bind_popups(&mut keymap);
    for mode in [Mode::Normal, Mode::Insert, Mode::Visual, Mode::VisualLine] {
        keymap.bind(mode, &[Key::ctrl('s')], actions([Action::Save]));
    }
    // as in Neovim: Ctrl-Z stops yked and the shell's `fg` brings it back
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::ProjectTree,
    ] {
        keymap.bind(mode, &[Key::ctrl('z')], actions([Action::Suspend]));
    }
    keymap
}

/// Motions move the cursor in Normal and Visual mode, and complete operators.
fn bind_motions(keymap: &mut Keymap) {
    let modes = [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::OperatorPending,
    ];
    for mode in modes {
        for (keys, motion) in NORMAL_MOTIONS {
            keymap.bind(mode, &chars(keys), Binding::Motion(motion));
        }
        for (keys, kind) in FINDS {
            keymap.bind(
                mode,
                &chars(keys),
                Binding::AwaitChar(CharArgument::Find(kind)),
            );
        }
        for (keys, forward) in [("/", true), ("?", false)] {
            keymap.bind(mode, &chars(keys), Binding::StartSearch { forward });
        }
    }
    for mode in [Mode::Normal, Mode::Visual, Mode::VisualLine] {
        keymap.bind(
            mode,
            &chars("\""),
            Binding::AwaitChar(CharArgument::Register),
        );
    }
    for mode in [
        Mode::Normal,
        Mode::Insert,
        Mode::Visual,
        Mode::VisualLine,
        Mode::OperatorPending,
    ] {
        for (code, motion) in ARROW_MOTIONS {
            keymap.bind(mode, &[Key::plain(code)], Binding::Motion(motion));
        }
    }
}

/// After an operator: text objects, and the operator keys again for whole lines (`dd`).
fn bind_operator_pending(keymap: &mut Keymap) {
    for (keys, operator) in OPERATORS.into_iter().chain(G_OPERATORS) {
        keymap.bind(
            Mode::OperatorPending,
            &chars(keys),
            Binding::Operator(operator),
        );
    }
    for mode in [Mode::OperatorPending, Mode::Visual, Mode::VisualLine] {
        for (key, object) in TEXT_OBJECTS {
            for (prefix, around) in [('i', false), ('a', true)] {
                let binding = Binding::TextObject { object, around };
                keymap.bind(mode, &[Key::char(prefix), Key::char(key)], binding);
            }
        }
    }
}

fn bind_normal(keymap: &mut Keymap) {
    let append = [Action::SetMode(Mode::Insert), move_to(Motion::Right)];
    let bindings = [
        (
            "x",
            Binding::OperatorMotion(Operator::Delete, Motion::Right),
        ),
        ("X", Binding::OperatorMotion(Operator::Delete, Motion::Left)),
        (
            "D",
            Binding::OperatorMotion(Operator::Delete, Motion::LineEnd),
        ),
        (
            "C",
            Binding::OperatorMotion(Operator::Change, Motion::LineEnd),
        ),
        (
            "Y",
            Binding::OperatorMotion(Operator::Yank, Motion::LineEnd),
        ),
        ("p", Binding::Put { before: false }),
        ("P", Binding::Put { before: true }),
        ("u", Binding::Repeat(Action::Undo)),
        // tabs, as LazyVim's buffer keys
        ("L", Binding::Repeat(Action::NextTab)),
        ("H", Binding::Repeat(Action::PreviousTab)),
        ("]b", Binding::Repeat(Action::NextTab)),
        ("[b", Binding::Repeat(Action::PreviousTab)),
        // changed lines, as LazyVim's gitsigns keys
        ("]h", Binding::Repeat(Action::NextHunk { forward: true })),
        ("[h", Binding::Repeat(Action::NextHunk { forward: false })),
        (".", Binding::Counted(CountedCommand::RepeatChange)),
        ("i", actions([Action::SetMode(Mode::Insert)])),
        ("a", actions(append)),
        (
            "A",
            actions([Action::SetMode(Mode::Insert), move_to(Motion::LineEnd)]),
        ),
        (
            "I",
            actions([
                Action::SetMode(Mode::Insert),
                move_to(Motion::FirstNonBlank),
            ]),
        ),
        ("o", actions([Action::OpenLine { above: false }])),
        ("O", actions([Action::OpenLine { above: true }])),
        (
            "*",
            actions([Action::SearchWordUnderCursor { forward: true }]),
        ),
        (
            "#",
            actions([Action::SearchWordUnderCursor { forward: false }]),
        ),
        ("v", actions([Action::SetMode(Mode::Visual)])),
        ("V", actions([Action::SetMode(Mode::VisualLine)])),
        (":", actions([Action::SetMode(Mode::Command)])),
    ];
    for (keys, binding) in bindings {
        keymap.bind(Mode::Normal, &chars(keys), binding);
    }
    for (keys, operator) in OPERATORS.into_iter().chain(G_OPERATORS) {
        keymap.bind(Mode::Normal, &chars(keys), Binding::Operator(operator));
    }
    keymap.bind(
        Mode::Normal,
        &[Key::ctrl('r')],
        Binding::Repeat(Action::Redo),
    );
    // the jump list; terminals send <Tab> for Ctrl+I, so <Tab> does it too (bind_preview)
    for (c, action) in [('o', Action::JumpBack), ('i', Action::JumpForward)] {
        keymap.bind(Mode::Normal, &[Key::ctrl(c)], Binding::Repeat(action));
    }
    // LazyVim's Esc also turns search highlighting off
    keymap.bind(
        Mode::Normal,
        &[Key::plain(KeyCode::Esc)],
        actions([Action::ClearSearchHighlight]),
    );
    // Ctrl-C never quits, so unsaved work can't be lost by reflex; it says how, like Neovim
    keymap.bind(
        Mode::Normal,
        &[Key::ctrl('c')],
        actions([Action::Notify(EXIT_HINT)]),
    );
}

fn bind_visual(keymap: &mut Keymap) {
    for mode in VISUAL_MODES {
        let bindings = [
            ("d", Binding::Operator(Operator::Delete)),
            ("x", Binding::Operator(Operator::Delete)),
            ("c", Binding::Operator(Operator::Change)),
            ("s", Binding::Operator(Operator::Change)),
            ("y", Binding::Operator(Operator::Yank)),
            (">", Binding::Operator(Operator::Indent)),
            ("<", Binding::Operator(Operator::Outdent)),
            ("D", Binding::LineOperator(Operator::Delete)),
            ("X", Binding::LineOperator(Operator::Delete)),
            ("C", Binding::LineOperator(Operator::Change)),
            ("S", Binding::LineOperator(Operator::Change)),
            ("Y", Binding::LineOperator(Operator::Yank)),
            ("p", Binding::Put { before: false }),
            ("P", Binding::Put { before: true }),
            ("o", actions([Action::SwapSelectionEnds])),
            ("u", Binding::Operator(Operator::Lowercase)),
            ("U", Binding::Operator(Operator::Uppercase)),
            (":", actions([Action::SetMode(Mode::Command)])),
        ];
        for (keys, binding) in bindings {
            keymap.bind(mode, &chars(keys), binding);
        }
        for (keys, operator) in G_OPERATORS {
            keymap.bind(mode, &chars(keys), Binding::Operator(operator));
        }
        for key in [Key::plain(KeyCode::Esc), Key::ctrl('c')] {
            keymap.bind(mode, &[key], actions([Action::SetMode(Mode::Normal)]));
        }
    }
    // the same key leaves its Visual mode; the other one switches between them
    let toggles = [
        (Mode::Visual, "v", Mode::Normal),
        (Mode::Visual, "V", Mode::VisualLine),
        (Mode::VisualLine, "V", Mode::Normal),
        (Mode::VisualLine, "v", Mode::Visual),
    ];
    for (mode, keys, target) in toggles {
        keymap.bind(mode, &chars(keys), actions([Action::SetMode(target)]));
    }
}

fn bind_insert(keymap: &mut Keymap) {
    for (key, action) in [
        (Key::plain(KeyCode::Esc), Action::SetMode(Mode::Normal)),
        (Key::ctrl('c'), Action::SetMode(Mode::Normal)),
        (Key::plain(KeyCode::Enter), Action::InsertNewline),
        (Key::plain(KeyCode::Backspace), Action::DeleteBackward),
        (Key::plain(KeyCode::Delete), Action::DeleteForward),
        (Key::plain(KeyCode::Tab), Action::InsertTab),
    ] {
        keymap.bind(Mode::Insert, &[key], actions([action]));
    }
}

fn bind_command_line(keymap: &mut Keymap) {
    for (key, action) in [
        (Key::plain(KeyCode::Esc), Action::SetMode(Mode::Normal)),
        (Key::ctrl('c'), Action::SetMode(Mode::Normal)),
        (Key::plain(KeyCode::Enter), Action::ExecuteCommandLine),
        (Key::plain(KeyCode::Backspace), Action::DeleteBackward),
    ] {
        keymap.bind(Mode::Command, &[key], actions([action]));
    }
}

/// The leader key, as in LazyVim.
pub const LEADER: char = ' ';

/// The Project tool window's keys, plus the keys that show it and move focus.
fn bind_project(keymap: &mut Keymap) {
    use ProjectAction::*;
    let tree = Mode::ProjectTree;
    for (keys, action) in [("j", Down), ("k", Up)] {
        keymap.bind(tree, &chars(keys), Binding::Repeat(Action::Project(action)));
    }
    for (code, action) in [(KeyCode::Down, Down), (KeyCode::Up, Up)] {
        keymap.bind(
            tree,
            &[Key::plain(code)],
            Binding::Repeat(Action::Project(action)),
        );
    }
    let keys = [
        (chars("gg"), First),
        (chars("G"), Last),
        (chars("l"), Open),
        (vec![Key::plain(KeyCode::Right)], Open),
        (vec![Key::plain(KeyCode::Enter)], Toggle),
        (chars("h"), Close),
        (vec![Key::plain(KeyCode::Left)], Close),
        (chars("q"), Hide),
        // LazyVim's explorer
        (chars("a"), Add),
        (chars("r"), Rename),
        (chars("d"), Delete),
        // LazyVim's explorer copies with y, cuts with x, pastes with p
        (chars("y"), Copy),
        (chars("x"), Cut),
        (chars("p"), Paste),
        (chars("u"), Refresh),
        (chars("H"), ToggleHidden),
        (chars("I"), ToggleIgnored),
    ];
    for (keys, action) in keys {
        keymap.bind(tree, &keys, actions([Action::Project(action)]));
    }
    for key in [Key::plain(KeyCode::Esc), Key::ctrl('l')] {
        keymap.bind(tree, &[key], actions([Action::FocusEditor]));
    }
    let command_line = [Action::FocusEditor, Action::SetMode(Mode::Command)];
    keymap.bind(tree, &chars(":"), actions(command_line));
    keymap.bind(
        tree,
        &[Key::ctrl('c')],
        actions([Action::Notify(EXIT_HINT)]),
    );
    // as in LazyVim's explorer; <C-s> saves everywhere else
    for (c, vertical) in [('v', true), ('s', false)] {
        let split = Action::Project(OpenInSplit { vertical });
        keymap.bind(tree, &[Key::ctrl(c)], actions([split]));
    }

    // <leader>e as in LazyVim
    for mode in [Mode::Normal, tree] {
        keymap.bind(
            mode,
            &[Key::char(LEADER), Key::char('e')],
            actions([Action::ToggleProject]),
        );
    }
}

/// The Commit dialog: `<leader>gc`; inside, a file list (vim keys)
/// and a message box (typing).
fn bind_commit(keymap: &mut Keymap) {
    use CommitAction::*;
    let (files, message) = (Mode::CommitFiles, Mode::CommitMessage);
    for mode in [Mode::Normal, Mode::ProjectTree] {
        let keys = format!("{LEADER}gc");
        keymap.bind(mode, &chars(&keys), actions([Action::ToggleCommit]));
        let branches = format!("{LEADER}gb");
        keymap.bind(mode, &chars(&branches), actions([Action::OpenBranches]));
        for (keys, operation) in [
            ("gu", Operation::Update),
            ("gp", Operation::Push),
            ("gt", Operation::PushTags),
        ] {
            let keys = chars(&format!("{LEADER}{keys}"));
            keymap.bind(mode, &keys, actions([Action::Remote(operation)]));
        }
    }
    for (keys, action) in [("j", Down), ("k", Up)] {
        keymap.bind(files, &chars(keys), Binding::Repeat(Action::Commit(action)));
    }
    // the previewed file's changes, to commit only some of them
    let chunk_keys = [
        ("]c", Chunk { forward: true }),
        ("[c", Chunk { forward: false }),
        ("x", ToggleChunk),
        ("J", Line { forward: true }),
        ("K", Line { forward: false }),
        ("X", ToggleLine),
    ];
    for (keys, action) in chunk_keys {
        keymap.bind(files, &chars(keys), actions([Action::Commit(action)]));
    }
    let file_keys = [
        (Key::plain(KeyCode::Down), Action::Commit(Down)),
        (Key::plain(KeyCode::Up), Action::Commit(Up)),
        (Key::char(' '), Action::Commit(Toggle)),
        (Key::plain(KeyCode::Enter), Action::Commit(ShowDiff)),
        (Key::char('l'), Action::Commit(Open)),
        (Key::char('h'), Action::Commit(CloseOrUp)),
        (Key::plain(KeyCode::Tab), Action::Commit(EditMessage)),
        (Key::char('i'), Action::Commit(EditMessage)),
        (Key::char('q'), Action::Commit(Close)),
        // lazygit's keys, without a modifier
        (Key::char('c'), Action::Commit(Commit)),
        (Key::char('P'), Action::Commit(CommitAndPush)),
        (Key::char('d'), Action::Commit(RollBack)),
        (Key::char('A'), Action::Commit(ToggleAmend)),
        (Key::plain(KeyCode::Esc), Action::Commit(Close)),
    ];
    for (key, action) in file_keys {
        keymap.bind(files, &[key], actions([action]));
    }
    // the message box is a small vim editor of its own (src/message_box.rs); these keys are
    // the dialog's, the rest go to it
    keymap.bind(
        message,
        &[Key::plain(KeyCode::Tab)],
        actions([Action::Commit(LeaveMessage)]),
    );
    for mode in [files, message] {
        for (c, down) in [('d', true), ('u', false)] {
            let scroll = Action::Commit(ScrollPreview { down });
            keymap.bind(mode, &[Key::ctrl(c)], actions([scroll]));
        }
        // Ctrl works in every terminal, where Alt needs Option set up on a Mac
        keymap.bind(
            mode,
            &[Key::ctrl('a')],
            actions([Action::Commit(ToggleAmend)]),
        );
        keymap.bind(mode, &[Key::ctrl('c')], actions([Action::Commit(Commit)]));
        let commit_and_push = actions([Action::Commit(CommitAndPush)]);
        keymap.bind(mode, &[Key::ctrl('p')], commit_and_push);
    }
}

/// The side-by-side diff viewer: `<leader>gd` opens it on the current file; inside, vim's
/// scrolling keys and its diff jumps `]c` / `[c` (and gitsigns' `]h` / `[h`).
fn bind_diff(keymap: &mut Keymap) {
    use DiffAction::*;
    let view = Mode::DiffView;
    keymap.bind(
        Mode::Normal,
        &chars(&format!("{LEADER}gd")),
        actions([Action::OpenDiff]),
    );
    let keys = [
        (chars("j"), Scroll { down: true }),
        (chars("k"), Scroll { down: false }),
        (vec![Key::plain(KeyCode::Down)], Scroll { down: true }),
        (vec![Key::plain(KeyCode::Up)], Scroll { down: false }),
        (vec![Key::ctrl('d')], HalfPage { down: true }),
        (vec![Key::ctrl('u')], HalfPage { down: false }),
        (chars("gg"), ToEnd { bottom: false }),
        (chars("G"), ToEnd { bottom: true }),
        (chars("]c"), Change { forward: true }),
        (chars("[c"), Change { forward: false }),
        (chars("]h"), Change { forward: true }),
        (chars("[h"), Change { forward: false }),
        (chars(">>"), RollBack),
        (chars("do"), RollBack),
        (chars("q"), Close),
        (vec![Key::plain(KeyCode::Esc)], Close),
    ];
    for (keys, action) in keys {
        keymap.bind(view, &keys, Binding::Repeat(Action::Diff(action)));
    }
    // gitsigns' reset and blame keys, as LazyVim has them
    for (keys, whole_file) in [("ghr", false), ("ghR", true)] {
        keymap.bind(
            Mode::Normal,
            &chars(&format!("{LEADER}{keys}")),
            actions([Action::RollBack { whole_file }]),
        );
    }
    for (keys, is_whole_file) in [("ghb", false), ("ghB", true)] {
        keymap.bind(
            Mode::Normal,
            &chars(&format!("{LEADER}{keys}")),
            actions([Action::Blame { is_whole_file }]),
        );
    }
}

/// Conflicts: `<leader>gm` opens the Conflicts dialog; the merge window takes a side with
/// the arrows `>>` / `<<`, moves with vim's `]c` / `[c`, saves with `<C-s>`.
fn bind_merge(keymap: &mut Keymap) {
    use MergeAction::*;
    let view = Mode::MergeView;
    for mode in [Mode::Normal, Mode::ProjectTree] {
        let keys = chars(&format!("{LEADER}gm"));
        keymap.bind(mode, &keys, actions([Action::OpenConflicts]));
    }
    for (keys, down) in [("j", true), ("k", false)] {
        keymap.bind(
            view,
            &chars(keys),
            Binding::Repeat(Action::Merge(Scroll { down })),
        );
    }
    let keys = [
        (vec![Key::plain(KeyCode::Down)], Scroll { down: true }),
        (vec![Key::plain(KeyCode::Up)], Scroll { down: false }),
        (vec![Key::ctrl('d')], HalfPage { down: true }),
        (vec![Key::ctrl('u')], HalfPage { down: false }),
        (chars("gg"), ToEnd { bottom: false }),
        (chars("G"), ToEnd { bottom: true }),
        (chars("]c"), Change { forward: true }),
        (chars("[c"), Change { forward: false }),
        (chars(">>"), Take { yours: true }),
        (chars("<<"), Take { yours: false }),
        (chars("x"), Ignore),
        (vec![Key::ctrl('s')], Save),
        (chars("q"), Close),
        (vec![Key::plain(KeyCode::Esc)], Close),
    ];
    for (keys, action) in keys {
        keymap.bind(view, &keys, actions([Action::Merge(action)]));
    }
}

/// The Git panel: `<leader>gg` where LazyVim has lazygit,
/// `<leader>gf` a file's history; inside, vim's moving keys and lazygit's one-key
/// actions.
fn bind_git(keymap: &mut Keymap) {
    use GitAction::*;
    let (panel, filter) = (Mode::GitPanel, Mode::GitFilter);
    let open = || {
        actions([Action::OpenGit {
            is_file_history: false,
        }])
    };
    for mode in [Mode::Normal, Mode::ProjectTree] {
        keymap.bind(mode, &chars(&format!("{LEADER}gg")), open());
    }
    keymap.bind(
        Mode::Normal,
        &chars(&format!("{LEADER}gf")),
        actions([Action::OpenGit {
            is_file_history: true,
        }]),
    );
    for (keys, down) in [("j", true), ("k", false)] {
        keymap.bind(
            panel,
            &chars(keys),
            Binding::Repeat(Action::Git(Move { down })),
        );
    }
    let keys = [
        (
            vec![Key::plain(KeyCode::Down)],
            Action::Git(Move { down: true }),
        ),
        (
            vec![Key::plain(KeyCode::Up)],
            Action::Git(Move { down: false }),
        ),
        (vec![Key::ctrl('d')], Action::Git(HalfPage { down: true })),
        (vec![Key::ctrl('u')], Action::Git(HalfPage { down: false })),
        (chars("gg"), Action::Git(ToEnd { bottom: false })),
        (chars("G"), Action::Git(ToEnd { bottom: true })),
        (vec![Key::plain(KeyCode::Tab)], Action::Git(NextPane)),
        (vec![Key::plain(KeyCode::Enter)], Action::Git(Open)),
        (chars("/"), Action::Git(Filter)),
        (chars(" "), Action::Git(FilterBranch)),
        (chars("t"), Action::Git(TagCommit)),
        (chars("P"), Action::Git(ForcePush)),
        (chars("q"), Action::Git(Close)),
        (vec![Key::plain(KeyCode::Esc)], Action::Git(Close)),
        (chars("u"), Action::Remote(Operation::Update)),
        (chars("p"), Action::Remote(Operation::Push)),
        (chars("f"), Action::Remote(Operation::Fetch)),
        (chars("c"), Action::ToggleCommit),
    ];
    for (keys, action) in keys {
        keymap.bind(panel, &keys, actions([action]));
    }
    let filter_keys = [
        (KeyCode::Enter, StopFilter { is_kept: true }),
        (KeyCode::Esc, StopFilter { is_kept: false }),
        (KeyCode::Backspace, Backspace),
        // the cursor in the filter, as in the popups' inputs
        (KeyCode::Left, MoveCursor { chars: -1 }),
        (KeyCode::Right, MoveCursor { chars: 1 }),
        (KeyCode::Home, MoveCursor { chars: isize::MIN }),
        (KeyCode::End, MoveCursor { chars: isize::MAX }),
    ];
    for (key, action) in filter_keys {
        keymap.bind(filter, &[Key::plain(key)], actions([Action::Git(action)]));
    }
}

/// The Markdown preview: `<Tab>` switches a Markdown file to it and back; inside, `hjkl`
/// move, `v` / `V` select and `y` copies, as in vim; `:` still types a command.
fn bind_preview(keymap: &mut Keymap) {
    use PreviewAction::*;
    let preview = Mode::MarkdownPreview;
    for mode in [Mode::Normal, preview] {
        let tab = [Key::plain(KeyCode::Tab)];
        keymap.bind(mode, &tab, actions([Action::TogglePreview]));
    }
    let moves = [
        ('h', KeyCode::Left, Direction::Left),
        ('j', KeyCode::Down, Direction::Down),
        ('k', KeyCode::Up, Direction::Up),
        ('l', KeyCode::Right, Direction::Right),
    ];
    for (c, arrow, direction) in moves {
        for key in [Key::char(c), Key::plain(arrow)] {
            let action = Action::Preview(Move(direction));
            keymap.bind(preview, &[key], Binding::Repeat(action));
        }
    }
    // vim's motions and searches move over the page; hjkl keep their own (above)
    for (keys, motion) in NORMAL_MOTIONS {
        if !["h", "j", "k", "l"].contains(&keys) {
            keymap.bind(preview, &chars(keys), Binding::Motion(motion));
        }
    }
    for (keys, kind) in FINDS {
        let find = Binding::AwaitChar(CharArgument::Find(kind));
        keymap.bind(preview, &chars(keys), find);
    }
    for (keys, forward) in [("/", true), ("?", false)] {
        keymap.bind(preview, &chars(keys), Binding::StartSearch { forward });
    }
    let keys = [
        (Key::char('v'), Action::Preview(Select { linewise: false })),
        (Key::char('V'), Action::Preview(Select { linewise: true })),
        (Key::char('y'), Action::Preview(Yank)),
        (Key::plain(KeyCode::Esc), Action::Preview(Cancel)),
        (Key::char(':'), Action::SetMode(Mode::Command)),
        (Key::plain(KeyCode::Enter), Action::FollowLink),
    ];
    for (key, action) in keys {
        keymap.bind(preview, &[key], actions([action]));
    }
    // Neovim's key for the link under the cursor
    keymap.bind(preview, &chars("gx"), actions([Action::FollowLink]));
}

/// Split windows: vim's `<C-w>` keys, and LazyVim's `<leader>|`, `<leader>-`, `<leader>wd`
/// and `<C-h>` ... `<C-l>` (`<C-h>` from the leftmost window goes on to the Project tree).
fn bind_windows(keymap: &mut Keymap) {
    let normal = Mode::Normal;
    let directions = [
        ('h', Direction::Left),
        ('j', Direction::Down),
        ('k', Direction::Up),
        ('l', Direction::Right),
    ];
    for (c, direction) in directions {
        let focus = || actions([Action::FocusWindow(direction)]);
        keymap.bind(normal, &[Key::ctrl(c)], focus());
        keymap.bind(normal, &[Key::ctrl('w'), Key::char(c)], focus());
    }
    let split_right = || actions([Action::SplitWindow { vertical: true }]);
    let split_below = || actions([Action::SplitWindow { vertical: false }]);
    let window_keys = [
        ('v', split_right()),
        ('s', split_below()),
        ('c', actions([Action::CloseWindow])),
        ('q', actions([Action::CloseWindow])),
        ('o', actions([Action::OnlyWindow])),
        ('w', actions([Action::NextWindow])),
    ];
    for (c, binding) in window_keys {
        keymap.bind(normal, &[Key::ctrl('w'), Key::char(c)], binding);
    }
    // sizes: vim's keys take a count (3<C-w>+); LazyVim's <C-arrows> go by 2
    let resize = |vertical, cells| Action::ResizeWindow { vertical, cells };
    for (c, vertical, cells) in [
        ('+', false, 1),
        ('-', false, -1),
        ('>', true, 1),
        ('<', true, -1),
    ] {
        let keys = [Key::ctrl('w'), Key::char(c)];
        keymap.bind(normal, &keys, Binding::Repeat(resize(vertical, cells)));
    }
    let equalize = actions([Action::EqualizeWindows]);
    keymap.bind(normal, &[Key::ctrl('w'), Key::char('=')], equalize);
    let arrows = [
        (KeyCode::Up, false, 2),
        (KeyCode::Down, false, -2),
        (KeyCode::Left, true, -2),
        (KeyCode::Right, true, 2),
    ];
    for (code, vertical, cells) in arrows {
        let key = Key {
            code,
            modifiers: KeyModifiers::CONTROL,
        };
        keymap.bind(normal, &[key], actions([resize(vertical, cells)]));
    }
    keymap.bind(normal, &[Key::char(LEADER), Key::char('|')], split_right());
    keymap.bind(normal, &[Key::char(LEADER), Key::char('-')], split_below());
    keymap.bind(
        normal,
        &chars(&format!("{LEADER}wd")),
        actions([Action::CloseWindow]),
    );
}

/// The popups: Search Everywhere on `<leader><space>` / `<leader>ff` (LazyVim's file finder),
/// Find in Files on `<leader>/` / `<leader>sg` (LazyVim's grep) and Replace in Files on
/// `<leader>sr` (LazyVim's search and replace), and their shared keys.
fn bind_popups(keymap: &mut Keymap) {
    use PopupAction::*;
    let openers = [
        ([LEADER, LEADER].as_slice(), Action::OpenSearch),
        (&[LEADER, 'f', 'f'], Action::OpenSearch),
        (&[LEADER, '/'], Action::OpenFindInFiles),
        (&[LEADER, 's', 'g'], Action::OpenFindInFiles),
        (&[LEADER, 's', 'r'], Action::OpenReplaceInFiles),
        (&[LEADER, 's', 'k'], Action::OpenHelp),
    ];
    for mode in [Mode::Normal, Mode::ProjectTree] {
        for (keys, action) in openers.clone() {
            let keys: Vec<Key> = keys.iter().copied().map(Key::char).collect();
            keymap.bind(mode, &keys, actions([action]));
        }
        keymap.bind(
            mode,
            &[Key::plain(KeyCode::F(1))],
            actions([Action::OpenHelp]),
        );
    }
    let search = [
        (Key::plain(KeyCode::Down), Down),
        (Key::ctrl('n'), Down),
        (Key::ctrl('j'), Down),
        (Key::plain(KeyCode::Up), Up),
        (Key::ctrl('p'), Up),
        (Key::ctrl('k'), Up),
        (Key::plain(KeyCode::Enter), Open),
        (Key::plain(KeyCode::Esc), Close),
        (Key::ctrl('c'), Close),
        (Key::plain(KeyCode::Backspace), Backspace),
        (Key::ctrl('w'), DeleteWord),
        (Key::ctrl('u'), Clear),
        // the cursor in the typed text; Home / End come in as the two extremes
        (Key::plain(KeyCode::Left), MoveCursor { chars: -1 }),
        (Key::plain(KeyCode::Right), MoveCursor { chars: 1 }),
        (Key::plain(KeyCode::Home), MoveCursor { chars: isize::MIN }),
        (Key::plain(KeyCode::End), MoveCursor { chars: isize::MAX }),
        (Key::ctrl('t'), ToggleMatchCase),
        (Key::ctrl('e'), ToggleWholeWords),
        (Key::ctrl('g'), ToggleRegex),
        (Key::ctrl('d'), ToggleDirectory),
        (Key::plain(KeyCode::Tab), NextTab),
        (Key::ctrl('r'), ReplaceSelected),
        (Key::ctrl('a'), ReplaceAll),
    ];
    for (key, action) in search {
        keymap.bind(Mode::Popup, &[key], actions([Action::Popup(action)]));
    }
}

/// Keys that act on the cursor's text in Normal mode and on the selection in Visual mode.
fn bind_normal_and_visual(keymap: &mut Keymap) {
    for mode in [Mode::Normal, Mode::Visual, Mode::VisualLine] {
        keymap.bind(mode, &chars("J"), Binding::Counted(CountedCommand::Join));
        keymap.bind(
            mode,
            &chars("~"),
            Binding::Counted(CountedCommand::ToggleCase),
        );
        keymap.bind(mode, &chars("r"), Binding::AwaitChar(CharArgument::Replace));
    }
}

/// Vim's scrolling keys, in Normal and Visual mode.
fn bind_scrolling(keymap: &mut Keymap) {
    use crate::action::Scroll::*;
    let keys = [
        (vec![Key::ctrl('d')], HalfPage { down: true }),
        (vec![Key::ctrl('u')], HalfPage { down: false }),
        (vec![Key::ctrl('f')], Page { down: true }),
        (vec![Key::ctrl('b')], Page { down: false }),
        (vec![Key::ctrl('e')], Line { down: true }),
        (vec![Key::ctrl('y')], Line { down: false }),
        (chars("zt"), CursorToTop),
        (chars("zz"), CursorToMiddle),
        (chars("zb"), CursorToBottom),
    ];
    for mode in [Mode::Normal, Mode::Visual, Mode::VisualLine] {
        for (keys, scroll) in keys.clone() {
            keymap.bind(
                mode,
                &keys,
                Binding::Counted(CountedCommand::Scroll(scroll)),
            );
        }
    }
}

const MACROS_NOT_YET: &str = "Macros (q, @) are not in yked yet";
const MARKS_NOT_YET: &str = "Marks (m, ', `) are not in yked yet";

/// Vim keys yked doesn't have yet: they say so instead of doing nothing, and those taking a
/// char skip it, so `qa` or `ma` never runs `a` as a command.
fn bind_not_yet(keymap: &mut Keymap) {
    let unsupported = |message| Binding::AwaitChar(CharArgument::Unsupported(message));
    for keys in ["q", "@"] {
        keymap.bind(Mode::Normal, &chars(keys), unsupported(MACROS_NOT_YET));
    }
    keymap.bind(Mode::Normal, &chars("m"), unsupported(MARKS_NOT_YET));
    let modes = [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::OperatorPending,
    ];
    for mode in modes {
        for keys in ["'", "`"] {
            keymap.bind(mode, &chars(keys), unsupported(MARKS_NOT_YET));
        }
    }
    let messages = [
        (chars("R"), "Replace mode (R) is not in yked yet"),
        (chars("s"), "LazyVim's flash jump (s, S) is not in yked yet"),
        (chars("S"), "LazyVim's flash jump (s, S) is not in yked yet"),
        (
            vec![Key::ctrl('v')],
            "Visual block mode (Ctrl+V) is not in yked yet",
        ),
        (
            vec![Key::ctrl('a')],
            "Adding to a number (Ctrl+A, Ctrl+X) is not in yked yet",
        ),
        (
            vec![Key::ctrl('x')],
            "Adding to a number (Ctrl+A, Ctrl+X) is not in yked yet",
        ),
    ];
    for (keys, message) in messages {
        keymap.bind(Mode::Normal, &keys, actions([Action::Notify(message)]));
    }
}

fn move_to(motion: Motion) -> Action {
    Action::Move {
        motion,
        count: None,
    }
}

fn actions<const N: usize>(actions: [Action; N]) -> Binding {
    Binding::Actions(actions.to_vec())
}

fn chars(keys: &str) -> Vec<Key> {
    keys.chars().map(Key::char).collect()
}
