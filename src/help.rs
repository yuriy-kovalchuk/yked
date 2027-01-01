//! `:help`: every key and command, grouped the way a newcomer learns them.
//!
//! AGENTS.md section 4: whenever a key or `:` command is added or changed, update this table.
//! The tests below fail when a key binding or `:` command is missing from it.

/// A topic: a few lines on how it works, then its keys.
pub struct Section {
    pub title: &'static str,
    /// The modes its keys work in: the help's badge, and where the tests look for a key.
    pub modes: &'static [Mode],
    pub intro: &'static [&'static str],
    pub entries: &'static [Entry],
}

/// One row: the keys (in vim notation, `{char}` for "the char you type next") and what they do.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub keys: &'static [&'static str],
    pub what: &'static str,
    /// When you would use them, with an example; shown for the selected entry.
    pub example: Option<Example>,
}

/// An entry's use and an example of it.
#[derive(Debug, PartialEq, Eq)]
pub enum Example {
    /// Keys typed on a text: `before` and `after` mark the cursor with `|`, `keys` are typed
    /// as tests type them (`<Esc>`, `<C-v>`, a space is the space bar). A test types each
    /// one and checks it ends as `after`, in NORMAL mode.
    Text {
        why: &'static str,
        before: &'static str,
        keys: &'static str,
        after: &'static str,
    },
    /// For keys that don't change text: what to do, step by step.
    Steps {
        why: &'static str,
        steps: &'static str,
    },
}

const fn entry(keys: &'static [&'static str], what: &'static str) -> Entry {
    Entry {
        keys,
        what,
        example: None,
    }
}

impl Entry {
    /// With an example typed on a text (see `Example::Text`).
    const fn text(
        self,
        why: &'static str,
        before: &'static str,
        keys: &'static str,
        after: &'static str,
    ) -> Entry {
        Entry {
            example: Some(Example::Text {
                why,
                before,
                keys,
                after,
            }),
            ..self
        }
    }

    /// With an example told in steps (see `Example::Steps`).
    const fn steps(self, why: &'static str, steps: &'static str) -> Entry {
        Entry {
            example: Some(Example::Steps { why, steps }),
            ..self
        }
    }
}

use std::cell::{Cell, RefCell};

use crate::vim::Mode;

pub const SECTIONS: &[Section] = &[
    Section {
        title: "Start here",
        modes: &[
            Mode::Normal,
            Mode::Insert,
            Mode::Replace,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::ProjectTree,
        ],
        intro: &[
            "yked is a vim-style editor: what a key does depends on the mode you are in.",
            "The mode is always shown at the bottom left of the status bar.",
            "",
            "Modes",
            "  NORMAL   where you start: move around and give commands",
            "  INSERT   type text            i or a to enter, <Esc> to leave",
            "  VISUAL   select text          v (characters), V (lines), Ctrl+V (a block); <Esc>",
            "  REPLACE  type over the text   R to enter, <Esc> to leave",
            "",
            "Reading the keys in this help",
            "  Ctrl+R   hold Ctrl, press R   <Esc>    Escape",
            "  <CR>     Enter                <BS>     Backspace",
            "  <Tab>    Tab                  <F1>     F1",
            "  <Space>  the space bar. It is also the \"leader\" key that starts most shortcuts,",
            "           as in LazyVim: <Space>e, <Space><Space>, <Space>/ ...",
            "           Press <Space> (or Ctrl+W, for windows) and wait a moment: a small window",
            "           lists the keys that can follow and what they do (click one to run it).",
            "           <Esc> cancels.",
            "",
            "First keys to learn",
        ],
        entries: &[
            entry(
                &["i", "a"],
                "start typing before / after the cursor (INSERT mode)",
            )
            .text("add text where the cursor is", "a|c", "ib<Esc>", "a|bc"),
            entry(
                &["<Esc>", "Ctrl+C"],
                "back to NORMAL mode (in NORMAL: <Esc> clears search highlights)",
            )
            .steps(
                "stop typing, or get out of whatever mode you are in",
                "type some text, then <Esc>: the status bar says NORMAL again and keys move the cursor",
            ),
            entry(&[":w<CR>", "Ctrl+S"], "save the file")
                .steps(
                    "keep your changes on disk",
                    "edit, then Ctrl+S: the status bar says the file was written",
                ),
            entry(
                &[":q<CR>"],
                "close the file (or split window); in an empty editor, quit",
            )
            .steps(
                "you are done with a file",
                ":q<CR> closes it; with unsaved changes it refuses and says so",
            ),
            entry(
                &[":qa<CR>"],
                "quit (refused while a file has unsaved changes)",
            )
            .steps(
                "leave yked",
                ":qa<CR> quits; with unsaved changes it lists them instead, so nothing is lost",
            ),
            entry(
                &[":wq<CR>", ":q!<CR>"],
                "save and close / close and throw changes away",
            )
            .steps(
                "finish a file, keeping or dropping your edits",
                ":wq<CR> saves and closes; :q!<CR> closes and forgets the edits",
            ),
            entry(
                &["ZZ", "ZQ"],
                "the same as :x (save if changed, then close) / :q!",
            )
            .steps(
                "the same without typing a command",
                "ZZ saves (if changed) and closes the file; ZQ closes it throwing changes away",
            ),
            entry(&["u", "Ctrl+R"], "undo / redo")
                .text(
                    "take back a mistake, or bring it back",
                    "|abc",
                    "xxu",
                    "|bc",
                ),
            entry(
                &["Ctrl+Z"],
                "pause yked and go back to the shell; type fg there to come back",
            )
            .steps(
                "run a shell command and come back to the same place",
                "Ctrl+Z, run git status in the shell, then fg: yked is back as you left it",
            ),
            entry(&[":help<CR>", "<F1>", "<Space>sk"], "this help")
                .steps(
                    "look up a key you forgot",
                    "<F1>, type a word like delete to filter, <Esc> to close",
                ),
        ],
    },
    Section {
        title: "How vim commands work",
        modes: &[Mode::Normal, Mode::OperatorPending],
        intro: &[
            "Most commands are built like a sentence:  [count] operator [count] motion",
            "An operator says what to do (d = delete, c = change, y = copy), the motion says how far.",
            "  dw   delete to the next word        d3w / 3dw   delete three words",
            "  c$   change to the end of the line  yy          copy the whole line (operator twice)",
            "  ci\"  change inside the quotes       dap         delete a paragraph",
            "Text objects (iw, a\", i( ...) work after an operator or in VISUAL mode.",
            "A count before a motion repeats it: 5j moves five lines down. . repeats the last change.",
        ],
        entries: &[],
    },
    Section {
        title: "Moving the cursor (motions)",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::OperatorPending,
            Mode::MarkdownPreview,
        ],
        intro: &[
            "Motions work alone, after an operator (dw), and in VISUAL mode. All take a count.",
        ],
        entries: &[
            entry(
                &["h", "j", "k", "l"],
                "left, down, up, right (arrow keys work too)",
            )
            .text("move a little without leaving the home row", "|ab\ncd", "jl", "ab\nc|d"),
            entry(
                &["<Left>", "<Down>", "<Up>", "<Right>"],
                "the same with the arrows, in every mode",
            )
            .text("move the usual way, even while typing", "|ab\ncd", "<Down><Right>", "ab\nc|d"),
            entry(
                &["w", "b", "e"],
                "next word start / previous word start / word end",
            )
            .text("hop over words instead of letters", "|one two three", "we", "one tw|o three"),
            entry(
                &["W", "B", "E"],
                "the same for WORDs (anything between spaces)",
            )
            .text(
                "skip over punctuation in one go (a.b.c is one WORD)",
                "|a.b.c d",
                "W",
                "a.b.c |d",
            ),
            entry(&["ge", "gE"], "back to the end of the previous word / WORD")
                .text(
                    "go back to the end of the word before",
                    "one tw|o",
                    "ge",
                    "on|e two",
                ),
            entry(&["0", "^", "$"], "line start / first non-blank / line end")
                .text(
                    "go to the start or end of a line",
                    "  ab|c",
                    "^",
                    "  |abc",
                ),
            entry(&["<Home>", "<End>"], "line start / line end")
                .text(
                    "the line's ends with the usual keys",
                    "a|bc",
                    "<End>",
                    "ab|c",
                ),
            entry(&["|"], "column 1 of the line (5| column 5)")
                .text(
                    "go to an exact column",
                    "|abcdef",
                    "4|",
                    "abc|def",
                ),
            entry(
                &["+", "<CR>", "-"],
                "first non-blank of the next / next / previous line",
            )
            .text("go to the code on the next line, past its indent", "|a\n  b", "+", "a\n  |b"),
            entry(
                &["_"],
                "first non-blank of this line (3_ two lines down; d_ deletes the line)",
            )
            .text("go to where this line's code starts", "  a|b\nc", "_", "  |ab\nc"),
            entry(&["gg", "G"], "first line / last line (5G or 5gg: line 5)")
                .text(
                    "go to the top or bottom of the file",
                    "|a\nb\nc",
                    "G",
                    "a\nb\n|c",
                ),
            entry(&["M"], "the middle line of the window")
                .steps(
                    "go to the middle of what you see",
                    "M puts the cursor on the window's middle line, then j or k from there",
                ),
            entry(&["{", "}"], "previous / next empty line (paragraph)")
                .text(
                    "go to the next block of lines",
                    "|a\n\nb",
                    "}",
                    "a\n|\nb",
                ),
            entry(
                &["(", ")"],
                "previous / next sentence (ends at . ! or ? and a space)",
            )
            .text("go sentence by sentence in prose", "|One. Two.", ")", "One. |Two."),
            entry(&["%"], "jump between matching ( ) [ ] { }")
                .text(
                    "find the bracket that closes this one",
                    "|(a)",
                    "%",
                    "(a|)",
                ),
        ],
    },
    Section {
        title: "Jumping to a character",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::OperatorPending,
            Mode::MarkdownPreview,
        ],
        intro: &["These search past the end of the line, like LazyVim's flash."],
        entries: &[
            entry(&["f{char}", "F{char}"], "onto the next / previous {char}")
                .text(
                    "go straight to a character on the line",
                    "|a-b-c",
                    "f-",
                    "a|-b-c",
                ),
            entry(
                &["t{char}", "T{char}"],
                "just before the next / just after the previous {char}",
            )
            .text(
                "stop just before a character, to delete up to it with dt",
                "|ab-c",
                "t-",
                "a|b-c",
            ),
            entry(&[";", ","], "repeat the last f t F T forward / backward")
                .text(
                    "go on to the next one of the same character",
                    "|a-b-c",
                    "f-;",
                    "a-b|-c",
                ),
        ],
    },
    Section {
        title: "Jumping with labels (flash)",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::OperatorPending,
        ],
        intro: &[
            "s, then type a few letters of where you want to go: every match on the screen gets",
            "a coloured label, and typing a label jumps there. <CR> jumps to the nearest, <Esc>",
            "gives up. After an operator, it acts up to the label (ds, ys).",
        ],
        entries: &[
            entry(
                &["s"],
                "jump to a match of what you type next, by its label",
            )
            .text(
                "go to a spot you can see without counting words or lines",
                "|let total = sum(prices);",
                "spra",
                "let total = sum(|prices);",
            ),
            entry(
                &["S"],
                "select the code around the cursor (a call, a block, a function) by its label",
            )
            .steps(
                "select a whole function call or block in one go",
                "S shows a label at the start and end of each piece of code around the cursor; type one to select it, or use dS / yS",
            ),
        ],
    },
    Section {
        title: "Searching in the file",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::OperatorPending,
        ],
        intro: &[
            "Lowercase patterns ignore case, a capital makes the search exact (\\c / \\C force it).",
            "Patterns use vim's syntax: ( + ? | { are plain text; \\< \\> mark word edges.",
            "While typing a pattern, <Up> / <Down> bring back earlier ones starting with what you",
            "typed (Ctrl+P / Ctrl+N: all of them). They are kept when yked quits.",
        ],
        entries: &[
            entry(
                &["/", "?"],
                "search forward / backward: type the pattern, then <CR>",
            )
            .text("find text anywhere in the file", "|a b a", "/a<CR>", "a b |a"),
            entry(
                &["n", "N"],
                "next match down / up, even after ? (wraps around the file)",
            )
            .text(
                "step through every place a name is used",
                "|let total = 0;\ntotal += 1;",
                "/total<CR>n",
                "let total = 0;\n|total += 1;",
            ),
            entry(
                &["*", "#"],
                "search the word under the cursor forward / backward",
            )
            .text("find where else a name is used", "|foo x foo", "*", "foo x |foo"),
            entry(
                &["g*", "g#"],
                "the same, also finding it inside longer words",
            )
            .text("find a word also inside longer ones", "|foo foobar", "g*", "foo |foobar"),
            entry(
                &["gn", "gN"],
                "select the next / previous match (cgn, then . changes the next one)",
            )
            .text(
                "change matches one at a time, checking each",
                "|a foo foo",
                "/foo<CR>cgnx<Esc>",
                "a |x foo",
            ),
            entry(&["<Esc>", ":noh<CR>"], "hide the match highlights")
                .steps(
                    "the highlights are in the way after a search",
                    "<Esc> in NORMAL mode hides them; n brings them back",
                ),
            entry(
                &["d/foo<CR>"],
                "searches are motions too: delete up to the next foo",
            )
            .text("delete up to some text, however far", "|a b foo", "d/foo<CR>", "|foo"),
        ],
    },
    Section {
        title: "Toggles (<Space>u)",
        modes: &[
            Mode::Normal,
            Mode::ProjectTree,
            Mode::MarkdownPreview,
        ],
        intro: &["<Space>u and a pause lists these toggles; each applies to every window."],
        entries: &[
            entry(
                &["<Space>uL"],
                "line numbers counted from the cursor's line, or from the top (again)",
            )
            .steps(
                "see how far a line is, to jump there with 5j or delete it with d5j",
                "the line 5 rows down is numbered 5: type 5j to go there; <Space>uL shows 1, 2, 3 ... again",
            ),
            entry(
                &["<Space>up"],
                "brackets and quotes typed in pairs, or one at a time (again)",
            )
            .steps(
                "type a lone ( or \" in prose, where a pair gets in the way",
                "<Space>up, then type as usual: ( stays alone; <Space>up again brings the pairs back",
            ),
            entry(
                &["<Space>uW"],
                "show the spaces of an indent as faint dots and its tabs as arrows (again: hide them)",
            )
            .steps(
                "see how deep a line is, or tabs mixed with spaces in an indent",
                "<Space>uW: before a line's first character, a space shows as · and a tab as →; <Space>uW again hides them",
            ),
            entry(
                &["<Space>us"],
                "the panel of these toggles, the tree's and the theme, in one place; the project keeps them",
            )
            .steps(
                "set the toggles and the theme once, and have them kept for this project",
                "<Space>us opens the panel; <CR> flips a toggle or opens the themes, each shown as you move to it",
            ),
            entry(&["j", "k"], "in the settings panel: move down / up the rows")
                .steps(
                    "reach a toggle without leaving the home row",
                    "<Space>us opens the panel; j and k move, <CR> flips the row",
                ),
        ],
    },
    Section {
        title: "Scrolling and jumping back",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::MarkdownPreview,
        ],
        intro: &[
            "Jumps are the moves that go far: G gg M / ? n N * # % { } ( ) :42, opening a file or tab.",
            "Each window remembers them, so Ctrl+O takes you back to where you were.",
            "The view keeps 4 lines above and below the cursor and 8 columns beside it, so you",
            "always see what comes next.",
        ],
        entries: &[
            entry(
                &["Ctrl+D", "Ctrl+U"],
                "scroll half a page down / up, the cursor moving along (a count: lines)",
            )
            .steps(
                "read through a long file",
                "Ctrl+D moves half a window down, the cursor with it; Ctrl+U back up",
            ),
            entry(&["Ctrl+F", "Ctrl+B"], "scroll a page down / up")
                .steps(
                    "page through a file fast",
                    "Ctrl+F shows the next page; Ctrl+B the one before",
                ),
            entry(
                &["Ctrl+E", "Ctrl+Y"],
                "scroll the view a line down / up, the cursor staying on screen",
            )
            .steps(
                "see a line more without moving the cursor",
                "Ctrl+E scrolls the text up by a line; the cursor stays on its line while it shows",
            ),
            entry(
                &["zz", "zt", "zb"],
                "put the cursor's line in the middle / at the top / at the bottom",
            )
            .steps(
                "read what is around the cursor",
                "zz puts the cursor's line in the middle of the window, with the code around it",
            ),
            entry(
                &["Ctrl+O", "Ctrl+I", "<Tab>"],
                "back / forward through the jumps (<Tab> is Ctrl+I, except on Markdown)",
            )
            .text("go back after looking something up", "|a\nb\nc", "G<C-o>", "|a\nb\nc"),
            entry(
                &["g;", "g,"],
                "back / forward through the places you changed the text",
            )
            .text("go back to where you just edited", "|ab\ncd", "jxggg;", "ab\n|d"),
        ],
    },
    Section {
        title: "Folds",
        modes: &[Mode::Normal],
        intro: &[
            "A fold hides a block of code (a function, an if, a list) behind its first line. Every fold starts open.",
            "A closed fold shows as one line ending in ··· N lines: j and k step over it, a count counts it as one line, and dd or yy on it take all its lines.",
            "Searching, moving along the line or editing inside a closed fold opens it.",
        ],
        entries: &[
            entry(&["za"], "close the fold the cursor is in, or open it if closed")
                .steps(
                    "hide a long function you are not working on, and bring it back",
                    "on any line of the function, za: it shrinks to its first line; za again opens it",
                ),
            entry(
                &["zc", "zo"],
                "close / open the fold under the cursor (zc again: the one around it)",
            )
                .steps(
                    "close a block, then the function around it",
                    "inside an if, zc closes the if; zc again closes the whole function; zo opens it one level",
                ),
            entry(
                &["zO", "zv"],
                "open the fold and every fold inside it / just enough to show the cursor's line",
            )
                .steps(
                    "see everything in a closed fold at once",
                    "on a closed function, zO opens it and the blocks folded inside it",
                ),
            entry(&["zM", "zR"], "close / open every fold in the file")
                .steps(
                    "get an outline of a file: one line per function",
                    "zM: each top-level item shrinks to its first line; zR opens them all again",
                ),
            entry(&["zj", "zk"], "to the start of the next fold / the end of the previous one")
                .steps(
                    "hop from one function or block to the next",
                    "zj goes down to the first line of the next fold; zk up to the last line of the one before",
                ),
            entry(&["[z", "]z"], "to the first / last line of the fold the cursor is in")
                .steps(
                    "jump to where the function you are in starts or ends",
                    "anywhere in a function, [z goes to its first line and ]z to its closing line",
                ),
        ],
    },
    Section {
        title: "Marks",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::OperatorPending,
        ],
        intro: &[
            "A mark remembers a place: m and a letter sets it, ' or ` and the letter goes back.",
            "a to z belong to the file; A to Z remember the file too, so 'A opens it again.",
            "Marks move with the lines added or removed above them, and work after an operator",
            "(d'a deletes the lines up to mark a) and in a : range (:'a,'bs/x/y/).",
        ],
        entries: &[
            entry(
                &["m{char}"],
                "set mark {char} (a-z in this file, A-Z in any file)",
            )
            .text("remember a place, to come back or act up to it", "a\n|b\nc\nd", "maGd'a", "|a"),
            entry(
                &["'{char}", "`{char}"],
                "go to the mark's line (first non-blank) / to the mark itself",
            )
            .text("come back to a remembered place", "  a|b\nc", "mbj'b", "  |ab\nc"),
            entry(&["''", "``"], "back to where you were before the last jump")
                .text(
                    "go back after a big jump",
                    "|a\nb\nc",
                    "G''",
                    "|a\nb\nc",
                ),
            entry(
                &["'.", "'^", "'<", "'>"],
                "the last change / where INSERT ended / the last selection's start / end",
            )
            .text("go back to the last thing you changed", "|ab\ncd", "jxgg'.", "ab\n|d"),
        ],
    },
    Section {
        title: "Typing (INSERT mode)",
        modes: &[Mode::Insert, Mode::Replace, Mode::Normal],
        intro: &[
            "Brackets and quotes come in pairs: ( types () with the cursor between, and typing",
            "the ) steps over it; <BS> between them deletes both, <CR> between brackets opens an",
            "indented line. No pair before a word, inside a string or for an apostrophe after a",
            "letter. <Space>up turns this off.",
        ],
        entries: &[
            entry(&["i", "a"], "insert before / after the cursor")
                .text(
                    "type before or after the character under the cursor",
                    "|ac",
                    "ab<Esc>",
                    "a|bc",
                ),
            entry(
                &["I", "A"],
                "insert at the line's first non-blank / at its end",
            )
            .text(
                "add to the start or end of a line from anywhere on it",
                "  b|c",
                "Ia<Esc>",
                "  |abc",
            ),
            entry(
                &["o", "O"],
                "open a new line below / above (keeps the indent)",
            )
            .text("start a new line under or over this one", "|a", "ob<Esc>", "a\n|b"),
            entry(&["gi"], "insert where you last stopped typing")
                .text(
                    "go on typing where you stopped, after moving away",
                    "|ab",
                    "ix<Esc>$giy<Esc>",
                    "x|yab",
                ),
            entry(
                &["R"],
                "REPLACE mode: what you type takes the place of the text (<BS> brings it back)",
            )
            .text("type over text instead of pushing it along", "|abc", "Rxy<Esc>", "x|yc"),
            entry(&["<Esc>", "Ctrl+C"], "back to NORMAL mode")
                .text(
                    "stop typing",
                    "|",
                    "ia<C-c>",
                    "|a",
                ),
            entry(
                &["<CR>", "<Tab>"],
                "new line (keeps the indent) / indent with spaces",
            )
            .text("break a line while typing", "|", "ia<CR>b<Esc>", "a\n|b"),
            entry(&["<BS>", "<Del>"], "delete before / after the cursor")
                .text(
                    "fix a typo as you type",
                    "a|bc",
                    "i<BS><Esc>",
                    "|bc",
                ),
            entry(
                &["<Left>", "<Right>", "<Up>", "<Down>", "<Home>", "<End>"],
                "move the cursor while typing",
            )
            .text("move a little without leaving INSERT mode", "|ac", "i<Right>b<Esc>", "a|bc"),
            entry(
                &["Alt+J", "Alt+K"],
                "move this line down / up while typing",
            )
            .text(
                "move the line you are typing on, without leaving INSERT mode",
                "|b\na",
                "A,<M-j><Esc>",
                "a\nb|,",
            ),
            entry(
                &["Ctrl+W"],
                "delete the word before the cursor (first back to where you began typing)",
            )
            .text(
                "take back a word you just typed, without leaving INSERT mode",
                "|let x",
                "A = wrnog<C-w>wrong<Esc>",
                "let x = wron|g",
            ),
            entry(
                &["Ctrl+U"],
                "delete back to where you began typing, then to the indent",
            )
            .text(
                "start a line's text over, keeping its indent",
                "  |old text",
                "A<C-u>new<Esc>",
                "  ne|w",
            ),
            entry(&["Ctrl+R {reg}"], "type in a register's text (Ctrl+R 0: the last yank)").text(
                "reuse a word you copied while typing a new line",
                "|total",
                "yiwonew_<C-r>0 = 0<Esc>",
                "total\nnew_total = |0",
            ),
            entry(
                &["Ctrl+O {command}"],
                "one NORMAL mode command, then go on typing (Ctrl+O zz: centre the view)",
            )
            .text(
                "jump to the line's start to add something, without leaving INSERT mode",
                "|name",
                "A()<C-o>0fn <Esc>",
                "fn| name()",
            ),
        ],
    },
    Section {
        title: "Changing text",
        modes: &[
            Mode::Normal,
            Mode::OperatorPending,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
        ],
        intro: &[
            "Operators wait for a motion or text object; typing the operator twice takes lines.",
            "Undo is kept across restarts: after saving, a file opened again can still be undone.",
        ],
        entries: &[
            entry(&["d", "dd"], "delete (cut) / delete lines").text(
                "remove a word you don't want (dw), or a whole line (dd)",
                "keep |this text",
                "dw",
                "keep |text",
            ),
            entry(&["c", "cc"], "change: delete, then type / change lines").text(
                "replace a word with another: cw deletes it and starts typing",
                "let |old = 1",
                "cwnew<Esc>",
                "let ne|w = 1",
            ),
            entry(&["y", "yy"], "yank (copy) / copy lines").text(
                "copy a line to paste it below as a starting point",
                "|let a = 1",
                "yyp",
                "let a = 1\n|let a = 1",
            ),
            entry(
                &[">", "<", ">>", "<<"],
                "indent / outdent (2 spaces); doubled: the current line",
            )
            .text("indent a line or a block", "|a", ">>", "|  a"),
            entry(
                &["x", "X"],
                "delete the character under / before the cursor",
            )
            .text("delete a stray character", "a|bc", "x", "a|c"),
            entry(
                &["D", "C", "Y"],
                "delete / change / copy to the end of the line",
            )
            .text("drop the rest of a line", "a|bc", "D", "|a"),
            entry(
                &["p", "P"],
                "paste after / before (whole lines go below / above)",
            )
            .text("put back what you deleted or copied", "|ab", "xp", "b|a"),
            entry(
                &["gp", "gP"],
                "the same, leaving the cursor just after the pasted text",
            )
            .text("paste and carry on after it", "|ab", "ylgp", "aa|b"),
            entry(
                &["]p", "[p"],
                "paste lines below / above with this line's indent",
            )
            .text(
                "paste a line at the indent of where it goes",
                "  |a\nb",
                "jyyk]p",
                "  a\n  |b\nb",
            ),
            entry(&["J"], "join the next line onto this one")
                .text(
                    "pull the next line up onto this one",
                    "|a\nb",
                    "J",
                    "a| b",
                ),
            entry(
                &["gJ"],
                "join lines as they are, adding and removing no spaces",
            )
            .text("join lines exactly as they are", "|a\n b", "gJ", "a| b"),
            entry(
                &["Ctrl+A", "Ctrl+X"],
                "add 1 to / subtract 1 from the number under or after the cursor (5 Ctrl+A: 5)",
            )
            .text("bump a number without typing it", "|x 7", "<C-a>", "x |8"),
            entry(&["~"], "swap the case of the character under the cursor")
                .text(
                    "fix the case of a letter",
                    "|ab",
                    "~",
                    "A|b",
                ),
            entry(
                &["gu", "gU", "g~"],
                "lowercase / uppercase / swap case (guiw a word, gUU the line)",
            )
            .text("turn a word into capitals", "|ab cd", "gUiw", "|AB cd"),
            entry(
                &["gc", "gcc"],
                "comment out, or back in (gcip a paragraph, gcc the line)",
            )
            .steps(
                "switch code off for a moment without deleting it",
                "gcc on a line comments it out; gcc again brings it back; gcip does a paragraph",
            ),
            entry(
                &["gco", "gcO"],
                "add a comment line below / above and type in it",
            )
            .steps(
                "leave a note under a line of code",
                "on the line, gco opens // below it (in the file's comment style); type the note, <Esc>",
            ),
            entry(
                &["Alt+J", "Alt+K"],
                "move the line (or the selected lines) down / up, indenting it again",
            )
            .text(
                "put a line in a different place without cutting and pasting it",
                "|second\nfirst",
                "<M-j>",
                "first\n|second",
            ),
            entry(
                &["=", "=="],
                "indent lines again by their brackets (=ip a paragraph, == the line)",
            )
            .text("fix the indent of pasted code", "{\n|a\n}", "==", "{\n  |a\n}"),
            entry(
                &["gq", "gqq", "gw", "gww"],
                "wrap lines at 79 columns, comments too (gw keeps the cursor where it is)",
            )
            .steps(
                "tidy a long comment into short lines",
                "gqip on a paragraph rewraps it at 79 columns, keeping the // in front of each line",
            ),
            entry(
                &["r{char}"],
                "replace the character under the cursor with {char}",
            )
            .text("fix one wrong character", "|ab", "rx", "|xb"),
            entry(&["u", "Ctrl+R"], "undo / redo")
                .text(
                    "take back a change, or redo it",
                    "|ab",
                    "xu<C-r>",
                    "|b",
                ),
            entry(
                &["."],
                "repeat the last change (3. repeats it with count 3)",
            )
            .text("do the same change again somewhere else", "|aaa b", "x.", "|a b"),
            entry(&["&"], "do the last :s again on this line").text(
                "make the same replacement on another line",
                "|one\ntwo\none",
                ":s/one/two/g<CR>jj&",
                "two\ntwo\n|two",
            ),
        ],
    },
    Section {
        title: "Text objects",
        modes: &[
            Mode::OperatorPending,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
        ],
        intro: &[
            "Use them after an operator (diw, ca\", yi() or in VISUAL mode (viw).",
            "i = inside, a = around. When the cursor isn't inside one, the next one is used.",
        ],
        entries: &[
            entry(
                &["iw", "aw", "iW", "aW"],
                "a word / WORD (a also takes the space after it)",
            )
            .text("change or delete a whole word from inside it", "a f|oo b", "diw", "a | b"),
            entry(
                &["ip", "ap"],
                "a paragraph (a also takes the empty lines after it)",
            )
            .text("delete a whole paragraph", "|a\nb\n\nc", "dap", "|c"),
            entry(
                &["is", "as"],
                "a sentence (a also takes the spaces after it)",
            )
            .text("rewrite a sentence", "One. T|wo. Three.", "das", "One. |Three."),
            entry(
                &["i\"", "a\"", "i'", "a'", "i`", "a`"],
                "inside / around quotes",
            )
            .text("replace what a string holds", "x \"a|b\"", "di\"", "x \"|\""),
            entry(
                &["iq", "aq"],
                "inside / around the nearest quotes of any kind",
            )
            .text("empty a string, whatever its quotes", "f('a|b')", "diq", "f('|')"),
            entry(
                &["i(", "a(", "i)", "a)"],
                "inside / around ( ); i( keeps the spaces inside",
            )
            .text("replace a call's arguments", "f(a|, b)", "di(", "f(|)"),
            entry(&["i[", "a[", "i]", "a]"], "inside / around [ ]")
                .text(
                    "empty a list",
                    "[1|, 2]",
                    "di[",
                    "[|]",
                ),
            entry(&["i{", "a{", "i}", "a}", "iB", "aB"], "inside / around { }")
                .text(
                    "empty a block (i{ keeps the spaces inside, i} takes them)",
                    "{ a| }",
                    "di}",
                    "{|}",
                ),
            entry(&["i<", "a<", "i>", "a>"], "inside / around < >")
                .text(
                    "change what angle brackets hold",
                    "<a|b>",
                    "di<lt>",
                    "<|>",
                ),
            entry(&["ib", "ab"], "inside / around the nearest ( ) [ ] or { }")
                .text(
                    "act on the nearest brackets without saying which",
                    "f[(a|)]",
                    "dib",
                    "f[(|)]",
                ),
            entry(&["it", "at"], "inside / around an HTML or XML tag")
                .text(
                    "replace the text inside an HTML tag",
                    "<b>h|i</b>",
                    "dit",
                    "<b>|</b>",
                ),
            entry(
                &["ia", "aa"],
                "an argument / with its comma (one part between commas in brackets)",
            )
            .text(
                "drop one argument from a call, comma and all",
                "f(a, |b, c)",
                "daa",
                "f(a, |c)",
            ),
            entry(
                &["ih"],
                "the lines changed since the last commit around the cursor (in a git project)",
            )
            .steps(
                "copy, delete or select one change as a whole",
                "on a changed block (marked in the gutter), yih copies its lines; vih selects them",
            ),
            entry(
                &["if", "af"],
                "inside a function's body / the whole function (from the syntax tree)",
            )
            .steps(
                "rewrite a function's body, or delete a whole function",
                "in a code file, cif empties the body and starts typing there; daf deletes the function",
            ),
            entry(
                &["ic", "ac"],
                "inside / around a class, struct, enum, trait or impl",
            )
            .steps(
                "copy a whole struct or class",
                "with the cursor in it, yac copies it; vic selects what is between its braces",
            ),
        ],
    },
    Section {
        title: "Selecting (VISUAL mode)",
        modes: &[
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::Normal,
        ],
        intro: &["Select with motions or the mouse, then act on the selection."],
        entries: &[
            entry(
                &["v", "V", "Ctrl+V"],
                "select characters / whole lines / a block (press again to stop)",
            )
            .text("see what you act on before you act", "|abc", "vld", "|c"),
            entry(&["o"], "jump to the other end of the selection")
                .text(
                    "grow the selection at its other end",
                    "a|bcd",
                    "vlohd",
                    "|d",
                ),
            entry(&["gv"], "select the last selection again")
                .text(
                    "act again on what you just selected",
                    "|abc",
                    "vl<Esc>gvd",
                    "|c",
                ),
            entry(
                &["d", "x", "y", "c"],
                "delete / delete / copy / change the selection",
            )
            .text("replace a selected piece of text", "|abc", "vlc-<Esc>", "|-c"),
            entry(
                &["D", "X", "Y", "C"],
                "the same, on the selection's whole lines",
            )
            .text("delete the whole lines a selection touches", "a|b\nc", "vD", "|c"),
            entry(
                &[">", "<"],
                "indent / outdent (the selection stays for another press)",
            )
            .text(
                "indent several lines, as many times as needed",
                "|a\nb",
                "Vj><Esc>",
                "  a\n|  b",
            ),
            entry(&["u", "U"], "lowercase / uppercase the selection")
                .text(
                    "change the case of a selection",
                    "|ab",
                    "vlU",
                    "|AB",
                ),
            entry(&["gc"], "comment the selected lines out, or back in")
                .steps(
                    "switch several lines of code off",
                    "V, select the lines with j, then gc: each gets a comment marker; gc again removes them",
                ),
            entry(
                &["=", "gq", "gw"],
                "indent the selected lines again / wrap them at 79 columns",
            )
            .text("fix the indent of a few lines", "{\n|a\nb\n}", "Vj=", "{\n  |a\n  b\n}"),
            entry(
                &[":"],
                "a command on the selected lines: types '<,'> for you (:'<,'>s/a/b/)",
            )
            .text("replace only in the selected lines", "|a\na\na", "Vj:s/a/b/<CR>", "b\n|b\na"),
            entry(
                &["p", "P"],
                "replace the selection (p keeps the replaced text to paste later)",
            )
            .text("swap a word for one you copied", "|a b", "yiwwviwp", "a |a"),
            entry(
                &["J", "~", "r{char}"],
                "join lines / swap case / replace every character",
            )
            .text("replace every character of a selection", "|ab", "vlrx", "|xx"),
            entry(
                &["g Ctrl+A", "g Ctrl+X"],
                "add 1, 2, 3 ... line by line (Ctrl+A, Ctrl+X: the same to every line)",
            )
            .text("number lines 1, 2, 3", "|0\n0\n0", "VGg<C-a>", "|1\n2\n3"),
            entry(&["<Space>sw"], "find the selected text in every file")
                .steps(
                    "see where a phrase is used across the project",
                    "select it with v, then <Space>sw: the text search opens with it typed in",
                ),
            entry(&["<Esc>", "Ctrl+C"], "stop selecting")
                .text(
                    "give up on a selection",
                    "|ab",
                    "vl<Esc>",
                    "a|b",
                ),
        ],
    },
    Section {
        title: "Selecting a block (VISUAL block mode)",
        modes: &[Mode::VisualBlock],
        intro: &[
            "Ctrl+V selects a rectangle: the same columns on several lines. The keys above",
            "act on just those columns; these are its own.",
        ],
        entries: &[
            entry(
                &["I", "A"],
                "type before / after the block; <Esc> types it on every line too",
            )
            .text("type the same text on several lines", "|a\nb", "<C-v>jI-<Esc>", "|-a\n-b"),
            entry(&["$"], "stretch the block to the end of each line")
                .text(
                    "add text at the end of lines of different lengths",
                    "|a\nbc",
                    "<C-v>j$A;<Esc>",
                    "a|;\nbc;",
                ),
            entry(&["c"], "change the block: type its new text on every line")
                .text(
                    "replace a column of text",
                    "|ab\ncd",
                    "<C-v>jcx<Esc>",
                    "|xb\nxd",
                ),
            entry(&["O"], "go to the other corner on the same line")
                .steps(
                    "widen a block on its left side",
                    "Ctrl+V and l to select, O to go to the other corner, then h to widen it to the left",
                ),
            entry(
                &["p", "P"],
                "(in NORMAL mode) paste a copied block as a column, after / before the cursor",
            )
            .text("copy a column next to another", "|ab\ncd", "<C-v>jyP", "|aab\nccd"),
        ],
    },
    Section {
        title: "Macros",
        modes: &[Mode::Normal],
        intro: &[
            "A macro records keys once and types them again. The status bar shows recording @a",
            "while it records; a register holds the keys as text, so \"ap shows them and \"ayy",
            "takes them back after editing.",
        ],
        entries: &[
            entry(
                &["q{reg}"],
                "record the keys you type into a register (a to z); q stops",
            )
            .text(
                "do the same edit on many lines: record it on the first, play it on the rest",
                "|a\nb\nc",
                "qaI-<Esc>jq2@a",
                "-a\n-b\n|-c",
            ),
            entry(
                &["@{reg}"],
                "type a register's keys again (3@a three times); stops when a motion fails",
            )
            .text(
                "run a macro on every line left: a large count stops at the last line",
                "|a\nb\nc",
                "qaxjq99@a",
                "\n\n|",
            ),
            entry(&["@@"], "play the last played register again").text(
                "repeat a macro once more after checking what it did",
                "|ab\nab\nab",
                "qaxjq@a@@",
                "b\nb\n|b",
            ),
        ],
    },
    Section {
        title: "Registers and the clipboard",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
        ],
        intro: &[
            "Yanks and deletes go to the system clipboard, as in LazyVim: y here, paste anywhere.",
            "Put a register name before a command to use another place: \"ayy copies into a.",
        ],
        entries: &[
            entry(
                &["\"{reg}"],
                "use register {reg} for the next yank, delete or paste",
            )
            .text("keep a copy aside while you yank other things", "|a b", "\"ayiwW\"aP", "a |ab"),
            entry(
                &["\"a ... \"z"],
                "named registers; \"A ... \"Z add to them instead",
            )
            .text(
                "gather lines from several places, then paste them together",
                "|a\nb",
                "\"ayyj\"Ayy\"ap",
                "a\nb\n|a\nb",
            ),
            entry(&["\"0"], "the last yank (deletes don't change it)")
                .steps(
                    "paste what you copied after deleting something else",
                    "yiw on a word, diw on another: \"0p still pastes the copied word, not the deleted one",
                ),
            entry(
                &["\"_"],
                "throw away: delete without touching the clipboard",
            )
            .steps(
                "delete without losing what is on the clipboard",
                "\"_dd deletes the line and the clipboard keeps what you copied before",
            ),
            entry(&["\"+", "\"*"], "the system clipboard, by name")
                .steps(
                    "say the clipboard by name, as other editors' configs do",
                    "\"+yy copies the line to the clipboard; p already pastes from it",
                ),
        ],
    },
    Section {
        title: "Files and tabs",
        modes: &[Mode::Normal, Mode::ProjectTree, Mode::MarkdownPreview],
        intro: &[
            "Every open file has a tab at the top. Unsaved files show a dot. Closing the last tab",
            "goes to the project tree, to open the next file from.",
        ],
        entries: &[
            entry(&[":e {path}<CR>"], "open a file (or switch to its tab)")
                .steps(
                    "open a file whose path you know",
                    ":e src/main.rs<CR> opens it in a new tab",
                ),
            entry(&["H", "L"], "previous / next tab")
                .steps(
                    "go through your open files",
                    "L shows the next tab, H the one before",
                ),
            entry(
                &["Ctrl+^", "Ctrl+6"],
                "back to the file this window showed before (the alternate file)",
            )
            .steps(
                "flip between two files",
                "open a.rs then b.rs: Ctrl+^ goes back to a.rs, again to b.rs",
            ),
            entry(
                &["gf"],
                "open the file named under the cursor (from this file's folder or the project)",
            )
            .steps(
                "open a file a line names",
                "on mod/util.rs in a comment or an import, gf opens that file",
            ),
            entry(&["gx"], "open the web address under the cursor in the browser (asks first)")
                .steps(
                    "open a link from the code",
                    "on https://example.com, gx asks; y opens it in your browser, any other key leaves it",
                ),
            entry(&["[b", "]b"], "previous / next tab")
                .steps(
                    "go through your open files, LazyVim's way",
                    "]b shows the next tab, [b the one before",
                ),
            entry(&["Ctrl+S", ":w<CR>"], "save this file")
                .steps(
                    "keep your changes",
                    "Ctrl+S saves; the status bar says how many lines were written",
                ),
            entry(&[":wa<CR>"], "save every changed file")
                .steps(
                    "save everything before running the tests",
                    ":wa<CR> writes every changed file and says how many",
                ),
            entry(
                &[":bd<CR>", "<Space>bd"],
                "close this tab (:bd! throws its changes away)",
            )
            .steps(
                "close a file you are done with",
                "<Space>bd closes this tab; with unsaved changes it refuses, :bd!<CR> drops them",
            ),
            entry(
                &["<Space>bo"],
                "close the other tabs (those with unsaved changes stay)",
            )
            .steps(
                "tidy up after opening many files",
                "on the tab to keep, <Space>bo; the tabs left over have unsaved changes: save or :bd! them",
            ),
            entry(&["<Space>fn", ":enew<CR>"], "a new, empty file in a new tab").steps(
                "jot something down before deciding where it goes",
                "<Space>fn, type, then :w {path}<CR> names and saves it",
            ),
            entry(
                &["<Space>fr"],
                "pick from the files opened lately (kept between runs)",
            )
            .steps(
                "go back to a file you had open yesterday",
                "<Space>fr, type part of its name, <CR>",
            ),
            entry(
                &["<Space>,", "<Space>fb"],
                "pick one of the open files; the one shown before comes first",
            )
            .steps(
                "switch between two files quickly",
                "<Space>, then <CR> goes back to the file you came from",
            ),
            entry(&["<Space>qq"], "quit (asks first about unsaved changes)").steps(
                "close yked from anywhere",
                "<Space>qq; if a file has unsaved changes, :w them or :qa! to drop them",
            ),
        ],
    },
    Section {
        title: "Markdown preview",
        modes: &[Mode::MarkdownPreview],
        intro: &[
            "In a Markdown file (.md), <Tab> in NORMAL mode shows the rendered page instead of the",
            "text: headings, lists, tables, code in colour, GitHub alerts, footnotes, common HTML.",
            "It opens where the text's cursor was. The page is read-only; vim's motions and / search",
            "move on it (w b e 0 $ gg G f t ...), and you can copy from it. On a link, the message",
            "line shows where it goes; a click follows it. A double click selects a word. <Tab>",
            "again goes back to the text, at the part of the page you moved to. The window keys",
            "(Ctrl+H, Ctrl+W ...), H / L and every <Space> key work here too, as in the text.",
            "An .svg file's <Tab> shows the drawing instead of the markup, which stays as it was.",
            "Where the terminal shows images, a ```mermaid block is drawn: flowcharts, sequence,",
            "class, state, ER, use case, requirement, C4, architecture, block and Gantt diagrams,",
            "swimlanes, git graphs, mindmaps, timelines, journeys, kanban boards, tree views, and",
            "the charts (pie, XY, quadrant, radar, Sankey, treemap, packet, Venn), Wardley maps,",
            "event models, Cynefin, Ishikawa, railroad, ZenUML and agentflow diagrams, and JSON and",
            "YAML documents. y on the drawing copies its text.",
        ],
        entries: &[
            entry(&["<Tab>"], "show the rendered page / the text again")
                .steps(
                    "read a Markdown file as it will look",
                    "on a .md file, <Tab> shows the page with headings, lists and tables, and <Tab> again shows the text; on an .svg file it shows the drawing, and <Tab> again the markup",
                ),
            entry(
                &["h", "j", "k", "l"],
                "move on the page (arrows too; a count repeats)",
            )
            .steps(
                "read the page",
                "j and k move down and up the rendered lines, 5j five at a time",
            ),
            entry(
                &["v", "V"],
                "select chars / whole lines (again: stop selecting)",
            )
            .steps(
                "pick text off the rendered page",
                "v at the start, move to the end, then y to copy it",
            ),
            entry(
                &["y"],
                "copy the selection as shown; with none, the whole code block at the cursor",
            )
            .steps(
                "take a command or a snippet from a README",
                "on any line of a code block, y copies its code alone; V on a table's rows, y copies them as drawn",
            ),
            entry(
                &["/", "?", "n", "N"],
                "search the page forward / backward, next / previous match",
            )
            .steps(
                "find something on the page",
                "/install<CR> goes to the first match on the page, n to the next",
            ),
            entry(
                &["gx", "<CR>"],
                "follow the link at the cursor: a heading, a footnote, a web page, a file",
            )
            .steps(
                "follow a link without leaving the page",
                "on a link to a heading, <CR> goes there; a web link asks first, y opens the browser",
            ),
            entry(&["<Esc>"], "stop selecting")
                .steps(
                    "give up on a selection",
                    "<Esc> drops the selection and keeps the page",
                ),
            entry(&[":"], "type a command, as in the text (:q, :w ...)")
                .steps(
                    "save or close while reading",
                    ":q<CR> closes the file, as from the text",
                ),
        ],
    },
    Section {
        title: "Split windows",
        modes: &[Mode::Normal, Mode::MarkdownPreview],
        intro: &[
            "Show files side by side or one above the other. Each window has its own tabs;",
            "a split starts with just one file, and two windows on one file share its text as you edit.",
            "Closing a window moves its tabs to the window that takes focus, so no file is lost.",
            "A click in a window focuses it. Drag the divider between windows side by side, or the",
            "tab bar (past the tabs) of a window below another, to resize them. Opening or closing",
            "a window makes the windows of its split the same size again. Ctrl+W and a pause lists",
            "the window keys.",
        ],
        entries: &[
            entry(
                &["<Space>|", "Ctrl+W v", ":vs<CR>"],
                "split vertically: a new window to the right",
            )
            .steps(
                "look at two places in a file at once",
                "<Space>| splits the window; each half scrolls on its own",
            ),
            entry(
                &["<Space>-", "Ctrl+W s", ":sp<CR>"],
                "split horizontally: a new window below",
            )
            .steps(
                "see code above and below each other",
                "<Space>- splits the window; the new one goes below",
            ),
            entry(
                &[":vs {path}<CR>", ":sp {path}<CR>"],
                "split to a new window showing only that file",
            )
            .steps(
                "read a file next to the one you edit",
                ":vs src/lib.rs<CR> opens it in a new window on the right",
            ),
            entry(
                &["Ctrl+H", "Ctrl+J", "Ctrl+K", "Ctrl+L"],
                "focus the window left / below / above / right (Ctrl+H goes on into the tree)",
            )
            .steps(
                "move between windows",
                "Ctrl+L goes to the window on the right, Ctrl+H back to the left",
            ),
            entry(
                &["Ctrl+W h", "Ctrl+W j", "Ctrl+W k", "Ctrl+W l"],
                "focus the window left / below / above / right",
            )
            .steps(
                "move between windows, vim's way",
                "Ctrl+W then l goes to the window on the right",
            ),
            entry(&["Ctrl+W w"], "focus the next window, in turn")
                .steps(
                    "go round the windows",
                    "Ctrl+W w focuses the next window, round to the first",
                ),
            entry(
                &["<Space>wd", "Ctrl+W c", "Ctrl+W q", ":close<CR>"],
                "close this window (its tabs move to the next one)",
            )
            .steps(
                "close a window you no longer need",
                "<Space>wd closes it; its tabs move to the window that takes its place",
            ),
            entry(&["Ctrl+W o", ":only<CR>"], "close every other window")
                .steps(
                    "go back to one window",
                    "Ctrl+W o keeps this window and closes the rest",
                ),
            entry(
                &["Ctrl+W +", "Ctrl+W -"],
                "make the window a line taller / shorter (with a count: that many)",
            )
            .steps("give a window more lines", "5 Ctrl+W + makes it 5 lines taller"),
            entry(
                &["Ctrl+W >", "Ctrl+W <"],
                "make the window a column wider / narrower (with a count: that many)",
            )
            .steps("give a window more columns", "10 Ctrl+W > makes it 10 columns wider"),
            entry(
                &["Ctrl+<Up>", "Ctrl+<Down>"],
                "make the window 2 lines taller / shorter",
            )
            .steps("resize a window quickly", "Ctrl+<Up> a few times makes the window taller"),
            entry(
                &["Ctrl+<Right>", "Ctrl+<Left>"],
                "make the window 2 columns wider / narrower",
            )
            .steps("resize a window quickly", "Ctrl+<Right> a few times makes the window wider"),
            entry(&["Ctrl+W ="], "make every window the same size")
                .steps(
                    "even out windows after resizing",
                    "Ctrl+W = gives every window the same share again",
                ),
            entry(
                &["Ctrl+W _", "Ctrl+W |"],
                "make the window as tall / as wide as it can be",
            )
            .steps(
                "make one window as big as possible for a while",
                "Ctrl+W | widens it as far as it goes; Ctrl+W = evens them out again",
            ),
            entry(
                &["Ctrl+W x"],
                "swap the window with the next one (the focus stays in place)",
            )
            .steps(
                "put two windows the other way round",
                "Ctrl+W x swaps this window with the next one",
            ),
            entry(
                &["Ctrl+W r", "Ctrl+W R"],
                "rotate the windows of this row or column down / up",
            )
            .steps(
                "turn a row of windows round",
                "Ctrl+W r moves each window one place on, the last to the front",
            ),
            entry(
                &["Ctrl+W H", "Ctrl+W J", "Ctrl+W K", "Ctrl+W L"],
                "move the window to the far left / bottom / top / far right, full size",
            )
            .steps(
                "turn a side-by-side split into one above the other",
                "Ctrl+W J moves this window to the bottom, as wide as the screen",
            ),
            entry(
                &[":q<CR>"],
                "close this window (with one window left, close the file)",
            )
            .steps(
                "close a split window",
                ":q<CR> closes it; on the last window it closes the file",
            ),
        ],
    },
    Section {
        title: "Git",
        modes: &[Mode::Normal, Mode::Normal, Mode::ProjectTree, Mode::MarkdownPreview],
        intro: &[
            "Inside a git repository the status bar shows the branch after the mode, with ↓n",
            "incoming commits (as of the last Fetch or Update) and ↑n not pushed yet. File",
            "names are coloured: blue modified, green added, red untracked, olive ignored.",
            "The gutter marks lines changed since the last commit: a green bar for added lines,",
            "a blue bar for modified ones, a grey notch where lines were deleted. It follows",
            "your typing, and changes made outside yked (another terminal) show up too.",
        ],
        entries: &[
            entry(
                &["]h", "[h"],
                "jump to the next / previous changed block (wraps around)",
            )
            .steps(
                "review what you changed in a file",
                "]h goes to the next changed block, marked in the gutter; [h back",
            ),
            entry(&["]H", "[H"], "jump to the last / first changed block")
                .steps(
                    "start reviewing a file's changes from the top or the bottom",
                    "[H goes to the first changed block, ]H to the last",
                ),
            entry(
                &["<Space>ghp"],
                "show the diff against the last commit, at the change under the cursor",
            )
            .steps(
                "see what a changed block looked like before",
                "on a changed block, <Space>ghp opens the diff there; q closes it",
            ),
            entry(
                &["<Space>ghr"],
                "roll back the change under the cursor to the last commit (u undoes it)",
            )
            .steps(
                "undo one change you no longer want, as it was committed",
                "on a changed block, <Space>ghr puts back the committed lines; u brings your change back",
            ),
            entry(&["<Space>ghR"], "roll back every change in this file")
                .steps(
                    "start a file over from the last commit",
                    "<Space>ghR rolls back every change in the file; u undoes it",
                ),
            entry(
                &["<Space>ga", "<Space>ghB"],
                "git blame beside the lines: who last changed them and how long ago (again: hide)",
            )
            .steps(
                "find out who changed a line and when",
                "<Space>ga labels each run of lines; those of the cursor line's commit are lit",
            ),
            entry(
                &["click"],
                "on an annotation: its commit in the Git panel (newer changes are brighter)",
            )
            .steps(
                "see the commit behind an annotation",
                "with annotations shown, click one: the Git panel opens on that commit",
            ),
            entry(
                &["<Space>ghb"],
                "a card about the cursor's line: its last commit, and what the line was before",
            )
            .steps(
                "see why a line looks the way it does",
                "<Space>ghb opens the card; <CR> goes to the commit in the Git panel, y copies its hash",
            ),
            entry(
                &["<Space>gd"],
                "this file against the last commit, side by side (unsaved edits included)",
            )
            .steps(
                "check your changes before committing",
                "<Space>gd shows the file against the last commit, side by side; q closes it",
            ),
            entry(&["<Space>gc"], "open the Commit dialog (again: close it)")
                .steps(
                    "commit your work",
                    "<Space>gc opens the Commit dialog: tick files, type a message, Ctrl+C commits",
                ),
        ],
    },
    Section {
        title: "Git panel",
        modes: &[
            Mode::GitPanel,
            Mode::GitFilter,
            Mode::Normal,
            Mode::ProjectTree,
            Mode::MarkdownPreview,
        ],
        intro: &[
            "Branches, tags and remotes on the left; the log of every branch with its graph; under it",
            "the selected commit: its message, its files, and the selected file's diff. Older commits",
            "are read as you scroll. A remote branch you have here too shows once you type origin/.",
            "The Commit dialog, actions and diffs open over the panel; closing them comes back here.",
            "It follows commits, checkouts and fetches as they happen. A small terminal shows only the",
            "panes keys go to. Mouse: a click selects, a double click opens the actions or a file's",
            "diff, the wheel scrolls what is under it, the lines between panes can be dragged and the",
            "keys along the bottom clicked.",
        ],
        entries: &[
            entry(&["<Space>gg"], "open the Git panel")
                .steps(
                    "look at the history and branches",
                    "<Space>gg opens the panel; j goes through the commits, each shows under the log",
                ),
            entry(&["<Space>gf"], "the history of this file in the Git panel")
                .steps(
                    "see how this file changed over time",
                    "<Space>gf opens the panel with only the commits that touched this file",
                ),
            entry(&["<Tab>"], "next pane: branches, log, files, diff")
                .steps(
                    "move between the panel's panes",
                    "<Tab> goes from the log to the commit's files, then to the diff",
                ),
            entry(&["j", "k", "<Down>", "<Up>"], "move in the pane; in the diff: the next / previous change")
                .steps(
                    "go through commits or branches",
                    "j moves to the next commit in the Log",
                ),
            entry(
                &["Ctrl+D", "Ctrl+U", "gg", "G"],
                "half a page down / up, first / last",
            )
            .steps(
                "move far in a long log",
                "Ctrl+D moves half a page down the Log; G goes to the oldest commit shown",
            ),
            entry(
                &["<CR>"],
                "on a branch or tag: only its commits (again: all); a commit: its files; a file: its diff side by side",
            )
            .steps(
                "see what a commit changed",
                "<CR> on the commit goes to its files, <CR> on a file shows its diff side by side",
            ),
            entry(
                &["<Space>"],
                "the actions of the branch, tag, remote or commit, each with its key",
            )
            .steps(
                "take one commit from another branch",
                "<Space> on it, then p cherry-picks it; r reverts it, n starts a branch there, c looks at it",
            ),
            entry(&["l", "h"], "in the files: open the folder / close it, or go to the one above")
                .steps(
                    "fold away files you don't care about",
                    "h on a file goes to its folder, h again closes it; it stays closed in every commit",
                ),
            entry(
                &["n"],
                "new branch, tag or remote, as the group you are in; on a commit: a branch from it",
            )
            .steps(
                "start a branch from an older commit",
                "n on the commit, type the name, <CR>: made there and checked out",
            ),
            entry(
                &["/"],
                "filter the Log, or that pane's branch/tag/remote list (<CR> keep, <Esc> clear)",
            )
            .steps(
                "find a commit by its message or author",
                "/ then fix: the Log keeps only commits matching fix; <CR> keeps the filter",
            ),
            entry(
                &["<Left>", "<Right>", "<Home>", "<End>", "<BS>"],
                "while filtering: move in the filter (typing inserts there) / delete a character",
            )
            .steps(
                "fix a typo in the filter",
                "<Left> to the typo, <BS> to delete it, then type the right letter",
            ),
            entry(
                &["t"],
                "on a commit: give it a tag (type its name, Enter marks it)",
            )
            .steps(
                "mark a commit as a release",
                "t on a commit, type v1.0, <CR>: the commit gets that tag",
            ),
            entry(&["u", "p", "f"], "Update Project, Push, Fetch")
                .steps(
                    "sync with the remote from the panel",
                    "u updates the project, p pushes, f fetches; the status bar shows the progress",
                ),
            entry(&["T"], "Push Tags: send every tag to the remote")
                .steps("publish your release tags", "T sends every tag; a tag's own <Space> p just that one"),
            entry(
                &["P"],
                "Force Push: your branch over what is on the remote (asked about first)",
            )
            .steps(
                "replace the remote branch after a rebase",
                "P asks first, then pushes your branch over the remote one",
            ),
            entry(&["c"], "the Commit dialog")
                .steps(
                    "commit without leaving the panel",
                    "c opens the Commit dialog over the panel",
                ),
            entry(&["<Esc>"], "from the diff to the files, to the log; there it closes the panel")
                .steps("step back out of a commit", "<Esc> in the files goes back to the log"),
            entry(&["q"], "close the Git panel")
                .steps(
                    "go back to the code",
                    "q closes the panel",
                ),
        ],
    },
    Section {
        title: "Git Branches, Tags, Remotes",
        modes: &[Mode::Popup, Mode::Normal, Mode::ProjectTree, Mode::MarkdownPreview],
        intro: &[
            "<Space>gb, or a click on the branch in the status bar. The current branch comes first,",
            "then those worked on last. Each tells what is left to push or pull, how far it is",
            "from the main branch (merged: nothing of its own is left) and when its last commit was.",
            "Tags and remotes have tabs of their own. A remote branch you have here too shows once",
            "you type its remote: origin/. The Git panel (<Space>gg) opens the same actions.",
            "Push sends the branch only; Push Tags sends every tag, a tag's own action just that one.",
            "When local changes are in the way of a checkout, Smart Checkout puts them away,",
            "checks out, and brings them back. Unsaved files are saved first; open ones reload.",
            "Push, Update Project and Fetch run in the background. git never asks for a password",
            "here: use an ssh agent or a credential helper.",
        ],
        entries: &[
            entry(
                &["<Space>gb"],
                "open the Git Branches, Tags and Remotes popup",
            )
            .steps(
                "switch or create a branch",
                "<Space>gb lists them with their state; <CR> switches, <Space> shows more",
            ),
            entry(
                &["<Space>gu"],
                "Update Project: fetch, put local changes away, merge (or rebase), bring them back",
            )
            .steps(
                "get your teammates' changes",
                "<Space>gu fetches, merges them into your branch and keeps your own edits",
            ),
            entry(
                &["<Space>gp"],
                "Push the current branch (a new one starts following origin)",
            )
            .steps(
                "share your commits",
                "<Space>gp pushes the branch; a new branch starts following origin",
            ),
            entry(
                &["<Space>gt"],
                "Push Tags: send every tag to the remote (Push sends the branch only)",
            )
            .steps("publish the tags you made", "<Space>gt pushes every tag to the remote"),
            entry(&["<CR>"], "switch to the branch; on the current one, a tag or a remote: its actions")
                .steps(
                    "switch branches",
                    "<Space>gb, a few letters of the name, <CR>",
                ),
            entry(&["{name}<CR>"], "a name nothing has yet: create the branch, tag or remote")
                .steps(
                    "start new work",
                    "<Space>gb, type fix/typo and press <CR>: made from the current branch and checked out",
                ),
            entry(&["<Tab>"], "the next tab: Branches, Tags, Remotes")
                .steps("tag a release", "<Space>gb, <Tab>, type v1.0 and press <CR>"),
            entry(&["<Space>"], "the selected line's actions, each with its key")
                .steps(
                    "merge, rename or delete a branch",
                    "<Space> on it, then m to merge it, R to rename it or d to delete it",
                ),
            entry(&["j", "k"], "in the actions: the next / previous one")
                .steps(
                    "reach an action without leaving the home row",
                    "<Space> on a branch, then jj and <CR> for the third action",
                ),
            entry(&["<Esc>"], "back to the list; from the list, close")
                .steps(
                    "change your mind",
                    "<Esc> goes back to the list; <Esc> again closes the popup",
                ),
        ],
    },
    Section {
        title: "Commit dialog",
        modes: &[
            Mode::CommitFiles,
            Mode::CommitDiff,
            Mode::CommitMessage,
            Mode::Normal,
            Mode::ProjectTree,
            Mode::MarkdownPreview,
        ],
        intro: &[
            "Three panes: the changed files, the selected one's diff, and the message on top.",
            "<Tab> goes from one to the next. What is ticked is committed: ✓ whole, ◐ in part,",
            "○ not. Changed files start ticked, new files do not; ticking one adds it to git. Files",
            "stand under their folders, whose tick stands for every file in them.",
            "The message is a small vim editor: <Esc> gives NORMAL mode, with the usual motions,",
            "v / V, y, d, p and u; copy and paste share the clipboard with the editor. The number",
            "beside its first line turns red when that gets too long.",
            "Closing the dialog keeps the ticks and the message. The commit runs in the background;",
            "refused (a hook), the dialog stays. Mouse: a click picks a file, a line or a pane, one on",
            "a tick ticks it, and the keys along the bottom can be clicked.",
        ],
        entries: &[
            entry(&["<Tab>"], "the next pane: files, diff, message")
                .steps(
                    "go through a commit from start to end",
                    "pick the files, <Tab> to check the diff, <Tab> to write the message",
                ),
            entry(
                &["j", "k", "<Down>", "<Up>"],
                "the next / previous file; in the diff: the next / previous change",
            )
            .steps(
                "go through what changed",
                "j moves to the next file; its diff shows beside the list",
            ),
            entry(
                &["<Space>"],
                "tick or untick the file, or every file of the folder; in the diff: the change",
            )
            .steps(
                "commit only part of a file",
                "<Tab> to the diff, j to a change, <Space> leaves it out: the file shows ◐",
            ),
            entry(&["v"], "in the diff: go and tick line by line (again: whole changes)")
                .steps(
                    "leave a single line out of the commit",
                    "<Tab> to the diff, v, j to the line, <Space>",
                ),
            entry(&["a"], "tick or untick every file of the group")
                .steps(
                    "commit just one of many files",
                    "a unticks them all, then <Space> on the one",
                ),
            entry(&["Ctrl+D", "Ctrl+U"], "scroll the diff down / up")
                .steps(
                    "read a long diff",
                    "Ctrl+D scrolls the diff down half a page",
                ),
            entry(&["<CR>"], "the file's diff, side by side (q goes back); on a folder: open or close it")
                .steps(
                    "see a file's changes in full",
                    "<CR> on a file shows its diff side by side; q comes back",
                ),
            entry(&["h"], "in the files: close the folder, or go to the one above")
                .steps(
                    "fold away files you are done with",
                    "h on a file goes to its folder, h again closes it; l opens it",
                ),
            entry(&["l"], "in the files: open the file in the editor (closes the dialog), or the folder")
                .steps(
                    "fix something you spot before committing",
                    "l on a file opens it in the editor and closes the dialog",
                ),
            entry(&["i"], "write the message (<Tab> goes back to the files)")
                .steps(
                    "write the commit message",
                    "i, type the message, <Tab> to go back to the files",
                ),
            entry(
                &["<Esc>"],
                "in the message: NORMAL mode, then the files; in the diff: the files",
            )
            .steps(
                "edit the message with vim keys",
                "<Esc> in the message gives NORMAL mode: dw, cw, u all work",
            ),
            entry(
                &["v", "V", "y", "d", "p"],
                "in the message's NORMAL mode: select, copy, cut, paste (as in the editor)",
            )
            .steps("move words around in the message", "V on a line, d, then p elsewhere"),
            entry(
                &["Ctrl+A", "A"],
                "Amend: rewrite the last commit (starts from its message); A outside the message",
            )
            .steps(
                "fix the last commit",
                "Ctrl+A turns Amend on: the message starts as the last one's, and committing rewrites it",
            ),
            entry(
                &["Ctrl+C", "c"],
                "commit the ticked files (Ctrl+C also while typing); with no message, write one first",
            )
            .steps(
                "make the commit",
                "type the message, then Ctrl+C: the ticked files are committed",
            ),
            entry(
                &["Ctrl+P", "P"],
                "commit, then push (Ctrl+P also while typing)",
            )
            .steps("commit and share in one go", "Ctrl+P commits, then pushes the branch"),
            entry(
                &["d"],
                "in the files: roll the file back to the last commit (asks first; its changes are lost)",
            )
            .steps(
                "throw away a file's changes",
                "d on the file, confirm: it is back as in the last commit",
            ),
            entry(
                &["<Esc>", "q"],
                "close the dialog (a click outside it does too)",
            )
            .steps(
                "close the dialog without committing",
                "q closes it; nothing is committed",
            ),
        ],
    },
    Section {
        title: "Conflicts and merging",
        modes: &[
            Mode::MergeView,
            Mode::Popup,
            Mode::Normal,
            Mode::ProjectTree,
            Mode::MarkdownPreview,
        ],
        intro: &[
            "When a merge, rebase, Update Project or Smart Checkout stops at conflicts, the",
            "Conflicts dialog opens: the files to resolve; resolved ones stay, ticked. A merge window",
            "shows Yours | Result | Theirs (the result below in a narrow terminal); changes that don't",
            "conflict are already in the result, red rows are conflicts, a bar marks the current one.",
            "When none are left, a merge goes on to the Commit dialog (its message ready); a rebase",
            "continues with c. The keys along the bottom can be clicked.",
        ],
        entries: &[
            entry(&["<Space>gm"], "open the Conflicts dialog")
                .steps(
                    "resolve the files a merge left in conflict",
                    "<Space>gm lists them, with what each side did",
                ),
            entry(
                &["y", "t"],
                "in the dialog: Accept Yours / Accept Theirs for the whole file",
            )
            .steps(
                "take one side for a whole file",
                "y keeps your version of the file, t takes theirs",
            ),
            entry(
                &["<CR>", "m"],
                "in the dialog: open the merge window for the file",
            )
            .steps(
                "resolve a file change by change",
                "<CR> opens yours, the result and theirs side by side",
            ),
            entry(&["a"], "in the dialog: abort the merge or rebase; asks first, a again says yes")
                .steps(
                    "give up on a merge that went wrong",
                    "a, then a again: the branch is back as before the merge",
                ),
            entry(&["c"], "in the dialog, all resolved: continue the rebase")
                .steps(
                    "go on with a rebase once the conflicts are fixed",
                    "c continues the rebase with the next commit",
                ),
            entry(
                &["j", "k", "]c", "[c"],
                "merge window: next / previous change (in the dialog, j and k: file)",
            )
            .steps(
                "go through the conflicts in a file",
                "j goes to the next change in the merge window",
            ),
            entry(
                &["y", "t", "b", "x"],
                "merge window: yours, theirs, both or neither for the current change",
            )
            .steps(
                "resolve a conflict",
                "y keeps your lines, t theirs, b both, x the text from before; then the next conflict",
            ),
            entry(&["u"], "merge window: take the last choice back")
                .steps(
                    "change your mind",
                    "u undoes the choice and goes back to its conflict",
                ),
            entry(
                &[">>", "<<"],
                "take yours / theirs too: one after the other keeps both, in that order",
            )
            .steps(
                "keep both sides, theirs first",
                "<< takes theirs; once more on that change, >> adds yours after it",
            ),
            entry(&["<CR>", "Ctrl+S"], "merge window: save the result, the file is resolved")
                .steps(
                    "finish a file",
                    "<CR> saves the result; with conflicts left it goes to the next one",
                ),
            entry(
                &["q", "<Esc>"],
                "close the merge window, nothing saved; asks once you made choices",
            )
            .steps(
                "leave the merge for later",
                "q asks, <CR> leaves, <Esc> stays",
            ),
        ],
    },
    Section {
        title: "Diff viewer",
        modes: &[Mode::DiffView, Mode::MergeView],
        intro: &[
            "The last commit on the left, the current text on the right, line by line. Changed",
            "rows are blue (the changed characters brighter), added green, removed grey; a darker",
            "row is a gap opposite them. Long unchanged stretches are folded. A bar marks the change",
            "you went to; the keys along the bottom can be clicked.",
        ],
        entries: &[
            entry(
                &["j", "k", "<Down>", "<Up>"],
                "next / previous change; through a tall one first",
            )
            .steps("read what changed", "j goes to the next change, round to the first"),
            entry(&["h", "l", "<Left>", "<Right>"], "long lines: move to the left / right")
                .steps(
                    "read the end of a long line",
                    "l moves both sides, h moves back",
                ),
            entry(&["z"], "diff: show the whole file (again: fold what didn't change)")
                .steps(
                    "see a change in its surroundings",
                    "z shows every line, the change stays in sight",
                ),
            entry(&["Ctrl+D", "Ctrl+U"], "scroll half a page down / up")
                .steps(
                    "read a long diff",
                    "Ctrl+D scrolls half a page down",
                ),
            entry(&["gg", "G"], "to the top / bottom")
                .steps(
                    "go to the start or end of the diff",
                    "G shows its last lines",
                ),
            entry(
                &["]c", "[c", "]h", "[h"],
                "next / previous change (wraps around)",
            )
            .steps("jump from change to change", "]c goes to the next change, round to the first"),
            entry(
                &[">>", "do"],
                "roll back the current change: in the editor (<Space>gd), or on disk (Commit dialog)",
            )
            .steps(
                "undo one change from the diff",
                ">> on a change puts back the committed lines",
            ),
            entry(&["x"], "diff: roll the current change back too; on disk it asks first")
                .steps(
                    "undo one change without a slip",
                    "x puts the committed lines back; in the Commit dialog's diff, x again confirms",
                ),
            entry(&["q", "<Esc>"], "close, back to where you were")
                .steps(
                    "go back",
                    "q closes the diff",
                ),
        ],
    },
    Section {
        title: "Project tool window",
        modes: &[Mode::ProjectTree, Mode::Normal, Mode::MarkdownPreview],
        intro: &[
            "The file tree on the left. yked FOLDER opens with it. While it shows, the file you",
            "edit is selected in it, its folders opened. Renaming an open file keeps its tab (and",
            "unsaved changes); deleting one closes its tab. Hidden files (.env) and files git",
            "ignores (target/) are left out, as in LazyVim, until H / I; searches follow the tree.",
        ],
        entries: &[
            entry(
                &["<Space>e"],
                "show and focus the tree; hide it if it has focus",
            )
            .steps(
                "browse the project's files",
                "<Space>e shows the tree and focuses it; <Space>e again hides it",
            ),
            entry(
                &["Ctrl+H", "Ctrl+L"],
                "move focus to the tree (from the leftmost window) / back to the editor",
            )
            .steps(
                "go between the tree and the code",
                "Ctrl+H from the leftmost window goes to the tree; Ctrl+L back",
            ),
            entry(&["j", "k", "<Down>", "<Up>"], "move down / up")
                .steps(
                    "go through the files",
                    "j moves to the next row",
                ),
            entry(&["gg", "G"], "first / last row")
                .steps(
                    "go to the top or bottom of the tree",
                    "gg selects the first row",
                ),
            entry(
                &["l", "<Right>"],
                "open a file, expand a folder, or step into it",
            )
            .steps("open a folder or a file", "l on a folder expands it; l on a file opens it"),
            entry(&["<CR>"], "open a file, or expand / collapse a folder")
                .steps(
                    "open a file, or fold a folder",
                    "<CR> on a file opens it; on a folder it opens or closes it",
                ),
            entry(
                &["h", "<Left>"],
                "collapse a folder, or go up to its parent",
            )
            .steps(
                "fold a folder back",
                "h on an open folder closes it; on a file, goes to its folder",
            ),
            entry(&["q"], "hide the tree").steps("make room for the code", "q hides the tree"),
            entry(&["<Esc>"], "back to the editor (the tree stays)")
                .steps(
                    "go back to the code and keep the tree",
                    "<Esc> focuses the editor; the tree stays shown",
                ),
            entry(&[":"], "type a command (:w, :q ...) from the tree")
                .steps(
                    "save or quit without leaving the tree",
                    ":wa<CR> saves every file",
                ),
            entry(
                &["Ctrl+V", "Ctrl+S"],
                "open the file in a new split window to the right / below",
            )
            .steps(
                "open a file next to the one you edit",
                "Ctrl+V on a file opens it in a split on the right",
            ),
            entry(
                &["a"],
                "new file in the selected folder (src/a.rs makes src too; end with / for a folder)",
            )
            .steps(
                "make a new file or folder",
                "a, type src/util.rs, <CR>: the file is made, and src too if needed",
            ),
            entry(&["r"], "rename the selected file or folder")
                .steps(
                    "rename a file",
                    "r, type the new name, <CR>; its open tab follows",
                ),
            entry(
                &["d"],
                "delete the selected file or folder (asks first; it can't be undone)",
            )
            .steps("delete a file", "d, then confirm; there is no undo"),
            entry(
                &["y"],
                "copy the selected file or folder (until pasted or copied over)",
            )
            .steps("duplicate a file", "y on it, then p on a folder: a copy goes there"),
            entry(&["x"], "cut the selected file or folder, to move it with p")
                .steps(
                    "move a file to another folder",
                    "x on it, then p on the folder",
                ),
            entry(
                &["p"],
                "paste the copied or cut item into the selected folder, or beside the selected file; a name already taken proposes one with -new",
            )
            .steps(
                "put a copied or cut file somewhere",
                "p on a folder puts it inside; a taken name gets -new",
            ),
            entry(
                &["u"],
                "read the folders again (files changed outside yked)",
            )
            .steps("see files made outside yked", "u reads the folders again"),
            entry(
                &["H"],
                "hidden files (.env, .config/) shown or not, here and in searches",
            )
            .steps("see dotfiles like .env", "H shows hidden files; H again hides them"),
            entry(
                &["I"],
                "files git ignores (target/, *.log) shown or not, here and in searches",
            )
            .steps(
                "see build output and other ignored files",
                "I shows what git ignores; I again hides it",
            ),
        ],
    },
    Section {
        title: "Popups",
        modes: &[Mode::Popup],
        intro: &[
            "Search Everywhere, Find / Replace in Files, Git Branches, Conflicts, the tree's file",
            "dialogs and this help are popups over the editor. They share these keys; typing",
            "letters filters or searches.",
            "The mouse works too: a click selects, a double click opens, the wheel scrolls, and a",
            "click outside closes the popup.",
        ],
        entries: &[
            entry(
                &["<Down>", "<Up>", "Ctrl+N", "Ctrl+P", "Ctrl+J", "Ctrl+K"],
                "move down / up through the list",
            )
            .steps(
                "pick another result",
                "Ctrl+N moves to the next result without leaving the typed text",
            ),
            entry(&["<CR>"], "open or pick the selected item")
                .steps(
                    "take the result",
                    "<CR> opens the selected file or match",
                ),
            entry(
                &["<BS>", "Ctrl+W", "Ctrl+U"],
                "delete a character / a word / everything typed",
            )
            .steps("start the search over", "Ctrl+U clears what you typed"),
            entry(
                &["<Left>", "<Right>", "<Home>", "<End>"],
                "move the cursor in the typed text; typing inserts where it is",
            )
            .steps(
                "fix a letter in the middle of what you typed",
                "<Left> to it, then type or <BS>",
            ),
            entry(
                &["<Esc>", "Ctrl+C"],
                "close (Git Branches: back to the list first)",
            )
            .steps("close the popup", "<Esc> closes it; nothing is opened"),
            entry(
                &["<Tab>"],
                "switch tab or field, where the popup has them (in this help: next section)",
            )
            .steps(
                "switch what the popup searches",
                "<Tab> in Search Everywhere goes from Files to Text",
            ),
        ],
    },
    Section {
        title: "Command palette",
        modes: &[
            Mode::Normal,
            Mode::Visual,
            Mode::VisualLine,
            Mode::VisualBlock,
            Mode::ProjectTree,
            Mode::MarkdownPreview,
            Mode::Popup,
        ],
        intro: &[
            "The toggles, git, files, edits, searches, windows and themes in one list, each found by",
            "its name or what others call it, with its own keys beside it. What you ran last comes",
            "first; what can't run now is left out. Many terminals send Ctrl+Shift+P as Ctrl+P, and",
            "some keep it for themselves; Ctrl+P and <Space>sC work in all of them.",
            "Only here: copying the file's path, showing it in the tree, renaming or deleting it from",
            "its tab, trimming trailing spaces, and changing the language it is coloured as.",
        ],
        entries: &[
            entry(
                &["Ctrl+P", "Ctrl+Shift+P", "<Space>sC"],
                "open the command palette",
            )
            .steps(
                "do something whose key you don't remember",
                "Ctrl+P, type pull, <CR>: Update Project runs",
            ),
            entry(
                &["<CR>"],
                "run the selected command; a toggle flips and the list stays open",
            )
            .steps(
                "set a few toggles in one go",
                "Ctrl+P, type show, <CR> flips the selected one; <Down> <CR> the next; <Esc> closes",
            ),
        ],
    },
    Section {
        title: "Search Everywhere",
        modes: &[Mode::Popup, Mode::Normal, Mode::ProjectTree, Mode::MarkdownPreview],
        intro: &[
            "Find a file by typing parts of its name; Tab switches to searching the text. The files",
            "shown lately come first until you type. Names have their git colour and letter, and",
            "when there is room the selected file, or the code around a match, shows too.",
            "How the Text tab searches is under \"Find and Replace in Files\".",
        ],
        entries: &[
            entry(&["<Space><Space>", "<Space>ff"], "open Search Everywhere")
                .steps(
                    "open a file by part of its name",
                    "<Space><Space>, type mainrs, <CR>: src/main.rs opens",
                ),
            entry(&["<Tab>"], "switch between the Files and Text tabs")
                .steps(
                    "search the files' text instead of their names",
                    "<Tab> to Text, type a word: every line with it shows",
                ),
            entry(&["<CR>"], "open the result")
                .steps(
                    "go to the result",
                    "<CR> opens the file at that line",
                ),
        ],
    },
    Section {
        title: "Find and Replace in Files",
        modes: &[Mode::Popup, Mode::Normal, Mode::ProjectTree, Mode::MarkdownPreview],
        intro: &[
            "Search the text of every project file, on Search Everywhere's Text tab; results show",
            "the line and a preview.",
            "Unsaved text in open tabs is searched too; .gitignore'd and binary files are skipped.",
            "Each match is within one line, and the search stops at 1,000 matches.",
            "",
            "Case (Cc, Ctrl+T)",
            "  Off: a lowercase query ignores case (foo finds Foo); one capital makes it exact",
            "  (Foo finds only Foo). On: every query matches case exactly.",
            "Whole words (W, Ctrl+E)",
            "  The query only as a whole word: id finds `let id`, not idle or uid.",
            "Regex (.*, Ctrl+G)",
            "  Off: every character is searched as typed, so a.b( finds just that text.",
            "  On: the query is a regular expression (Rust regex syntax). Examples:",
            r"    fn \w+         a function name       ^\s*//          a line that is a comment",
            r"    colou?r        color or colour       \d{3,}          three digits or more",
            r"    (foo|bar)Id    fooId or barId        \.unwrap\(\)    every .unwrap()",
            r"  Not supported: lookarounds (?=...) and backreferences \1.",
            "",
            "Replacing (<Space>sr)",
            "  Type the search, <Tab>, then the replacement; Ctrl+R replaces the selected match,",
            "  Ctrl+A all of them. Open tabs change as one undo step (u undoes it), other files on disk.",
            "  Without regex the replacement is used as typed. With regex it can use the groups:",
            "  $1, $2 ... by number, ${name} for (?<name>...), $0 the whole match, $$ a dollar.",
            r"    search (\w+)=(\w+)   replace $2=$1      a=b becomes b=a",
            r"    search (\w+)         replace ${1}_old   name becomes name_old",
            "  Write ${1}x, not $1x, when a letter, digit or _ follows: $1x means a group named 1x.",
            "",
            "Which files: hidden (.env) and git-ignored ones (target/) are skipped, as in LazyVim;",
            "H / I in the Project tool window take them in.",
            "",
        ],
        entries: &[
            entry(&["<Space>/", "<Space>sg"], "search the files' text (Search Everywhere's Text tab)")
                .steps(
                    "find where something is used in the project",
                    "<Space>/, type the name: every match shows with its line; <CR> opens one",
                ),
            entry(&["<Space>sw"], "search the files' text for the word under the cursor")
                .steps(
                    "find every use of a name without typing it",
                    "on a function's name, <Space>sw lists every line that has it",
                ),
            entry(
                &["<Space>sb"],
                "search the text of this file only (Ctrl+D: the whole project)",
            )
            .steps(
                "find a line in a long file and see the others like it",
                "<Space>sb, type a word: each line of this file that has it shows; <CR> goes there",
            ),
            entry(
                &["<Space>sR"],
                "open the last search again (Search Everywhere or Replace in Files), as you left it",
            )
            .steps(
                "go back to the results you were working through",
                "after <Esc> closed Search Everywhere, <Space>sR brings it back with the same text",
            ),
            entry(&["<Space>sc"], "the commands you ran before; <CR> runs one again")
                .steps(
                    "run an earlier : command without typing it again",
                    "<Space>sc, type part of it to narrow the list, <CR> runs the one marked",
                ),
            entry(&["<Tab>"], "in the commands you ran before: change the one marked before running it")
                .steps(
                    "run nearly the same command again",
                    "<Space>sc, pick a :s command, <Tab> puts it after the : to edit; <CR> runs it",
                ),
            entry(&["<Space>sr"], "open Replace in Files")
                .steps(
                    "rename something across the project",
                    "<Space>sr, type the old name, <Tab>, the new one, then Ctrl+A <CR> to replace all",
                ),
            entry(
                &["Ctrl+T", "Ctrl+E", "Ctrl+G"],
                "toggle match case (Cc) / whole words (W) / regex (.*)",
            )
            .steps("narrow a search down", "Ctrl+E for whole words: id no longer finds valid"),
            entry(
                &["Ctrl+D"],
                "search the whole project or only the current file's folder",
            )
            .steps(
                "search only near the file you edit",
                "Ctrl+D limits the search to this file's folder; again: the whole project",
            ),
            entry(
                &["<Tab>"],
                "Replace in Files: switch between the search and the replacement",
            )
            .steps("type the replacement", "<Tab> goes to the replacement field and back"),
            entry(
                &["Ctrl+R", "Ctrl+A"],
                "replace the selected match / replace all (asks first)",
            )
            .steps(
                "replace one match or all of them",
                "Ctrl+R replaces the selected match only; Ctrl+A, then <CR>, every one shown",
            ),
            entry(&["<CR>"], "open the file at the match")
                .steps(
                    "look at a match in its file",
                    "<CR> opens the file at that line",
                ),
        ],
    },
    Section {
        title: "Commands (type : first)",
        modes: &[Mode::Command, Mode::Normal],
        intro: &[
            "Type : in NORMAL mode, the command, then <CR>. <Esc> or Ctrl+C cancels, <BS> edits.",
            "A range before a command picks lines: 3,7  % (all)  . (this one)  $ (the last)  .+2",
            "In :s, {old} is a pattern as with /. In {new}: & the match, ~ the last replacement,",
            "\\1 its first \\( \\) group, \\r a line break, \\u \\U \\l \\L change the case.",
            "After the last /: g every match, i / I ignore / match case, e no error, c ask each time.",
        ],
        entries: &[
            entry(
                &["<Up>", "<Down>"],
                "an earlier / later command starting with what you typed (kept across restarts)",
            )
            .steps(
                "run a long command again, or fix one that went wrong",
                ":s<Up> brings back the last :s command; edit it and press <CR>",
            ),
            entry(&["Ctrl+P", "Ctrl+N"], "an earlier / later command, whatever you typed")
                .steps(
                    "go through every command you ran, newest first",
                    ": then Ctrl+P Ctrl+P shows the command before the last one",
                ),
            entry(
                &["<Tab>"],
                "complete the command's name, or a file after :e :w :sp :vs :sav; again: the next",
            )
            .steps(
                "type less, and see which commands or files there are",
                ":e src/m<Tab> fills in src/main.rs; the choices show above, <Tab> again for the next",
            ),
            entry(&[":w"], "save (also :write)")
                .steps(
                    "save the file",
                    ":w<CR> writes it and says how many lines",
                ),
            entry(
                &[":w!"],
                "save over what another program changed in the file (:w refuses then)",
            )
            .steps(
                "keep your version when a file also changed outside yked",
                ":w<CR> says the file changed on disk; :w!<CR> writes yours, :e!<CR> takes the other",
            ),
            entry(
                &[":w {path}"],
                "write a copy to {path} (:w! over an existing file); a new file takes the name",
            )
            .steps(
                "keep a copy before a risky change, or name a file made with :ene",
                ":w backup.rs<CR> writes the text there; you go on editing the same file",
            ),
            entry(&[":sav new.rs"], "save under a new name, and keep editing it there")
                .steps(
                    "start a new file from an existing one",
                    ":sav other.rs<CR> writes other.rs and the tab now edits it; the old file stays",
                ),
            entry(&[":wa"], "save every changed file")
                .steps(
                    "save every file at once",
                    ":wa<CR> writes all changed files",
                ),
            entry(
                &[":q"],
                "close this split window, else this file; in an empty editor, quit",
            )
            .steps(
                "close what you are done with",
                ":q<CR> closes the split, or the file when there is no split",
            ),
            entry(&[":qa"], "quit; refused while any file has unsaved changes")
                .steps(
                    "leave yked",
                    ":qa<CR> quits if nothing is unsaved",
                ),
            entry(
                &[":q!", ":qa!"],
                "close the file / quit, throwing unsaved changes away",
            )
            .steps(
                "leave without saving experiments",
                ":qa!<CR> quits and drops every unsaved change",
            ),
            entry(
                &[":wq", ":x"],
                "save, then close as :q does (:x only writes when there are changes)",
            )
            .steps(
                "save and close in one go",
                ":x<CR> writes only if something changed, then closes",
            ),
            entry(&[":wqa", ":xa"], "save every changed file and quit")
                .steps(
                    "save everything and leave",
                    ":xa<CR> writes every changed file and quits",
                ),
            entry(&[":e {path}"], "open a file (or switch to its tab)")
                .steps(
                    "open a file by its path",
                    ":e README.md<CR> opens it",
                ),
            entry(
                &[":e", ":e!"],
                "reload this file / reload it dropping its changes",
            )
            .steps(
                "see a file a tool changed on disk",
                ":e!<CR> reads it again, dropping your unsaved edits",
            ),
            entry(
                &[":bd", ":bd!"],
                "close this tab / close it dropping its changes",
            )
            .steps("close a tab", ":bd<CR> closes it; :bd!<CR> even with unsaved changes"),
            entry(&[":bn", ":bp"], "next / previous tab")
                .steps(
                    "go through tabs by command",
                    ":bn<CR> shows the next tab",
                ),
            entry(
                &[":vs", ":sp"],
                "split the window side by side / one above the other",
            )
            .steps("split the window", ":vs<CR> puts a second window beside this one"),
            entry(
                &[":vs {path}", ":sp {path}"],
                "split to a new window showing only that file",
            )
            .steps(
                "open a file beside the one you edit",
                ":sp notes.md<CR> opens it in a window below",
            ),
            entry(
                &[":close", ":only"],
                "close this window / every other window",
            )
            .steps("tidy up windows", ":only<CR> closes every window but this one"),
            entry(&[":ene"], "a new, empty file in a new tab")
                .steps(
                    "jot something down",
                    ":ene<CR> opens an empty tab to type into",
                ),
            entry(&[":noh"], "hide search highlights")
                .steps(
                    "hide search highlights",
                    ":noh<CR> clears them until the next search",
                ),
            entry(
                &[":s/{old}/{new}/g"],
                "replace {old} with {new} on this line (g: every match, c: ask about each)",
            )
            .text("replace text on the current line", "|a a", ":s/a/b/g<CR>", "|b b"),
            entry(
                &[":s/{old}/{new}/gc"],
                "ask at each match: y replace, n skip, a all the rest, q stop, l this one, then stop",
            )
            .text(
                "replace only some of the matches",
                "|a a a",
                ":s/a/b/gc<CR>yny",
                "|b a b",
            ),
            entry(
                &["\\u", "\\U", "\\l", "\\L", "\\e", "~"],
                "in {new}: next letter / the rest upper case, lower case likewise, \\e stops; ~ the last {new}",
            )
            .text(
                "capitalise words while replacing them",
                "|one two",
                ":s/\\w\\+/\\u&/g<CR>",
                "|One Two",
            ),
            entry(&[":%s/{old}/{new}/g"], "the same on every line")
                .text(
                    "rename something throughout the file",
                    "|a\na",
                    ":%s/a/b/g<CR>",
                    "b\n|b",
                ),
            entry(&[":s", ":&", ":&&"], "the last :s again (:&& keeps its flags)").text(
                "repeat a replacement you just made, on other lines",
                "|one\ntwo\none",
                ":s/one/two/g<CR>jj:&&<CR>",
                "two\ntwo\n|two",
            ),
            entry(
                &[":d", ":y"],
                "delete / yank the range's lines (:d a leaves them in register a)",
            )
            .text(
                "drop a line you typed in the wrong place",
                "kept\n|gone\nkept",
                ":d<CR>",
                "kept\n|kept",
            ),
            entry(
                &[":m 42", ":t 42", ":co 42"],
                "move / copy the range's lines below line 42 (:m 0 puts them on top)",
            )
            .text(
                "move a line below the one it belongs after",
                "|first\nsecond",
                ":1m 2<CR>",
                "second\n|first",
            ),
            entry(
                &[":>", ":<"],
                "indent / unindent the range's lines (one level per > or <)",
            )
            .text(
                "indent several lines at once",
                "|if x:\ny",
                ":1,2><CR>",
                "|  if x:\n  y",
            ),
            entry(
                &[":g/{pat}/d", ":v/{pat}/d"],
                "run a command on each line that matches / doesn't match {pat}",
            )
            .steps(
                "fix or drop every line with the same mistake",
                ":g/todo/d drops every line with todo in it; :g/todo/s/todo/done/ rewrites them \
                 all; :v/kept/d drops the others.",
            ),
            entry(
                &[":'<,'>s/{old}/{new}/g"],
                "the same on the selected lines (: in VISUAL types the '<,'>)",
            )
            .text("replace only in a few lines", "|a\na\na", "Vj:s/a/b/<CR>", "b\n|b\na"),
            entry(&[":42", ":$"], "go to line 42 (any number) / the last line")
                .text(
                    "go to a line an error message names",
                    "|a\nb\nc",
                    ":2<CR>",
                    "a\n|b\nc",
                ),
            entry(&[":help", ":h"], "this help").steps("look up keys", ":h<CR> opens this help"),
            entry(&[":settings"], "the panel of this project's toggles and theme")
                .steps(
                    "set the toggles once, kept for this project",
                    ":settings<CR> opens the panel; <CR> flips a toggle or opens the theme picker",
                ),
            entry(
                &[":sus", ":st"],
                "pause yked like Ctrl+Z (also :suspend, :stop)",
            )
            .steps("drop to the shell for a moment", ":sus<CR>, run a command, fg to come back"),
            entry(
                &["<CR>", "<Esc>", "Ctrl+C", "<BS>"],
                "run / cancel / cancel / delete a character",
            )
            .steps(
                "run or cancel what you typed after :",
                "<CR> runs it; <Esc> cancels; <BS> on an empty line cancels too",
            ),
        ],
    },
    Section {
        title: "Mouse",
        modes: &[],
        intro: &[],
        entries: &[
            entry(
                &["click"],
                "move the cursor, pick a tree row, a tab, a search result, a Commit dialog file",
            )
            .steps("point at what you want", "click in the text to put the cursor there"),
            entry(
                &["click a link"],
                "on a Markdown preview: follow it; on an annotation: its commit in the Git panel",
            )
            .steps(
                "follow a link in the preview",
                "click it: a heading scrolls into view, a web link opens the browser",
            ),
            entry(
                &["click a Git panel row"],
                "selects that line; a Log line asks what to do with its commit, elsewhere a double click opens it",
            )
            .steps("pick a commit with the mouse", "click a Log line: its actions show"),
            entry(&["drag"], "select text in the editor (VISUAL mode)")
                .steps(
                    "select text with the mouse",
                    "drag over it: VISUAL mode starts, then y copies",
                ),
            entry(
                &["drag the │"],
                "a divider: the Project tool window's right edge, or between the Git panel's panes",
            )
            .steps("make the tree or a Git panel pane wider", "drag the line between them"),
            entry(&["double-click"], "select a word, or open a file / result")
                .steps(
                    "select a word or open an item",
                    "double-click a word: it is selected",
                ),
            entry(&["wheel"], "scroll")
                .steps(
                    "scroll without moving the cursor first",
                    "turn the wheel over any window or list",
                ),
            entry(
                &["Shift+drag"],
                "your terminal's own selection (Option+drag on macOS)",
            )
            .steps(
                "copy what yked shows, even outside the text",
                "Shift+drag selects with the terminal's own selection",
            ),
        ],
    },
    Section {
        title: "This help",
        modes: &[Mode::Normal, Mode::ProjectTree, Mode::Popup, Mode::MarkdownPreview],
        intro: &[
            "Type to filter: a key like Ctrl+R or a word like delete. The list on the left shows",
            "each section and how many keys it has; the badges after a title name the modes its",
            "keys work in. Under the keys: when to use the selected one, and an example. The help",
            "opens at the section about where you are (the Project tree, the Git panel ...).",
        ],
        entries: &[
            entry(
                &[":help<CR>", "<F1>", "<Space>sk"],
                "open (at the section about where you are)",
            )
            .steps(
                "find a key",
                "<F1>, type part of what you want (delete, split): only matching keys stay",
            ),
            entry(&["<Tab>"], "the next section")
                .steps(
                    "read the help section by section",
                    "<Tab> jumps to the next section",
                ),
            entry(
                &["<Down>", "<Up>"],
                "select the next / previous key (the other Popups keys work too)",
            )
            .steps(
                "learn how and when to use a key",
                "<Down> to a key: what it is for and an example show under the list",
            ),
        ],
    },
];

/// One row of the help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Title(&'static str),
    Text(&'static str),
    Entry(&'static Entry),
    Blank,
}

/// The help popup: the rows, filtered by what is typed, and the selected one.
pub struct Help {
    query: String,
    /// The cursor's char offset into the query.
    cursor: usize,
    rows: Vec<Row>,
    /// An entry's row; or a title's, right after going to its section, to read it from the top.
    selected: usize,
    /// The first screen line shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    /// The section was gone to: drawing puts its title at the top, once.
    pub is_section_top: Cell<bool>,
    /// The row each screen line drawn belongs to, for clicks.
    pub drawn: RefCell<Vec<usize>>,
}

/// A section in the help's list on the left: its title and how many of its keys show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub title: &'static str,
    pub entries: usize,
    /// Its title's row.
    pub row: usize,
}

impl Help {
    #[cfg(test)]
    pub fn open() -> Self {
        Self::open_at(SECTIONS[0].title)
    }

    /// The help scrolled to the section titled `title` (the first, if there is none).
    pub fn open_at(title: &str) -> Self {
        let mut help = Self {
            query: String::new(),
            cursor: 0,
            rows: Vec::new(),
            selected: 0,
            scroll: Cell::new(0),
            is_section_top: Cell::new(true),
            drawn: RefCell::new(Vec::new()),
        };
        help.refresh();
        if let Some(section) = help.sections().iter().find(|listed| listed.title == title) {
            help.selected = section.row;
        }
        help
    }

    /// The typed query as the rows are matched against it: lowercase, `<c-r>` as `ctrl+r`;
    /// empty when nothing is typed.
    pub fn pattern(&self) -> String {
        vim_ctrl_as_written(&self.query.trim().to_lowercase())
    }

    /// The sections shown, in order.
    pub fn sections(&self) -> Vec<Listed> {
        let mut sections: Vec<Listed> = Vec::new();
        for (row, line) in self.rows.iter().enumerate() {
            match line {
                Row::Title(title) => sections.push(Listed {
                    title,
                    entries: 0,
                    row,
                }),
                Row::Entry(_) => {
                    if let Some(last) = sections.last_mut() {
                        last.entries += 1;
                    }
                }
                Row::Text(_) | Row::Blank => {}
            }
        }
        sections
    }

    /// Which of `sections()` the selected row belongs to.
    pub fn current_section(&self) -> usize {
        self.sections()
            .iter()
            .rposition(|listed| listed.row <= self.selected)
            .unwrap_or(0)
    }

    /// `<Tab>`: the next section, from its top (after the last, the first again).
    pub fn next_section(&mut self) {
        let sections = self.sections();
        if sections.is_empty() {
            return;
        }
        let next = (self.current_section() + 1) % sections.len();
        self.selected = sections[next].row;
        if !self.pattern().is_empty() {
            // no explanation to read: straight to its first match
            self.selected += 1;
        }
        self.is_section_top.set(true);
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The selected entry; none while a section is read from its title.
    pub fn selected_entry(&self) -> Option<&'static Entry> {
        match self.rows.get(self.selected) {
            Some(Row::Entry(entry)) => Some(entry),
            _ => None,
        }
    }

    /// Goes `by` entries down, or up when negative.
    pub fn move_by(&mut self, by: isize) {
        let entries: Vec<usize> = (0..self.rows.len())
            .filter(|&row| matches!(self.rows[row], Row::Entry(_)))
            .collect();
        let before = entries.partition_point(|&row| row < self.selected);
        // from a title, the first one down is the entry after it
        let from = if by > 0 && self.selected_entry().is_none() {
            before as isize - 1
        } else {
            before as isize
        };
        let last = entries.len().saturating_sub(1) as isize;
        let to = from.saturating_add(by).clamp(0, last);
        if let Some(&row) = entries.get(to as usize) {
            self.selected = row;
        }
    }

    /// A click on screen line `line` of the list.
    pub fn select(&mut self, line: usize) {
        let row = self.drawn.borrow().get(line).copied();
        if let Some(row) = row.filter(|&row| matches!(self.rows[row], Row::Entry(_))) {
            self.selected = row;
        }
    }

    /// Everything when the query is empty; otherwise the matching entries under their titles.
    fn refresh(&mut self) {
        let query = self.pattern();
        self.rows.clear();
        for section in SECTIONS {
            let matching: Vec<&'static Entry> = section
                .entries
                .iter()
                .filter(|entry| query.is_empty() || entry_matches(entry, &query))
                .collect();
            if !query.is_empty() && matching.is_empty() {
                continue;
            }
            self.rows.push(Row::Title(section.title));
            if query.is_empty() && !section.intro.is_empty() {
                self.rows
                    .extend(section.intro.iter().map(|line| Row::Text(line)));
                if !section.entries.is_empty() {
                    self.rows.push(Row::Blank);
                }
            }
            for entry in matching {
                self.rows.push(Row::Entry(entry));
            }
            self.rows.push(Row::Blank);
        }
        // the first match; with nothing typed, the first section from its title
        self.selected = usize::from(!query.is_empty() && !self.rows.is_empty());
        self.scroll.set(0);
    }
}

/// The section titled `title`.
pub fn section(title: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|section| section.title == title)
}

/// The help writes Ctrl keys as `Ctrl+R`; a query in vim's way (`<c-r>`) finds them too.
fn vim_ctrl_as_written(query: &str) -> String {
    let mut written = query.to_string();
    while let Some(start) = written.find("<c-") {
        let rest = &written[start + 3..];
        let mut chars = rest.chars();
        let (Some(c), Some('>')) = (chars.next(), chars.next()) else {
            break;
        };
        written.replace_range(start..start + 3 + c.len_utf8() + 1, &format!("ctrl+{c}"));
    }
    written
}

fn entry_matches(entry: &Entry, query: &str) -> bool {
    entry.what.to_lowercase().contains(query)
        || entry
            .keys
            .iter()
            .any(|keys| keys.to_lowercase().contains(query))
}

impl crate::popup::QueryInput for Help {
    fn typed(&self) -> &str {
        &self.query
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.refresh();
    }

    fn cursor(&self) -> usize {
        self.cursor.min(self.query.chars().count())
    }

    fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.query.chars().count());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Key;
    use crate::popup::QueryInput;
    use crate::vim::{default_keymap, ex};

    /// What stands for "the thing you type next" in the help's keys.
    const PLACEHOLDERS: [&str; 4] = ["{char}", "{reg}", "{path}", "{command}"];

    /// Every key in the help, as written there, with the placeholders taken off.
    fn documented() -> Vec<String> {
        documented_in(|_| true)
    }

    /// The keys of the sections `wanted` picks.
    fn documented_in(wanted: impl Fn(&Section) -> bool) -> Vec<String> {
        SECTIONS
            .iter()
            .filter(|section| wanted(section))
            .flat_map(|section| section.entries.iter())
            .flat_map(|entry| entry.keys.iter())
            .map(|keys| {
                let bare = PLACEHOLDERS
                    .iter()
                    .fold(keys.to_string(), |keys, placeholder| {
                        keys.replace(placeholder, "")
                    });
                bare.trim_end().to_string()
            })
            .collect()
    }

    /// AGENTS.md section 4: every key binding, in every mode, must be in the help, in a
    /// section for that mode.
    #[test]
    fn every_key_binding_is_in_the_help() {
        let mut missing: Vec<String> = default_keymap()
            .sequences()
            .into_iter()
            .map(|(mode, keys)| {
                let written = Key::sequence_notation(&keys);
                (mode, written.replace("<lt>", "<"))
            })
            .filter(|(mode, written)| {
                !documented_in(|section| section.modes.contains(mode)).contains(written)
            })
            .map(|(mode, written)| format!("{mode:?}: {written}"))
            .collect();
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "add these to src/help.rs:\n{}",
            missing.join("\n")
        );
    }

    /// AGENTS.md section 4: every `:` command must be in the help, and the help names only
    /// real ones.
    #[test]
    fn every_command_is_in_the_help_and_every_listed_one_exists() {
        let documented = documented();
        for name in ex::NAMES {
            assert!(
                documented.contains(&format!(":{name}")),
                "add :{name} to src/help.rs"
            );
        }
        let commands = SECTIONS
            .iter()
            .find(|section| section.title.starts_with("Commands"))
            .expect("a Commands section");
        for keys in commands.entries.iter().flat_map(|entry| entry.keys.iter()) {
            if let Some(command) = keys.strip_prefix(':') {
                assert!(
                    ex::parse(command).is_ok(),
                    ":{command} is in the help but doesn't exist"
                );
            }
        }
    }

    #[test]
    fn filtering_keeps_matching_entries_under_their_titles() {
        let mut help = Help::open();
        for c in "<c-r>".chars() {
            help.type_char(c);
        }
        assert!(help.rows().contains(&Row::Title("Changing text")));
        assert!(help.rows().iter().all(|row| !matches!(row, Row::Text(_))));
        assert!(
            help.rows()
                .iter()
                .any(|row| matches!(row, Row::Entry(entry) if entry.what.contains("redo")))
        );
        help.clear();
        for c in "ctrl+r".chars() {
            help.type_char(c);
        }
        assert!(help.rows().contains(&Row::Title("Changing text")));
        help.clear();
        assert!(help.rows().contains(&Row::Title("How vim commands work")));
        assert!(help.rows().len() > 150);
    }

    #[test]
    fn every_entry_has_an_example() {
        let missing: Vec<_> = SECTIONS
            .iter()
            .flat_map(|section| section.entries.iter())
            .filter(|entry| entry.example.is_none())
            .map(|entry| format!("{:?}", entry.keys))
            .collect();
        assert!(
            missing.is_empty(),
            "add an example to:\n{}",
            missing.join("\n")
        );
    }

    /// Every example typed on a text does what it shows: a wrong example fails here.
    #[test]
    fn every_example_does_what_it_shows() {
        let mut wrong = Vec::new();
        for entry in SECTIONS.iter().flat_map(|section| section.entries.iter()) {
            if let Some(Example::Text {
                before,
                keys,
                after,
                ..
            }) = entry.example
            {
                let typed = crate::testing::type_keys(before, keys);
                if typed != (after.to_string(), Mode::Normal) {
                    wrong.push(format!(
                        "{:?}: {keys:?} on {before:?} gives {typed:?}, the help shows {after:?}",
                        entry.keys
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_arrows_go_from_key_to_key_past_titles_and_explanations() {
        let mut help = Help::open_at("Changing text");
        assert_eq!(help.selected_entry(), None, "the section, from its title");
        let entries = section("Changing text").unwrap().entries;
        help.move_by(1);
        assert_eq!(help.selected_entry(), Some(&entries[0]));
        help.move_by(2);
        assert_eq!(help.selected_entry(), Some(&entries[2]));
        help.move_by(-2);
        assert_eq!(help.selected_entry(), Some(&entries[0]));
        help.move_by(-1);
        assert_eq!(
            help.sections()[help.current_section()].title,
            "Typing (INSERT mode)"
        );
        help.move_by(-100_000);
        assert_eq!(help.selected_entry(), Some(&SECTIONS[0].entries[0]));
        help.move_by(100_000);
        assert_eq!(
            help.selected_entry(),
            SECTIONS.last().unwrap().entries.last()
        );
        // up from a title: the entry before it
        let mut help = Help::open_at("Changing text");
        help.move_by(-1);
        assert_eq!(
            help.sections()[help.current_section()].title,
            "Typing (INSERT mode)"
        );
        // a filter selects its first match; one that finds nothing, nothing
        help.edit_query(|query| *query = "redo".to_string());
        assert!(help.selected_entry().unwrap().what.contains("redo"));
        help.edit_query(|query| *query = "no such key".to_string());
        help.move_by(1);
        assert_eq!(help.selected_entry(), None);
    }

    #[test]
    fn tab_goes_from_section_to_section_and_the_help_opens_at_one() {
        let mut help = Help::open();
        assert_eq!(help.current_section(), 0);
        help.next_section();
        assert_eq!(help.current_section(), 1);
        assert_eq!(help.rows()[help.selected()], Row::Title(SECTIONS[1].title));
        // from inside the last section, the first again
        help.move_by(100_000);
        assert_eq!(help.current_section(), help.sections().len() - 1);
        help.next_section();
        assert_eq!(help.current_section(), 0);
        // while filtering, straight to the section's first match
        help.edit_query(|query| *query = "ctrl+v".to_string());
        help.next_section();
        assert_eq!(help.current_section(), 1);
        assert!(help.selected_entry().is_some());

        let help = Help::open_at("Marks");
        assert_eq!(help.rows()[help.selected()], Row::Title("Marks"));
        assert_eq!(Help::open_at("no such section").selected(), 0);
    }

    #[test]
    fn the_list_counts_the_keys_left_by_the_filter() {
        let mut help = Help::open();
        let all = help.sections();
        assert_eq!(all.len(), SECTIONS.len());
        assert_eq!(all[0].entries, SECTIONS[0].entries.len());
        for c in "<c-v>".chars() {
            help.type_char(c);
        }
        assert_eq!(help.pattern(), "ctrl+v");
        let filtered = help.sections();
        assert!(filtered.len() < all.len());
        assert!(filtered.iter().all(|listed| listed.entries > 0));
        assert!(
            filtered
                .iter()
                .any(|listed| listed.title.contains("VISUAL"))
        );
    }
}
