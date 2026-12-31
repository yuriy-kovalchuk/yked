//! Every default key binding, one `bind_*` function per area. Adding a key: bind it here, then
//! put it in `:help` (AGENTS.md section 4).

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{BracketKind, FindKind, Mode, Motion, Operator, QuoteKind, TextObject, WordKind};
use crate::action::{
    Action, CommitAction, DiffAction, GitAction, MergeAction, PopupAction, PreviewAction,
    ProjectAction, PutStyle,
};
use crate::commit::Pane;
use crate::editor::Direction;
use crate::git::remote::Operation;
use crate::input::{Binding, CharArgument, CountedCommand, Key, Keymap};
use crate::merge_view::Resolution;
use crate::syntax::SyntaxObject;
use crate::vim::ex::ExCommand;

/// Motions shared by Normal and Visual mode.
const NORMAL_MOTIONS: [(&str, Motion); 30] = [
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
    ("ge", Motion::PrevWordEnd(WordKind::Word)),
    ("gE", Motion::PrevWordEnd(WordKind::BigWord)),
    ("+", Motion::NextLineFirstNonBlank),
    ("-", Motion::PrevLineFirstNonBlank),
    ("_", Motion::CurrentLineFirstNonBlank),
    ("|", Motion::Column),
    (")", Motion::NextSentence),
    ("(", Motion::PrevSentence),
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

const VISUAL_MODES: [Mode; 3] = [Mode::Visual, Mode::VisualLine, Mode::VisualBlock];

/// Operator keys; also bound after an operator, so doubling one (`dd`, `>>`) takes lines.
const OPERATORS: [(&str, Operator); 6] = [
    ("d", Operator::Delete),
    ("c", Operator::Change),
    ("y", Operator::Yank),
    (">", Operator::Indent),
    ("<", Operator::Outdent),
    ("=", Operator::Reindent),
];

/// Operators behind `g`; doubling the last key takes lines (`gUU`, `gcc`), so does `gUgU`.
const G_OPERATORS: [(&str, Operator); 6] = [
    ("gu", Operator::Lowercase),
    ("gU", Operator::Uppercase),
    ("g~", Operator::SwapCase),
    ("gc", Operator::Comment),
    ("gq", Operator::Format { keep_cursor: false }),
    ("gw", Operator::Format { keep_cursor: true }),
];

/// What follows `i`/`a` in a text object. The opening-bracket keys trim the whitespace just
/// inside the brackets for `i`, as LazyVim's mini.ai does; the closing ones don't.
const TEXT_OBJECTS: [(char, TextObject); 22] = [
    ('w', TextObject::Word(WordKind::Word)),
    ('W', TextObject::Word(WordKind::BigWord)),
    ('p', TextObject::Paragraph),
    ('s', TextObject::Sentence),
    ('t', TextObject::Tag),
    ('a', TextObject::Argument),
    ('f', TextObject::Syntax(SyntaxObject::Function)),
    ('c', TextObject::Syntax(SyntaxObject::Class)),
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
    bind_folds(&mut keymap);
    bind_macros(&mut keymap);
    bind_jump_labels(&mut keymap);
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
    bind_lazyvim_extras(&mut keymap);
    // the leader's keys work on a Markdown preview as in the text
    keymap.share(Key::char(LEADER), Mode::Normal, Mode::MarkdownPreview);
    for mode in [
        Mode::Normal,
        Mode::Insert,
        Mode::Replace,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        keymap.bind(mode, &[Key::ctrl('s')], actions([Action::Save]));
    }
    // as in Neovim: Ctrl-Z stops yked and the shell's `fg` brings it back
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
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
        Mode::VisualBlock,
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
        // not in a Markdown preview: there <CR> follows a link, and there is no window to
        // find the middle of
        let enter = [Key::plain(KeyCode::Enter)];
        keymap.bind(mode, &enter, Binding::Motion(Motion::NextLineFirstNonBlank));
        keymap.bind(mode, &chars("M"), Binding::Motion(Motion::WindowMiddle));
    }
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
        Mode::OperatorPending,
    ] {
        for (keys, linewise) in [("'", true), ("`", false)] {
            let go = Binding::AwaitChar(CharArgument::GoToMark { linewise });
            keymap.bind(mode, &chars(keys), go);
        }
    }
    keymap.bind(
        Mode::Normal,
        &chars("m"),
        Binding::AwaitChar(CharArgument::SetMark),
    );
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        keymap.bind(
            mode,
            &chars("\""),
            Binding::AwaitChar(CharArgument::Register),
        );
    }
    for mode in [
        Mode::Normal,
        Mode::Insert,
        Mode::Replace,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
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
    for mode in [
        Mode::OperatorPending,
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        for (keys, forward) in [("gn", true), ("gN", false)] {
            let object = TextObject::SearchMatch { forward };
            let binding = Binding::TextObject {
                object,
                around: false,
            };
            keymap.bind(mode, &chars(keys), binding);
        }
    }
    for mode in [
        Mode::OperatorPending,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        for (key, object) in TEXT_OBJECTS {
            for (prefix, around) in [('i', false), ('a', true)] {
                let binding = Binding::TextObject { object, around };
                keymap.bind(mode, &[Key::char(prefix), Key::char(key)], binding);
            }
        }
        let hunk = Binding::TextObject {
            object: TextObject::Hunk,
            around: false,
        };
        keymap.bind(mode, &chars("ih"), hunk);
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
        ("p", put(false, PutStyle::Plain)),
        ("P", put(true, PutStyle::Plain)),
        ("gp", put(false, PutStyle::CursorAfter)),
        ("gP", put(true, PutStyle::CursorAfter)),
        ("]p", put(false, PutStyle::MatchIndent)),
        ("[p", put(true, PutStyle::MatchIndent)),
        ("gv", actions([Action::SelectLastSelection])),
        ("gi", actions([Action::InsertWhereLeft])),
        (
            "g;",
            Binding::Repeat(Action::ChangeListJump { older: true }),
        ),
        (
            "g,",
            Binding::Repeat(Action::ChangeListJump { older: false }),
        ),
        ("gx", actions([Action::OpenUrlUnderCursor])),
        ("gf", actions([Action::OpenFileUnderCursor])),
        ("ZZ", actions([Action::Command(ExCommand::Exit)])),
        (
            "ZQ",
            actions([Action::Command(ExCommand::Quit { force: true })]),
        ),
        ("u", Binding::Repeat(Action::Undo)),
        // tabs, as LazyVim's buffer keys
        ("L", Binding::Repeat(Action::NextTab)),
        ("H", Binding::Repeat(Action::PreviousTab)),
        ("]b", Binding::Repeat(Action::NextTab)),
        ("[b", Binding::Repeat(Action::PreviousTab)),
        // changed lines, as LazyVim's gitsigns keys
        ("]h", Binding::Repeat(Action::NextHunk { forward: true })),
        ("[h", Binding::Repeat(Action::NextHunk { forward: false })),
        ("]H", actions([Action::EdgeHunk { last: true }])),
        ("[H", actions([Action::EdgeHunk { last: false }])),
        (".", Binding::Counted(CountedCommand::RepeatChange)),
        // the last `:s` again on this line
        (
            "&",
            actions([Action::Command(ExCommand::RepeatSubstitute {
                range: None,
                keep_flags: false,
            })]),
        ),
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
        ("*", search_word(true, true)),
        ("#", search_word(false, true)),
        ("g*", search_word(true, false)),
        ("g#", search_word(false, false)),
        ("v", actions([Action::SetMode(Mode::Visual)])),
        ("V", actions([Action::SetMode(Mode::VisualLine)])),
        ("R", actions([Action::SetMode(Mode::Replace)])),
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
    keymap.bind(
        Mode::Normal,
        &[Key::ctrl('v')],
        actions([Action::SetMode(Mode::VisualBlock)]),
    );
    // terminals send Ctrl+^ as Ctrl+6, or as Ctrl+^ itself
    for c in ['^', '6'] {
        keymap.bind(
            Mode::Normal,
            &[Key::ctrl(c)],
            actions([Action::AlternateFile]),
        );
    }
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
            ("y", Binding::Operator(Operator::Yank)),
            (">", Binding::Operator(Operator::Indent)),
            ("<", Binding::Operator(Operator::Outdent)),
            ("=", Binding::Operator(Operator::Reindent)),
            ("D", Binding::LineOperator(Operator::Delete)),
            ("X", Binding::LineOperator(Operator::Delete)),
            ("C", Binding::LineOperator(Operator::Change)),
            ("Y", Binding::LineOperator(Operator::Yank)),
            ("p", put(false, PutStyle::Plain)),
            ("P", put(true, PutStyle::Plain)),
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
    // the same key leaves its Visual mode; the others switch between them
    let keys = [
        (chars("v"), Mode::Visual),
        (chars("V"), Mode::VisualLine),
        (vec![Key::ctrl('v')], Mode::VisualBlock),
    ];
    for mode in VISUAL_MODES {
        for (keys, target) in &keys {
            let target = if *target == mode {
                Mode::Normal
            } else {
                *target
            };
            keymap.bind(mode, keys, actions([Action::SetMode(target)]));
        }
    }
    let block = [
        ("I", Action::BlockInsert { append: false }),
        ("A", Action::BlockInsert { append: true }),
        ("O", Action::SwapBlockCorner),
    ];
    for (keys, action) in block {
        keymap.bind(Mode::VisualBlock, &chars(keys), actions([action]));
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
        for mode in [Mode::Insert, Mode::Replace] {
            keymap.bind(mode, &[key], actions([action.clone()]));
        }
    }
    for (c, action) in [
        ('w', Action::DeleteWordBefore),
        ('u', Action::DeleteLineBefore),
        ('o', Action::InsertModeCommand),
    ] {
        keymap.bind(Mode::Insert, &[Key::ctrl(c)], actions([action]));
    }
    keymap.bind(
        Mode::Insert,
        &[Key::ctrl('r')],
        Binding::AwaitChar(CharArgument::InsertRegister),
    );
}

fn bind_command_line(keymap: &mut Keymap) {
    for (key, action) in [
        (Key::plain(KeyCode::Esc), Action::SetMode(Mode::Normal)),
        (Key::ctrl('c'), Action::SetMode(Mode::Normal)),
        (Key::plain(KeyCode::Enter), Action::ExecuteCommandLine),
        (Key::plain(KeyCode::Backspace), Action::DeleteBackward),
        (Key::plain(KeyCode::Tab), Action::CompleteCommandLine),
    ] {
        keymap.bind(Mode::Command, &[key], actions([action]));
    }
    let history = |back, prefix| Action::CommandLineHistory { back, prefix };
    for (key, action) in [
        (Key::plain(KeyCode::Up), history(true, true)),
        (Key::plain(KeyCode::Down), history(false, true)),
        (Key::ctrl('p'), history(true, false)),
        (Key::ctrl('n'), history(false, false)),
    ] {
        keymap.bind(Mode::Command, &[key], actions([action]));
    }
}

/// LazyVim's own keys for tabs, quitting, new files and moving lines.
fn bind_lazyvim_extras(keymap: &mut Keymap) {
    let normal = Mode::Normal;
    for (keys, action) in [
        ("bd", Action::Command(ExCommand::CloseTab { force: false })),
        ("bo", Action::CloseOtherTabs),
        ("qq", Action::Command(ExCommand::QuitAll { force: false })),
        ("fn", Action::Command(ExCommand::NewFile)),
    ] {
        keymap.bind(
            normal,
            &chars(&format!("{LEADER}{keys}")),
            actions([action]),
        );
    }
    for (c, down) in [('j', true), ('k', false)] {
        for mode in [
            normal,
            Mode::Insert,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
        ] {
            let action = Action::MoveLines { down };
            let binding = if mode == normal {
                Binding::Repeat(action)
            } else {
                actions([action])
            };
            keymap.bind(mode, &[Key::alt(c)], binding);
        }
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
    // the "ui" toggles; LazyVim's <leader>uw is line wrap, so whitespace is W
    for (c, action) in [
        ('W', Action::ToggleWhitespace),
        ('L', Action::ToggleRelativeNumbers),
        ('p', Action::ToggleAutoPairs),
    ] {
        keymap.bind(
            Mode::Normal,
            &[Key::char(LEADER), Key::char('u'), Key::char(c)],
            actions([action]),
        );
    }
}

/// The Commit dialog: `<leader>gc`; inside, a file list (vim keys)
/// and a message box (typing).
fn bind_commit(keymap: &mut Keymap) {
    use CommitAction::*;
    let (files, diff, message) = (Mode::CommitFiles, Mode::CommitDiff, Mode::CommitMessage);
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
    // `<Space>` ticks and `j` / `k` move in the files and in the diff alike
    for mode in [files, diff] {
        for (key, action) in [
            (Key::char('j'), Down),
            (Key::char('k'), Up),
            (Key::plain(KeyCode::Down), Down),
            (Key::plain(KeyCode::Up), Up),
        ] {
            keymap.bind(mode, &[key], Binding::Repeat(Action::Commit(action)));
        }
        for (key, action) in [
            (Key::char(' '), Toggle),
            (Key::plain(KeyCode::Enter), ShowDiff),
            (Key::plain(KeyCode::Tab), NextPane),
            (Key::char('i'), Focus(Pane::Message)),
            (Key::char('q'), Close),
            // lazygit's keys, without a modifier
            (Key::char('c'), Commit),
            (Key::char('P'), CommitAndPush),
            (Key::char('A'), ToggleAmend),
        ] {
            keymap.bind(mode, &[key], actions([Action::Commit(action)]));
        }
    }
    for (mode, key, action) in [
        (files, Key::char('a'), ToggleGroup),
        (files, Key::char('l'), Open),
        (files, Key::char('h'), CloseOrUp),
        (files, Key::char('d'), RollBack),
        (files, Key::plain(KeyCode::Esc), Close),
        (diff, Key::char('v'), ToggleByLine),
        (diff, Key::plain(KeyCode::Esc), Back),
    ] {
        keymap.bind(mode, &[key], actions([Action::Commit(action)]));
    }
    // the message box is a small vim editor of its own (src/message_box.rs); these keys are
    // the dialog's, the rest go to it
    keymap.bind(
        message,
        &[Key::plain(KeyCode::Tab)],
        actions([Action::Commit(NextPane)]),
    );
    for mode in [files, diff, message] {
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
        (chars("j"), Next { forward: true }),
        (chars("k"), Next { forward: false }),
        (vec![Key::plain(KeyCode::Down)], Next { forward: true }),
        (vec![Key::plain(KeyCode::Up)], Next { forward: false }),
        (chars("l"), Side { right: true }),
        (chars("h"), Side { right: false }),
        (vec![Key::plain(KeyCode::Right)], Side { right: true }),
        (vec![Key::plain(KeyCode::Left)], Side { right: false }),
        (chars("z"), ToggleWhole),
        (chars("x"), AskRollBack),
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
    keymap.bind(
        Mode::Normal,
        &chars(&format!("{LEADER}ghp")),
        actions([Action::PreviewHunk]),
    );
    for (keys, is_whole_file) in [("ghb", false), ("ghB", true), ("ga", true)] {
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
    for (keys, action) in [
        ("j", Change { forward: true }),
        ("k", Change { forward: false }),
        ("l", Side { right: true }),
        ("h", Side { right: false }),
    ] {
        keymap.bind(view, &chars(keys), Binding::Repeat(Action::Merge(action)));
    }
    let keys = [
        (vec![Key::plain(KeyCode::Down)], Change { forward: true }),
        (vec![Key::plain(KeyCode::Up)], Change { forward: false }),
        (vec![Key::plain(KeyCode::Right)], Side { right: true }),
        (vec![Key::plain(KeyCode::Left)], Side { right: false }),
        (vec![Key::ctrl('d')], HalfPage { down: true }),
        (vec![Key::ctrl('u')], HalfPage { down: false }),
        (chars("gg"), ToEnd { bottom: false }),
        (chars("G"), ToEnd { bottom: true }),
        (chars("]c"), Change { forward: true }),
        (chars("[c"), Change { forward: false }),
        (chars(">>"), Take { yours: true }),
        (chars("<<"), Take { yours: false }),
        (chars("y"), Choose(Resolution::Ours)),
        (chars("t"), Choose(Resolution::Theirs)),
        (chars("b"), Choose(Resolution::OursThenTheirs)),
        (chars("x"), Choose(Resolution::Ignored)),
        (chars("u"), Undo),
        (vec![Key::plain(KeyCode::Enter)], Confirm),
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
        (chars(" "), Action::Git(Actions)),
        (chars("l"), Action::Git(Fold { open: true })),
        (chars("h"), Action::Git(Fold { open: false })),
        (chars("n"), Action::Git(New)),
        (chars("t"), Action::Git(TagCommit)),
        (chars("P"), Action::Git(ForcePush)),
        (chars("q"), Action::Git(Close)),
        (vec![Key::plain(KeyCode::Esc)], Action::Git(Back)),
        (chars("u"), Action::Remote(Operation::Update)),
        (chars("p"), Action::Remote(Operation::Push)),
        (chars("T"), Action::Remote(Operation::PushTags)),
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
    for (keys, tab) in [
        ("L", Action::NextTab),
        ("H", Action::PreviousTab),
        ("]b", Action::NextTab),
        ("[b", Action::PreviousTab),
    ] {
        keymap.bind(preview, &chars(keys), Binding::Repeat(tab));
    }
    // Neovim's key for the link under the cursor
    keymap.bind(preview, &chars("gx"), actions([Action::FollowLink]));
}

/// Split windows: vim's `<C-w>` keys, and LazyVim's `<leader>|`, `<leader>-`, `<leader>wd`
/// and `<C-h>` ... `<C-l>` (`<C-h>` from the leftmost window goes on to the Project tree).
/// They work on a Markdown preview too.
fn bind_windows(keymap: &mut Keymap) {
    for mode in [Mode::Normal, Mode::MarkdownPreview] {
        bind_windows_in(keymap, mode);
    }
}

fn bind_windows_in(keymap: &mut Keymap, mode: Mode) {
    let directions = [
        ('h', Direction::Left),
        ('j', Direction::Down),
        ('k', Direction::Up),
        ('l', Direction::Right),
    ];
    for (c, direction) in directions {
        let focus = || actions([Action::FocusWindow(direction)]);
        keymap.bind(mode, &[Key::ctrl(c)], focus());
        keymap.bind(mode, &[Key::ctrl('w'), Key::char(c)], focus());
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
        ('x', actions([Action::ExchangeWindow])),
        ('r', actions([Action::RotateWindows { forward: true }])),
        ('R', actions([Action::RotateWindows { forward: false }])),
        ('_', actions([Action::MaximizeWindow { vertical: false }])),
        ('|', actions([Action::MaximizeWindow { vertical: true }])),
        ('H', actions([Action::MoveWindowToEdge(Direction::Left)])),
        ('J', actions([Action::MoveWindowToEdge(Direction::Down)])),
        ('K', actions([Action::MoveWindowToEdge(Direction::Up)])),
        ('L', actions([Action::MoveWindowToEdge(Direction::Right)])),
    ];
    for (c, binding) in window_keys {
        keymap.bind(mode, &[Key::ctrl('w'), Key::char(c)], binding);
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
        keymap.bind(mode, &keys, Binding::Repeat(resize(vertical, cells)));
    }
    let equalize = actions([Action::EqualizeWindows]);
    keymap.bind(mode, &[Key::ctrl('w'), Key::char('=')], equalize);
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
        keymap.bind(mode, &[key], actions([resize(vertical, cells)]));
    }
    keymap.bind(mode, &[Key::char(LEADER), Key::char('|')], split_right());
    keymap.bind(mode, &[Key::char(LEADER), Key::char('-')], split_below());
    keymap.bind(
        mode,
        &chars(&format!("{LEADER}wd")),
        actions([Action::CloseWindow]),
    );
}

/// The popups: Search Everywhere on `<leader><space>` / `<leader>ff` (LazyVim's file finder),
/// its Text tab on `<leader>/` / `<leader>sg` (LazyVim's grep) and Replace in Files on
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
        (&[LEADER, 'f', 'r'], Action::OpenRecentFiles),
        (&[LEADER, ','], Action::OpenTabSwitcher),
        (&[LEADER, 'f', 'b'], Action::OpenTabSwitcher),
        (&[LEADER, 's', 'b'], Action::SearchFileLines),
        (&[LEADER, 's', 'R'], Action::ResumeSearch),
        (&[LEADER, 's', 'c'], Action::OpenCommandHistory),
        (&[LEADER, 'u', 's'], Action::OpenSettings),
    ];
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        let keys = chars(&format!("{LEADER}sw"));
        keymap.bind(mode, &keys, actions([Action::SearchWordInFiles]));
    }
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
    // most terminals send Ctrl+Shift+P as Ctrl+P
    let leader = [LEADER, 's', 'C'].map(Key::char);
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
        Mode::ProjectTree,
        Mode::MarkdownPreview,
    ] {
        for keys in [&[Key::ctrl('p')][..], &[Key::ctrl('P')], &leader] {
            keymap.bind(mode, keys, actions([Action::OpenPalette]));
        }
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
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
    ] {
        for (keys, spaces) in [("J", true), ("gJ", false)] {
            let join = Binding::Counted(CountedCommand::Join { spaces });
            keymap.bind(mode, &chars(keys), join);
        }
        for (c, subtract) in [('a', false), ('x', true)] {
            for (keys, progressive) in [
                (vec![Key::ctrl(c)], false),
                (vec![Key::char('g'), Key::ctrl(c)], true),
            ] {
                // g Ctrl+A only counts up across a selection
                if progressive && mode == Mode::Normal {
                    continue;
                }
                let add = CountedCommand::AddToNumber {
                    subtract,
                    progressive,
                };
                keymap.bind(mode, &keys, Binding::Counted(add));
            }
        }
        keymap.bind(
            mode,
            &chars("~"),
            Binding::Counted(CountedCommand::ToggleCase),
        );
        keymap.bind(mode, &chars("r"), Binding::AwaitChar(CharArgument::Replace));
    }
}

/// Folds: `za` `zo` `zO` `zv` `zc` `zR` `zM`, `zj` / `zk`, `[z` / `]z`, in Normal mode.
fn bind_folds(keymap: &mut Keymap) {
    use crate::action::FoldCommand::*;
    let keys = [
        ("za", Toggle),
        ("zo", Open),
        ("zO", OpenRecursive),
        ("zv", OpenAround),
        ("zc", Close),
        ("zR", OpenAll),
        ("zM", CloseAll),
        ("zj", NextStart),
        ("zk", PreviousEnd),
        ("[z", CurrentStart),
        ("]z", CurrentEnd),
    ];
    for (keys, command) in keys {
        keymap.bind(Mode::Normal, &chars(keys), actions([Action::Fold(command)]));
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
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
        Mode::MarkdownPreview,
    ] {
        for (keys, scroll) in keys.clone() {
            keymap.bind(
                mode,
                &keys,
                Binding::Counted(CountedCommand::Scroll(scroll)),
            );
        }
    }
}

/// Macros: `q{reg}` records, `@{reg}` plays. The `q` that ends a recording is caught by the
/// session before it gets here.
fn bind_macros(keymap: &mut Keymap) {
    for (c, argument) in [
        ('q', CharArgument::RecordMacro),
        ('@', CharArgument::PlayMacro),
    ] {
        keymap.bind(Mode::Normal, &[Key::char(c)], Binding::AwaitChar(argument));
    }
}

/// LazyVim's flash: `s` jumps to a label on a match of what is typed next, `S` picks a
/// syntax node around the cursor by its label; both also finish an operator.
fn bind_jump_labels(keymap: &mut Keymap) {
    for mode in [
        Mode::Normal,
        Mode::Visual,
        Mode::VisualLine,
        Mode::VisualBlock,
        Mode::OperatorPending,
    ] {
        for (c, nodes) in [('s', false), ('S', true)] {
            let motion = Motion::JumpLabels { nodes };
            keymap.bind(mode, &[Key::char(c)], Binding::Motion(motion));
        }
    }
}

fn put(before: bool, style: PutStyle) -> Binding {
    Binding::Put { before, style }
}

fn search_word(forward: bool, whole_word: bool) -> Binding {
    actions([Action::SearchWordUnderCursor {
        forward,
        whole_word,
    }])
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
