//! `:help`: every key and command, grouped the way a newcomer learns them.
//!
//! RULES.md: whenever a key or `:` command is added or changed, update this table. The tests
//! below fail when a key binding or `:` command is missing from it.

/// A topic: a few lines on how it works, then its keys.
pub struct Section {
    pub title: &'static str,
    pub intro: &'static [&'static str],
    pub entries: &'static [Entry],
}

/// One row: the keys (in vim notation, `{char}` for "the char you type next") and what they do.
pub struct Entry {
    pub keys: &'static [&'static str],
    pub what: &'static str,
}

const fn entry(keys: &'static [&'static str], what: &'static str) -> Entry {
    Entry { keys, what }
}

pub const SECTIONS: &[Section] = &[
    Section {
        title: "Start here",
        intro: &[
            "yked is a vim-style editor: what a key does depends on the mode you are in.",
            "The mode is always shown at the bottom left of the status bar.",
            "",
            "Modes",
            "  NORMAL   where you start: move around and give commands",
            "  INSERT   type text            i or a to enter, <Esc> to leave",
            "  VISUAL   select text          v (characters) or V (whole lines), <Esc> to leave",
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
            ),
            entry(
                &["<Esc>", "Ctrl+C"],
                "back to NORMAL mode (in NORMAL: <Esc> clears search highlights)",
            ),
            entry(&[":w<CR>", "Ctrl+S"], "save the file"),
            entry(
                &[":q<CR>"],
                "close the file (or split window); in an empty editor, quit",
            ),
            entry(
                &[":qa<CR>"],
                "quit (refused while a file has unsaved changes)",
            ),
            entry(
                &[":wq<CR>", ":q!<CR>"],
                "save and close / close and throw changes away",
            ),
            entry(&["u", "Ctrl+R"], "undo / redo"),
            entry(
                &["Ctrl+Z"],
                "pause yked and go back to the shell; type fg there to come back",
            ),
            entry(&[":help<CR>", "<F1>", "<Space>sk"], "this help"),
        ],
    },
    Section {
        title: "How vim commands work",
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
        intro: &[
            "Motions work alone, after an operator (dw), and in VISUAL mode. All take a count.",
        ],
        entries: &[
            entry(
                &["h", "j", "k", "l"],
                "left, down, up, right (arrow keys work too)",
            ),
            entry(
                &["<Left>", "<Down>", "<Up>", "<Right>"],
                "the same with the arrows, in every mode",
            ),
            entry(
                &["w", "b", "e"],
                "next word start / previous word start / word end",
            ),
            entry(
                &["W", "B", "E"],
                "the same for WORDs (anything between spaces)",
            ),
            entry(&["0", "^", "$"], "line start / first non-blank / line end"),
            entry(&["<Home>", "<End>"], "line start / line end"),
            entry(&["gg", "G"], "first line / last line (5G or 5gg: line 5)"),
            entry(&["{", "}"], "previous / next empty line (paragraph)"),
            entry(&["%"], "jump between matching ( ) [ ] { }"),
        ],
    },
    Section {
        title: "Jumping to a character",
        intro: &["These search past the end of the line, like LazyVim's flash."],
        entries: &[
            entry(&["f{char}", "F{char}"], "onto the next / previous {char}"),
            entry(
                &["t{char}", "T{char}"],
                "just before the next / just after the previous {char}",
            ),
            entry(&[";", ","], "repeat the last f t F T forward / backward"),
        ],
    },
    Section {
        title: "Searching in the file",
        intro: &[
            "Lowercase patterns ignore case, a capital makes the search exact (\\c / \\C force it).",
            "Patterns use vim's syntax: ( + ? | { are plain text; \\< \\> mark word edges.",
        ],
        entries: &[
            entry(
                &["/", "?"],
                "search forward / backward: type the pattern, then <CR>",
            ),
            entry(&["n", "N"], "next / previous match (wraps around the file)"),
            entry(
                &["*", "#"],
                "search the word under the cursor forward / backward",
            ),
            entry(&["<Esc>", ":noh<CR>"], "hide the match highlights"),
            entry(
                &["d/foo<CR>"],
                "searches are motions too: delete up to the next foo",
            ),
        ],
    },
    Section {
        title: "Scrolling and jumping back",
        intro: &[
            "Jumps are the moves that go far: G gg / ? n N * # % { } :42, and opening a file or tab.",
            "Each window remembers them, so Ctrl+O takes you back to where you were.",
        ],
        entries: &[
            entry(
                &["Ctrl+D", "Ctrl+U"],
                "scroll half a page down / up, the cursor moving along (a count: lines)",
            ),
            entry(&["Ctrl+F", "Ctrl+B"], "scroll a page down / up"),
            entry(
                &["Ctrl+E", "Ctrl+Y"],
                "scroll the view a line down / up, the cursor staying on screen",
            ),
            entry(
                &["zz", "zt", "zb"],
                "put the cursor's line in the middle / at the top / at the bottom",
            ),
            entry(
                &["Ctrl+O", "Ctrl+I", "<Tab>"],
                "back / forward through the jumps (<Tab> is Ctrl+I, except on Markdown)",
            ),
        ],
    },
    Section {
        title: "Typing (INSERT mode)",
        intro: &[],
        entries: &[
            entry(&["i", "a"], "insert before / after the cursor"),
            entry(
                &["I", "A"],
                "insert at the line's first non-blank / at its end",
            ),
            entry(
                &["o", "O"],
                "open a new line below / above (keeps the indent)",
            ),
            entry(&["<Esc>", "Ctrl+C"], "back to NORMAL mode"),
            entry(
                &["<CR>", "<Tab>"],
                "new line (keeps the indent) / indent with spaces",
            ),
            entry(&["<BS>", "<Del>"], "delete before / after the cursor"),
        ],
    },
    Section {
        title: "Changing text",
        intro: &[
            "Operators wait for a motion or text object; typing the operator twice takes lines.",
        ],
        entries: &[
            entry(&["d", "dd"], "delete (cut) / delete lines"),
            entry(&["c", "cc"], "change: delete, then type / change lines"),
            entry(&["y", "yy"], "yank (copy) / copy lines"),
            entry(
                &[">", "<", ">>", "<<"],
                "indent / outdent (2 spaces); doubled: the current line",
            ),
            entry(
                &["x", "X"],
                "delete the character under / before the cursor",
            ),
            entry(
                &["D", "C", "Y"],
                "delete / change / copy to the end of the line",
            ),
            entry(
                &["p", "P"],
                "paste after / before (whole lines go below / above)",
            ),
            entry(&["J"], "join the next line onto this one"),
            entry(&["~"], "swap the case of the character under the cursor"),
            entry(
                &["gu", "gU", "g~"],
                "lowercase / uppercase / swap case (guiw a word, gUU the line)",
            ),
            entry(
                &["gc", "gcc"],
                "comment out, or back in (gcip a paragraph, gcc the line)",
            ),
            entry(
                &["r{char}"],
                "replace the character under the cursor with {char}",
            ),
            entry(&["u", "Ctrl+R"], "undo / redo"),
            entry(
                &["."],
                "repeat the last change (3. repeats it with count 3)",
            ),
        ],
    },
    Section {
        title: "Text objects",
        intro: &[
            "Use them after an operator (diw, ca\", yi() or in VISUAL mode (viw).",
            "i = inside, a = around. When the cursor isn't inside one, the next one is used.",
        ],
        entries: &[
            entry(
                &["iw", "aw", "iW", "aW"],
                "a word / WORD (a also takes the space after it)",
            ),
            entry(
                &["ip", "ap"],
                "a paragraph (a also takes the empty lines after it)",
            ),
            entry(
                &["i\"", "a\"", "i'", "a'", "i`", "a`"],
                "inside / around quotes",
            ),
            entry(
                &["iq", "aq"],
                "inside / around the nearest quotes of any kind",
            ),
            entry(
                &["i(", "a(", "i)", "a)"],
                "inside / around ( ); i( keeps the spaces inside",
            ),
            entry(&["i[", "a[", "i]", "a]"], "inside / around [ ]"),
            entry(&["i{", "a{", "i}", "a}", "iB", "aB"], "inside / around { }"),
            entry(&["i<", "a<", "i>", "a>"], "inside / around < >"),
            entry(&["ib", "ab"], "inside / around the nearest ( ) [ ] or { }"),
            entry(&["it", "at"], "inside / around an HTML or XML tag"),
        ],
    },
    Section {
        title: "Selecting (VISUAL mode)",
        intro: &["Select with motions or the mouse, then act on the selection."],
        entries: &[
            entry(
                &["v", "V"],
                "select characters / whole lines (press again to stop)",
            ),
            entry(&["o"], "jump to the other end of the selection"),
            entry(
                &["d", "x", "y", "c", "s"],
                "delete / delete / copy / change / change the selection",
            ),
            entry(
                &["D", "X", "Y", "C", "S"],
                "the same, on the selection's whole lines",
            ),
            entry(
                &[">", "<"],
                "indent / outdent (the selection stays for another press)",
            ),
            entry(&["u", "U"], "lowercase / uppercase the selection"),
            entry(&["gc"], "comment the selected lines out, or back in"),
            entry(
                &[":"],
                "a command on the selected lines: types '<,'> for you (:'<,'>s/a/b/)",
            ),
            entry(
                &["p", "P"],
                "replace the selection (p keeps the replaced text to paste later)",
            ),
            entry(
                &["J", "~", "r{char}"],
                "join lines / swap case / replace every character",
            ),
            entry(&["<Esc>", "Ctrl+C"], "stop selecting"),
        ],
    },
    Section {
        title: "Registers and the clipboard",
        intro: &[
            "Yanks and deletes go to the system clipboard, as in LazyVim: y here, paste anywhere.",
            "Put a register name before a command to use another place: \"ayy copies into a.",
        ],
        entries: &[
            entry(
                &["\"{reg}"],
                "use register {reg} for the next yank, delete or paste",
            ),
            entry(
                &["\"a ... \"z"],
                "named registers; \"A ... \"Z add to them instead",
            ),
            entry(&["\"0"], "the last yank (deletes don't change it)"),
            entry(
                &["\"_"],
                "throw away: delete without touching the clipboard",
            ),
            entry(&["\"+", "\"*"], "the system clipboard, by name"),
        ],
    },
    Section {
        title: "Files and tabs",
        intro: &["Every open file has a tab at the top. Unsaved files show a dot."],
        entries: &[
            entry(&[":e {path}<CR>"], "open a file (or switch to its tab)"),
            entry(&["H", "L"], "previous / next tab"),
            entry(&["[b", "]b"], "previous / next tab"),
            entry(&["Ctrl+S", ":w<CR>"], "save this file"),
            entry(&[":wa<CR>"], "save every changed file"),
            entry(
                &[":bd<CR>"],
                "close this tab (:bd! throws its changes away)",
            ),
        ],
    },
    Section {
        title: "Markdown preview",
        intro: &[
            "In a Markdown file (.md), <Tab> in NORMAL mode shows the rendered page instead of the",
            "text: headings, lists, tables, code in colour, GitHub alerts, footnotes, common HTML.",
            "It opens where the text's cursor was. The page is read-only; vim's motions and / search",
            "move on it (w b e 0 $ gg G f t ...), and you can copy from it. On a link, the message",
            "line shows where it goes; a click follows it. A double click selects a word. <Tab>",
            "again goes back to the text, at the part of the page you moved to.",
        ],
        entries: &[
            entry(&["<Tab>"], "show the rendered page / the text again"),
            entry(
                &["h", "j", "k", "l"],
                "move on the page (arrows too; a count repeats)",
            ),
            entry(
                &["v", "V"],
                "select chars / whole lines (again: stop selecting)",
            ),
            entry(&["y"], "copy the selection, as shown, to the clipboard"),
            entry(
                &["/", "?", "n", "N"],
                "search the page forward / backward, next / previous match",
            ),
            entry(
                &["gx", "<CR>"],
                "follow the link at the cursor: a heading, a footnote, a web page, a file",
            ),
            entry(&["<Esc>"], "stop selecting"),
            entry(&[":"], "type a command, as in the text (:q, :w ...)"),
        ],
    },
    Section {
        title: "Split windows",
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
            ),
            entry(
                &["<Space>-", "Ctrl+W s", ":sp<CR>"],
                "split horizontally: a new window below",
            ),
            entry(
                &[":vs {path}<CR>", ":sp {path}<CR>"],
                "split to a new window showing only that file",
            ),
            entry(
                &["Ctrl+H", "Ctrl+J", "Ctrl+K", "Ctrl+L"],
                "focus the window left / below / above / right (Ctrl+H goes on into the tree)",
            ),
            entry(
                &["Ctrl+W h", "Ctrl+W j", "Ctrl+W k", "Ctrl+W l"],
                "focus the window left / below / above / right",
            ),
            entry(&["Ctrl+W w"], "focus the next window, in turn"),
            entry(
                &["<Space>wd", "Ctrl+W c", "Ctrl+W q", ":close<CR>"],
                "close this window (its tabs move to the next one)",
            ),
            entry(&["Ctrl+W o", ":only<CR>"], "close every other window"),
            entry(
                &["Ctrl+W +", "Ctrl+W -"],
                "make the window a line taller / shorter (with a count: that many)",
            ),
            entry(
                &["Ctrl+W >", "Ctrl+W <"],
                "make the window a column wider / narrower (with a count: that many)",
            ),
            entry(
                &["Ctrl+<Up>", "Ctrl+<Down>"],
                "make the window 2 lines taller / shorter",
            ),
            entry(
                &["Ctrl+<Right>", "Ctrl+<Left>"],
                "make the window 2 columns wider / narrower",
            ),
            entry(&["Ctrl+W ="], "make every window the same size"),
            entry(
                &[":q<CR>"],
                "close this window (with one window left, close the file)",
            ),
        ],
    },
    Section {
        title: "Git",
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
            ),
            entry(
                &["<Space>ghr"],
                "roll back the change under the cursor to the last commit (u undoes it)",
            ),
            entry(&["<Space>ghR"], "roll back every change in this file"),
            entry(
                &["<Space>ghB"],
                "Annotate with Git Blame: date and author of each line's last change (again: hide)",
            ),
            entry(
                &["click"],
                "on an annotation: its commit in the Git panel (newer changes are brighter)",
            ),
            entry(
                &["<Space>ghb"],
                "the commit that last changed the cursor's line",
            ),
            entry(
                &["<Space>gd"],
                "this file against the last commit, side by side (unsaved edits included)",
            ),
            entry(&["<Space>gc"], "open the Commit dialog (again: close it)"),
        ],
    },
    Section {
        title: "Git panel",
        intro: &[
            "Everything git in one place: Branches on the left,",
            "the Log of every branch with its graph in the middle (read 10,000 commits at a time,",
            "more as you scroll), the selected commit's files and message on the right.",
            "The Commit dialog, branch and commit actions and diffs open over it;",
            "closing them comes back here. It follows commits, checkouts and fetches as they happen.",
        ],
        entries: &[
            entry(&["<Space>gg"], "open the Git panel"),
            entry(&["<Space>gf"], "the history of this file in the Git panel"),
            entry(&["<Tab>"], "next pane: Branches, Log, Files"),
            entry(&["j", "k", "<Down>", "<Up>"], "move in the pane"),
            entry(
                &["Ctrl+D", "Ctrl+U", "gg", "G"],
                "half a page down / up, first / last",
            ),
            entry(
                &["<CR>"],
                "a branch, tag or remote's actions; a commit's actions; a file's diff in that commit",
            ),
            entry(
                &["/"],
                "filter the Log, or that pane's branch/tag/remote list (<CR> keep, <Esc> clear)",
            ),
            entry(
                &["<Left>", "<Right>", "<Home>", "<End>"],
                "while filtering: the cursor in the filter, typing inserts where it is",
            ),
            entry(
                &["<Space>"],
                "on a branch or tag: the Log shows only its commits (again: every branch)",
            ),
            entry(
                &["t"],
                "on a commit: give it a tag (type its name, Enter marks it)",
            ),
            entry(&["u", "p", "f"], "Update Project, Push, Fetch"),
            entry(
                &["P"],
                "Force Push: your branch over what is on the remote (asked about first)",
            ),
            entry(&["c"], "the Commit dialog"),
            entry(&["q", "<Esc>"], "close the Git panel"),
        ],
    },
    Section {
        title: "Git Branches, Tags, Remotes",
        intro: &[
            "<Space>gb, or a click on the branch in the status bar. Type to filter; Enter on",
            "a branch shows what can be done with it: Checkout, New Branch from it, Merge it",
            "into the current branch, Rebase the current branch onto it, Rename, Delete.",
            "Tags: New Tag… marks the last commit, `t` in the Git panel marks the commit under",
            "its cursor; a tag can be looked at (no branch checked out), branched from, sent to",
            "the remote or forgotten. Remotes: Fetch, Push the current branch there, forget the",
            "branches that no longer exist there, change its address, or remove it; Add Remote…",
            "asks for a name and then an address. A remote branch can be taken off the remote.",
            "Push sends the branch only; Push Tags (<Space>gt, or its line at the top) sends the",
            "tags, and a tag's own action sends just that one.",
            "What destroys work the repository does not hold - a tag, a remote, a remote branch",
            "- is asked about first; Enter says yes, Esc no.",
            "When local changes are in the way of a checkout, Smart Checkout puts them away,",
            "checks out, and brings them back. Open files with no unsaved edits reload.",
            "Update Project, Push and Fetch are at its top; they run in the background with",
            "git's progress at the bottom. git never asks for a password here: use an ssh agent",
            "or a credential helper (Keychain). Unsaved files are saved first.",
        ],
        entries: &[
            entry(
                &["<Space>gb"],
                "open the Git Branches, Tags and Remotes popup",
            ),
            entry(
                &["<Space>gu"],
                "Update Project: fetch, put local changes away, merge (or rebase), bring them back",
            ),
            entry(
                &["<Space>gp"],
                "Push the current branch (a new one starts following origin)",
            ),
            entry(
                &["<Space>gt"],
                "Push Tags: send every tag to the remote (Push sends the branch only)",
            ),
            entry(&["<CR>"], "pick: a branch's actions, then the action"),
            entry(&["<Esc>"], "back to the list; from the list, close"),
        ],
    },
    Section {
        title: "Commit dialog",
        intro: &[
            "A popup over the editor. Closing it keeps the ticks",
            "and the message for next time. The commit runs in the background (slow hooks don't",
            "stop you working); done, the dialog closes; refused, it stays. On the right, the selected",
            "file's diff against the last commit: added lines green, removed lines grey.",
            "Changed files are ticked, Unversioned Files are not; only ticked files are committed,",
            "and unversioned ones are added to git first. The colours are the git colours.",
            "The files are grouped under their folders: a folder's title selects it, l or <CR> opens",
            "or closes it, h closes an open title or selects the folder above, <Space> ticks or",
            "unticks every file under it (a click on the title's [x] does too).",
            "Keys go to the file list or, after <Tab>, to the message box below it. Mouse: a click",
            "picks a file, a click on its [x] ticks it, a double click shows its diff.",
            "The message box is a small vim editor: you type in INSERT mode; <Esc> gives NORMAL",
            "mode with the usual motions (w b 0 $ j k ...), v / V to select, y to copy, d to cut,",
            "p to paste, u to undo, i / a / o to type again. Copy and paste share the clipboard",
            "with the editor. Its mode shows in the box's bottom right corner.",
        ],
        entries: &[
            entry(&["j", "k", "<Down>", "<Up>"], "move down / up the files"),
            entry(
                &["<Space>"],
                "tick or untick the file (all of its changes); on a folder: every file under it",
            ),
            entry(
                &["]c", "[c"],
                "move » to the next / previous change (block of lines) of the file in the diff",
            ),
            entry(
                &["x"],
                "tick or untick the » change: commit only some of a file ([-] in the list)",
            ),
            entry(
                &["J", "K"],
                "move » to the next / previous changed line of the file in the diff",
            ),
            entry(
                &["X"],
                "tick or untick just the » line (a click on a line's tick column does too)",
            ),
            entry(&["Ctrl+D", "Ctrl+U"], "scroll the diff down / up"),
            entry(
                &["<CR>"],
                "the file's diff, side by side (q goes back); on a folder: open or close it",
            ),
            entry(
                &["l"],
                "open the file in the editor (closes the dialog); on a folder: open or close it",
            ),
            entry(
                &["h"],
                "on an open folder title: close it; on a file: its folder's title",
            ),
            entry(
                &["<Tab>", "i"],
                "type the commit message (<Tab> goes back to the files)",
            ),
            entry(
                &["<Esc>"],
                "in the message: NORMAL mode; in NORMAL mode, back to the files",
            ),
            entry(
                &["v", "V", "y", "d", "p"],
                "in the message's NORMAL mode: select, copy, cut, paste (as in the editor)",
            ),
            entry(
                &["Ctrl+A", "A"],
                "Amend: rewrite the last commit (starts from its message); A in the file list",
            ),
            entry(
                &["Ctrl+C", "c"],
                "commit the ticked files (Ctrl+C also while typing; c in the file list)",
            ),
            entry(
                &["Ctrl+P", "P"],
                "commit, then push (Ctrl+P also while typing; P in the file list)",
            ),
            entry(
                &["d"],
                "roll the file back to the last commit (asks first; its changes are lost)",
            ),
            entry(
                &["<Esc>", "q"],
                "close the dialog (a click outside it does too)",
            ),
        ],
    },
    Section {
        title: "Conflicts and merging",
        intro: &[
            "When a merge, rebase, Update Project or Smart Checkout stops at conflicts, the",
            "Conflicts dialog opens: the files to resolve. A merge window shows",
            "Yours | Result | Theirs; changes that don't conflict are already in the result, red",
            "rows are conflicts, » « mark the current one. When none are left, a merge goes on to",
            "the Commit dialog (its message ready); a rebase continues with c.",
        ],
        entries: &[
            entry(&["<Space>gm"], "open the Conflicts dialog"),
            entry(
                &["y", "t"],
                "in the dialog: Accept Yours / Accept Theirs for the whole file",
            ),
            entry(
                &["<CR>", "m"],
                "in the dialog: open the merge window for the file",
            ),
            entry(&["a"], "in the dialog: abort the merge or rebase"),
            entry(&["c"], "in the dialog, all resolved: continue the rebase"),
            entry(&["]c", "[c"], "merge window: next / previous change"),
            entry(
                &[">>", "<<"],
                "take yours / theirs for the current change (both, one after the other)",
            ),
            entry(&["x"], "neither side: keep the base text"),
            entry(&["Ctrl+S"], "save the result: the file is resolved"),
            entry(&["q", "<Esc>"], "close the merge window, nothing saved"),
        ],
    },
    Section {
        title: "Diff viewer",
        intro: &[
            "The last commit on the left, the current text on the right, line by line. Changed",
            "rows are blue (the changed characters brighter), added green, removed grey; a darker",
            "row is a gap opposite them. » marks the change you jumped to.",
        ],
        entries: &[
            entry(&["j", "k", "<Down>", "<Up>"], "scroll a line down / up"),
            entry(&["Ctrl+D", "Ctrl+U"], "scroll half a page down / up"),
            entry(&["gg", "G"], "to the top / bottom"),
            entry(
                &["]c", "[c", "]h", "[h"],
                "next / previous change (wraps around)",
            ),
            entry(
                &[">>", "do"],
                "roll back the » change: in the editor (<Space>gd), or on disk (Commit dialog)",
            ),
            entry(&["q", "<Esc>"], "close, back to where you were"),
        ],
    },
    Section {
        title: "Project tool window",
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
            ),
            entry(
                &["Ctrl+H", "Ctrl+L"],
                "move focus to the tree (from the leftmost window) / back to the editor",
            ),
            entry(&["j", "k", "<Down>", "<Up>"], "move down / up"),
            entry(&["gg", "G"], "first / last row"),
            entry(
                &["l", "<Right>"],
                "open a file, expand a folder, or step into it",
            ),
            entry(&["<CR>"], "open a file, or expand / collapse a folder"),
            entry(
                &["h", "<Left>"],
                "collapse a folder, or go up to its parent",
            ),
            entry(&["q"], "hide the tree"),
            entry(&["<Esc>"], "back to the editor (the tree stays)"),
            entry(&[":"], "type a command (:w, :q ...) from the tree"),
            entry(
                &["Ctrl+V", "Ctrl+S"],
                "open the file in a new split window to the right / below",
            ),
            entry(
                &["a"],
                "new file in the selected folder (src/a.rs makes src too; end with / for a folder)",
            ),
            entry(&["r"], "rename the selected file or folder"),
            entry(
                &["d"],
                "delete the selected file or folder (asks first; it can't be undone)",
            ),
            entry(
                &["y"],
                "copy the selected file or folder (until pasted or copied over)",
            ),
            entry(&["x"], "cut the selected file or folder, to move it with p"),
            entry(
                &["p"],
                "paste the copied or cut item into the selected folder, or beside the selected file; a name already taken proposes one with -new",
            ),
            entry(
                &["u"],
                "read the folders again (files changed outside yked)",
            ),
            entry(
                &["H"],
                "hidden files (.env, .config/) shown or not, here and in searches",
            ),
            entry(
                &["I"],
                "files git ignores (target/, *.log) shown or not, here and in searches",
            ),
        ],
    },
    Section {
        title: "Popups",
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
            ),
            entry(&["<CR>"], "open or pick the selected item"),
            entry(
                &["<BS>", "Ctrl+W", "Ctrl+U"],
                "delete a character / a word / everything typed",
            ),
            entry(
                &["<Left>", "<Right>", "<Home>", "<End>"],
                "move the cursor in the typed text; typing inserts where it is",
            ),
            entry(
                &["<Esc>", "Ctrl+C"],
                "close (Git Branches: back to the list first)",
            ),
            entry(&["<Tab>"], "switch tab or field, where the popup has them"),
        ],
    },
    Section {
        title: "Search Everywhere",
        intro: &["Find a file by typing parts of its name; Tab switches to searching the text."],
        entries: &[
            entry(&["<Space><Space>", "<Space>ff"], "open Search Everywhere"),
            entry(&["<Tab>"], "switch between the Files and Text tabs"),
            entry(&["<CR>"], "open the result"),
        ],
    },
    Section {
        title: "Find and Replace in Files",
        intro: &[
            "Search the text of every project file; results show the line and a preview.",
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
            entry(&["<Space>/", "<Space>sg"], "open Find in Files"),
            entry(&["<Space>sr"], "open Replace in Files"),
            entry(
                &["Ctrl+T", "Ctrl+E", "Ctrl+G"],
                "toggle match case (Cc) / whole words (W) / regex (.*)",
            ),
            entry(
                &["Ctrl+D"],
                "search the whole project or only the current file's folder",
            ),
            entry(
                &["<Tab>"],
                "Replace in Files: switch between the search and the replacement",
            ),
            entry(
                &["Ctrl+R", "Ctrl+A"],
                "replace the selected match / replace all",
            ),
            entry(&["<CR>"], "open the file at the match"),
        ],
    },
    Section {
        title: "Commands (type : first)",
        intro: &[
            "Type : in NORMAL mode, the command, then <CR>. <Esc> or Ctrl+C cancels, <BS> edits.",
            "A range before a command picks lines: 3,7  % (all)  . (this one)  $ (the last)  .+2",
            "In :s, {old} is a pattern as with /. In {new}: & the match, \\1 its first \\( \\) group,",
            "\\r a line break. After the last /: g every match, i / I ignore / match case, e no error.",
        ],
        entries: &[
            entry(&[":w"], "save (also :write)"),
            entry(&[":wa"], "save every changed file"),
            entry(
                &[":q"],
                "close this split window, else this file; in an empty editor, quit",
            ),
            entry(&[":qa"], "quit; refused while any file has unsaved changes"),
            entry(
                &[":q!", ":qa!"],
                "close the file / quit, throwing unsaved changes away",
            ),
            entry(
                &[":wq", ":x"],
                "save, then close as :q does (:x only writes when there are changes)",
            ),
            entry(&[":wqa", ":xa"], "save every changed file and quit"),
            entry(&[":e {path}"], "open a file (or switch to its tab)"),
            entry(
                &[":e", ":e!"],
                "reload this file / reload it dropping its changes",
            ),
            entry(
                &[":bd", ":bd!"],
                "close this tab / close it dropping its changes",
            ),
            entry(&[":bn", ":bp"], "next / previous tab"),
            entry(
                &[":vs", ":sp"],
                "split the window side by side / one above the other",
            ),
            entry(
                &[":vs {path}", ":sp {path}"],
                "split to a new window showing only that file",
            ),
            entry(
                &[":close", ":only"],
                "close this window / every other window",
            ),
            entry(&[":noh"], "hide search highlights"),
            entry(
                &[":s/{old}/{new}/g"],
                "replace {old} with {new} on this line (without g: the first one only)",
            ),
            entry(&[":%s/{old}/{new}/g"], "the same on every line"),
            entry(
                &[":'<,'>s/{old}/{new}/g"],
                "the same on the selected lines (: in VISUAL types the '<,'>)",
            ),
            entry(&[":42", ":$"], "go to line 42 (any number) / the last line"),
            entry(&[":help", ":h"], "this help"),
            entry(
                &[":sus", ":st"],
                "pause yked like Ctrl+Z (also :suspend, :stop)",
            ),
            entry(
                &["<CR>", "<Esc>", "Ctrl+C", "<BS>"],
                "run / cancel / cancel / delete a character",
            ),
        ],
    },
    Section {
        title: "Not in yked yet",
        intro: &["These vim keys only say they are missing; the key after them is skipped."],
        entries: &[
            entry(&["q{reg}", "@{reg}"], "macros: record / play"),
            entry(
                &["m{char}", "'{char}", "`{char}"],
                "marks: set / go to (only '< and '> work, in a : range)",
            ),
            entry(&["R"], "Replace mode"),
            entry(&["s", "S"], "LazyVim's flash jump"),
            entry(&["Ctrl+V"], "VISUAL block mode"),
            entry(
                &["Ctrl+A", "Ctrl+X"],
                "add to / subtract from the number under the cursor",
            ),
        ],
    },
    Section {
        title: "Mouse",
        intro: &[],
        entries: &[
            entry(
                &["click"],
                "move the cursor, pick a tree row, a tab, a search result, a Commit dialog file",
            ),
            entry(
                &["click a link"],
                "on a Markdown preview: follow it; on an annotation: its commit in the Git panel",
            ),
            entry(
                &["click a Git panel row"],
                "selects that line; a Log line asks what to do with its commit, elsewhere a double click opens it",
            ),
            entry(&["drag"], "select text in the editor (VISUAL mode)"),
            entry(
                &["drag the │"],
                "a divider: the Project tool window's right edge, or between the Git panel's panes",
            ),
            entry(&["double-click"], "select a word, or open a file / result"),
            entry(&["wheel"], "scroll"),
            entry(
                &["Shift+drag"],
                "your terminal's own selection (Option+drag on macOS)",
            ),
        ],
    },
    Section {
        title: "This help",
        intro: &["Type to filter: a key like Ctrl+R or a word like delete."],
        entries: &[
            entry(&[":help<CR>", "<F1>", "<Space>sk"], "open"),
            entry(
                &["<Down>", "<Up>"],
                "scroll (the other Popups keys work too)",
            ),
        ],
    },
];

/// One line of the help as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Title(&'static str),
    Text(&'static str),
    Entry { keys: String, what: &'static str },
    Blank,
}

/// The help popup: the rows, filtered by what is typed, and how far it is scrolled.
pub struct Help {
    query: String,
    /// The cursor's char offset into the query.
    cursor: usize,
    rows: Vec<Row>,
    top: usize,
}

impl Help {
    pub fn open() -> Self {
        let mut help = Self {
            query: String::new(),
            cursor: 0,
            rows: Vec::new(),
            top: 0,
        };
        help.refresh();
        help
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The first row shown.
    pub fn top(&self) -> usize {
        self.top
    }

    pub fn scroll_by(&mut self, rows: isize) {
        self.top = crate::text::moved_within(self.top, rows, self.rows.len());
    }

    /// Everything when the query is empty; otherwise the matching entries under their titles.
    fn refresh(&mut self) {
        let query = vim_ctrl_as_written(&self.query.trim().to_lowercase());
        self.rows.clear();
        for section in SECTIONS {
            let matching: Vec<&Entry> = section
                .entries
                .iter()
                .filter(|entry| query.is_empty() || entry_matches(entry, &query))
                .collect();
            if !query.is_empty() && matching.is_empty() {
                continue;
            }
            self.rows.push(Row::Title(section.title));
            if query.is_empty() {
                self.rows
                    .extend(section.intro.iter().map(|line| Row::Text(line)));
            }
            self.rows
                .extend(matching.into_iter().map(|entry| Row::Entry {
                    keys: entry.keys.join("  "),
                    what: entry.what,
                }));
            self.rows.push(Row::Blank);
        }
        self.top = 0;
    }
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
    const PLACEHOLDERS: [&str; 3] = ["{char}", "{reg}", "{path}"];

    /// Every key in the help, as written there, with the placeholders taken off.
    fn documented() -> Vec<String> {
        SECTIONS
            .iter()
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

    /// RULES.md: every key binding, in every mode, must be in the help.
    #[test]
    fn every_key_binding_is_in_the_help() {
        let documented = documented();
        let mut missing: Vec<String> = default_keymap()
            .sequences()
            .into_iter()
            .map(|(mode, keys)| {
                let written = Key::sequence_notation(&keys);
                (mode, written.replace("<lt>", "<"))
            })
            .filter(|(_, written)| !documented.contains(written))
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

    /// RULES.md: every `:` command must be in the help, and the help names only real ones.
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
                .any(|row| matches!(row, Row::Entry { what, .. } if what.contains("redo")))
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
    fn scrolling_stays_inside_the_rows() {
        let mut help = Help::open();
        help.scroll_by(-3);
        assert_eq!(help.top(), 0);
        help.scroll_by(100_000);
        assert_eq!(help.top(), help.rows().len() - 1);
    }
}
