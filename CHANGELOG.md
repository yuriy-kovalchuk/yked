# Changelog

What changed in yked, newest first, in the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
shape. The release notes are cut from this file: before tagging `vX.Y.Z`, move the `[Unreleased]`
entries under a new `[X.Y.Z] - YYYY-MM-DD` heading and start `[Unreleased]` again, because `cd.yml`
refuses a tag with no section or an empty one rather than publishing notes nobody wrote.

## [Unreleased]

### Added

- **Mermaid diagrams in the Markdown preview**: flowcharts, sequence, class, state, ER,
  use case, requirement, C4, architecture, block, Gantt, Cynefin, Ishikawa, railroad, ZenUML and
  agentflow diagrams, event models, Wardley maps, swimlanes, git graphs, mindmaps, timelines,
  user journeys, kanban boards, tree views, JSON and YAML documents, and pie, XY, quadrant,
  radar, Sankey, treemap, packet and Venn charts are drawn in the theme's colours, by yked
  itself, where the terminal shows images. Diagrams in diagrams and the grid layout work too.
  `y` on one copies its text; a mistake is named with its line under the code. The `mermaid`
  Cargo feature, on by default.

- **More in the command palette**:
  - Copy the file's full path, relative path, name, or path and line; show it in the tree; rename
    or delete it from its tab.
  - Change language: for a file whose name tells the wrong one. It lasts until the file is closed.
  - Trim trailing spaces, toggle comment, undo and redo.
  - Going back, forward and to the last edit or change; blame, show and roll back of one change;
    saving and closing a tab, and more of the tab, window and search commands.

### Changed

- The command palette (`Ctrl+P`) is among the keys an empty window shows.

### Fixed

- **Lost work**
  - A save that fails half way (a full disk) puts the file's old text back, or says where it is
    kept when that fails too. Text is not written over a picture (`:w! photo.png`).
  - `:w` and `:sav` with the file's own name refuse to write over another program's change, as a
    plain `:w` does. A `:sav` that can't be written keeps the old name.
  - Clicking another tab while typing, or while `:s///c` asks, ends that change first; undo in
    the first tab no longer garbles its text.
  - Renaming a file to a name with `..` in it never replaces another file.
  - Unsaved text kept for a crash covers every tab and the last second of typing, and files with
    very long paths. Only you can read it. When it can't be written it is tried again.
  - A paste answers no question and goes into no text under one.
  - `make uninstall PURGE=0` keeps `~/.yked`, and paths with a space in them are whole.
  - Settings of a project are not written through a link it came with.
  - Replace in Files leaves a file alone that another program changes at that moment, and in a
    line with more matches than are listed it replaces, and counts, the listed ones.
  - A new, renamed or pasted file that a linked folder would take out of the project asks first,
    naming where it would really be.
- **Git**
  - Accepting a side of a conflicted link restores the link, instead of writing into the file it
    points to. The Commit dialog shows where a link points, not that file's text.
  - A conflict resolved in another program is left as it is.
  - A partly ticked file that changed since is not committed until you look at it again.
  - A commit of a renamed file takes the old file away, also when there is a new one by its name,
    and a partial one keeps its mode.
  - Push and Force Push send only the current branch, whatever `push.default` and the remote's
    `push` setting say. One that follows a branch of another name is not sent over it, unless
    `push.default` is `upstream`.
  - Branches are not switched, merged or aborted, and files and lines not rolled back, while
    Update Project or another git operation runs.
  - A merge is not committed while a file it changed is not ticked: that file went in all the same.
  - A merge window left open can't be saved into another conflict of the same file.
  - Rolling back a link leaves the file it points to alone.
  - A merge that ends as your side was can be committed.
  - Merged files and rolled back lines keep their Windows line endings, and a merged file ends
    as the side that was taken does.
  - Blame works in SHA-256 repositories.
  - A commit made by another yked or another program while this one is being made is no longer
    undone by it: this one is refused, to be made again.
  - A changed link is committed whole: with only some of its lines ticked it was no link.
- **Crashes and freezes**
  - `:s///gc` answered with `a` where the replacement matches again (`:s/$/x/gc`).
  - Huge counts (`999999999u`, `p`, `n`, `rx` or `@a`), and macros that start themselves.
  - Images that claim to be millions of rows tall, code with very deep nesting, and `daf` in it.
  - `p` after a `gp` at the end of a line, and `:d` with a register name that is no single letter.
  - Rolling back a line in a diff whose file changed underneath, and a damaged undo file.
  - Opening a device or a pipe.
  - Search Everywhere opens at once in a huge project, and lists its files while you type.
  - The preview of a Markdown file of more than 2 MB says so instead of laying it out.
- **As in Neovim**
  - `:g//d` uses the last search; it deleted every line.
  - `\<` only matches where a word starts, and `\>` where one ends.
  - `dit` with a `>` in a quoted attribute, `"Ayiw` onto lines, a count before `p` of a block, and
    `<BS>` in Replace mode after moving.
  - `dac` in a constructor or an enum's constant takes the whole class or enum.
- **Markdown preview**
  - An image that changes, or is there only later, shows without an edit, and images outside the
    file's folder show while the Project tree is hidden.
  - Attributes of HTML tags are read as browsers do (`data-src` is no `src`).
  - The cursor and the selection stay on the page when it gets shorter.
- Code in another language inside a file (scripts in HTML, Helm templates) is read once, not for
  every frame.
- A tab or wide character cut at the left edge keeps what follows in its column.
- Marks stay in place on lines with accents or emoji, and folds open in every window when a file
  is read again.
- Closing the Commit dialog after a question in it gives the keys back to the editor.
- Undo history kept between runs is not mixed up between `a%/b` and `a/%b`.
- Search Everywhere opens files with a backslash in their name, and the preview in Replace in
  Files follows what was replaced.

## [0.1.0-alpha.6] - 2027-01-01

### Added

- **Command palette** (`Ctrl+P`, `Ctrl+Shift+P` where the terminal passes it on, or `<Space>sC`):
  toggles, git, files, searches, windows and themes in one list to search, each with its keys.
  The ones run last come first; Force Push, Undo last commit and Roll back file ask first.
- **HIP and CUDA files** (`.hip`, `.cu`) in colour, as C++ with `__global__`, `__device__` and the like.
- **Helm templates in colour**: files in a chart's `templates` folder (beside its `Chart.yaml`)
  and helmfiles are YAML around Go templates, each part in its own colours. `gc` comments with
  `{{/* */}}` there.

### Changed

- **Lines are numbered from the top** unless you turn on relative numbers (`<Space>uL`, or the
  settings panel); a project that already keeps that setting is left as it is.
- **Show whitespace** marks only a line's indent, not the spaces between words or after them.
- **A smaller binary**: 1.7 MB less (10%), built for size except for the libraries that do the
  work of each key, search and highlight.
- **`:w` refuses to write over a file another program changed** since yked read it, and says so:
  `:w!` writes it anyway, `:e!` reads it again. `:wa`, `:wq`, `:x` and `Ctrl+S` do the same.

### Fixed

- **Lost work**
  - Rolling back or committing a file named like `[id].tsx` no longer takes `i.tsx` along: git is
    told that names are no patterns.
  - Copying a folder and pasting it with that folder selected is refused, instead of copying it
    into itself hundreds of times.
  - Unsaved text kept from a crash is offered for the first file on the command line too, is only
    loaded into its own file, and is dropped once the file is saved, closed or its changes are
    dropped. Files of the same relative name in two projects no longer share it.
  - Replace in Files reaches every line of a tab with unsaved changes, and counts what it
    replaced.
  - Text typed into a file with no bytes is saved with a final newline, as in a new file.
  - Lines added to a file with Windows line endings (`\r\n`) end like its others.
  - Smart Checkout and Update Project no longer bring back an older stash when there was nothing
    to put away. An untracked file in the way of a checkout is named.
  - An Update Project that fails brings your local changes back, or says they are in the stash.
  - A file with conflict markers left in it is not committed.
  - A file deleted by another program keeps its text in its tab, instead of turning empty.
- **Crashes**
  - `:m` and `:t` to a line past the end say `E16: Invalid range`.
  - `:e!`, or a reload from disk, that leaves the file shorter than where the cursor was.
  - `<BS>` at the start of a line in a block insert (`Ctrl+V I`).
  - `<` on a Visual selection that starts in the indent it takes away.
  - Replace in Files in an open file that became shorter or longer on disk.
  - A long code line with an emoji like ⚠️ in the Markdown preview.
  - The diff of a file with a carriage return inside a line.
  - An image on screen that changes its size on disk; it could also stay or vanish.
- **Putting text**
  - `p` over a selection of every line (`ggVGp`) no longer leaves an empty line at the end.
  - Undoing a `p` over a selection brings the cursor back to where the selection began.
- **Out of date on screen**
  - Open files outside a git repository are read again when another program changes them.
  - The project tree keeps following an open folder that was deleted and made again.
  - Commits made in another terminal show in a git worktree and a submodule too.

## [0.1.0-alpha.5] - 2026-12-23

### Added

- **Graphite**, a new theme and the default: a near-black editor between soft grey panels.
  Darcula is still in the theme picker; a project that names its theme keeps it.
- **The cursor's line is shaded**, **indent guides** follow the file's own indent, and a
  **scrollbar** shows in text longer than its window.
- **Git letters** (`M` `A` `R` `D` `U`, `!` for a conflict) at the end of changed files' rows in
  the project tree.
- **A colour for each mode** on the status bar's label: Normal, Insert, Visual, Replace,
  Command, and one for the tree, popups, git windows and Markdown pages.
- **Leaving a Markdown preview without `<Tab>`**: the window keys (`Ctrl+H` ... `Ctrl+L`,
  `Ctrl+W ...`), `H` / `L`, `[b` / `]b` and every `<Space>` key work on the page, which stays
  rendered; those about a word or a line take the page's.
- **Copying code blocks from a Markdown preview**: `y` with nothing selected copies the whole
  block at the cursor as the file has it. A selection inside a block no longer takes its margin,
  padding or language along.
- **A card about a line** (`<Space>ghb`): the commit that last changed it, with its message and
  what the line was before; `<CR>` opens it in the Git panel, `y` copies its hash.

### Changed

- **Git blame beside the lines** (`<Space>ga`, or `<Space>ghB` as before): one label for each run
  of lines, saying who and how long ago, a bar along them, and the lines of the cursor line's
  commit lit. As wide as the names need, narrower in a small window; git reads the file's
  history in the background.
- **Search Everywhere** (`<Space><Space>`) redrawn: the files shown lately come first, the
  selected file (or the code around a match) is previewed, names have their git colour and
  letter, and the keys are along the bottom, in place of the tips. A match far along its line is
  brought into view. Recent Files and Open Files look the same.
- **One search window**: `<Space>/`, `<Space>sg`, `<Space>sw` and `<Space>sb` open Search
  Everywhere on its Text tab instead of a window of their own, and `Ctrl+D` (this file's folder
  only) works there however it was opened. Replace in Files keeps its window.
- **Replace in Files** (`<Space>sr`) looks like Search Everywhere, shows the selected match's
  line before and after, and asks before `Ctrl+A` replaces everything.
- **Themes**: the whole screen shows the theme you move to; `<Esc>` puts the old one back.
- **New, Rename, Paste and Delete** in the project tree: a name already taken is told while you
  type, and Delete says how many files a folder holds.
- **Settings** and the `<Space>` key guide redrawn; a long guide goes on in another column.
- **The status bar's label** names the popup that is open (`SETTINGS`, `HELP` ...) instead of
  `SEARCH` for all of them.
- **Aborting** a merge or rebase from the Conflicts dialog asks first.
- **Diff viewer**: `j` / `k` go from change to change instead of scrolling a line, long
  unchanged stretches are folded (`z` shows the whole file), `h` / `l` move long lines sideways,
  and `x` rolls the current change back (asking first when it is on disk).
- **Conflicts dialog**: it says what is being put together and how many conflicts each file has,
  and keeps resolved files listed, ticked. `j` / `k` move.
- **Merge window**: `y` yours, `t` theirs, `b` both, `x` neither, `u` takes a choice back, `<CR>`
  saves; `j` / `k` go from change to change and `h` / `l` move long lines. Leaving asks first
  once you made choices. A narrow terminal has the result below the two sides.
- **Git panel** (`<Space>gg`): the log has the panel's width, and under it the selected commit
  shows whole: its message, its files as a tree with added and removed lines, and the selected
  file's diff. Branches and tags are short labels, commits tell their age. `<CR>` goes further
  in (a branch: only its commits; a commit: its files; a file: side by side) and `<Esc>` back
  out; `<Space>` opens the actions, on a commit now also cherry-pick, new branch, tag and
  checkout. `n` makes a branch, tag or remote, `T` pushes the tags: the list has no command
  rows any more. A double click on a commit opens its actions, a single one just selects it,
  the keys along the bottom can be clicked, and a small terminal shows the pane keys go to.
- **Commit dialog** (`<Space>gc`): three panes, the files, the diff and the message, and
  `<Tab>` goes round them. `j` / `k` move and `<Space>` ticks in the files and in the diff
  alike (a change, or a line after `v`), instead of `]c` `[c` `x` `J` `K` `X`. A file
  tells its added and removed lines and git letter, a closed folder those of its files, and
  `a` ticks a whole group. The top sums up what is committed and on which branch, the message
  grows as you type and warns when its first line is too long, `c` without a message goes to
  it, and the panes and the keys along the bottom can be clicked.
- **Git Branches** (`<Space>gb`) is a table: each branch tells what is left to push or pull,
  how far it is from the main branch (or that it is merged) and when it was last worked on.
  `<CR>` switches at once; `<Space>` opens a branch's actions beside it, each with a key (`m`
  merge, `r` rebase, `d` delete ...). A name nothing has yet creates the branch. Tags and
  remotes have their own tabs (`<Tab>`), and remote branches you have here too are left out.
  Branches and tags are listed newest first, the current branch at the top, in the Git panel
  too. A name already taken is said while typing, and long questions are no longer cut.
- **`:help`** looks like Search Everywhere, and its keys are a list to go through: the selected
  one shows below in full, with when to use it and an example. `Ctrl+X`, which showed every
  example at once, is gone.
- **Command History** (`<Space>sc`) looks like Search Everywhere, finds a command by parts of it
  (`sbar` finds `:%s/foo/bar/g`), and `<Tab>` puts the marked one on the `:` line to change it
  before running it.
- **Flat panels**: the tree, the tab strip and the status bar stand off the text by their shade
  instead of lines and grey bars, in every theme. The active tab is open to the text and
  underlined; the underline greys, and the tree's title lights up, while the tree has focus.
- **Closing the last tab goes to the project tree**, shown again if it was hidden.
- The status bar shows the file as `project › folder › file`.

### Fixed

- **The project tree** has the open file selected from the start, not after the first key.
- **A rendered Markdown page** takes the new theme's colours when the theme changes.
- **The mouse wheel** scrolls the merge window, not the list of conflicts behind it.

## [0.1.0-alpha.4] - 2026-12-07

### Added

- **Marks**: `m{a-z}` / `m{A-Z}`, `'a` / `` `a ``, `''`, `'.` `'^` `'<` `'>`; marks follow edits.
- **Visual block mode** (`Ctrl+V`), with `I` / `A` / `c` / `$` on every line and block paste.
- **More vim keys**: `ge` `gE` `+` `-` `_` `|` `M` `(` `)` `is` `as`, `gJ`, `R`, `Ctrl+A` /
  `Ctrl+X`, `gp` `gP` `]p` `[p`, `gi`, `gv`, `=`, `gq` / `gw`, `g*` `g#`, `gn` `gN`, `g;` `g,`,
  `ZZ` `ZQ`, `Ctrl+^`, `gf`, `gx`.
- **Window keys**: `Ctrl+W x`, `Ctrl+W r` / `R`, `Ctrl+W H J K L`, `Ctrl+W _` / `|`.
- **Show whitespace**: `<Space>uW` draws spaces as faint `·` and tabs as `→`; again hides them.
- **Nim highlighting** (`.nim`, `.nims`, `.nimble`), with LazyVim's rules.
- **40 more languages highlighted, with LazyVim's rules**: C, C++, C#, Java, Kotlin, PHP, Ruby,
  Lua, SQL, Dart, Scala, Zig, Elixir, Haskell, R, SCSS, Vue, Svelte, XML, GraphQL, HCL,
  Terraform, Protobuf, CMake, Nix, diffs, Go templates, Jinja, INI, `.properties`, SSH config,
  git's config, commit message, ignore, attributes and rebase files, nginx, Starlark (Bazel),
  `justfile`, Hyprland's config, `.editorconfig`, Jsonnet, JSON5, `requirements.txt`; `.env`
  files as shell.

- **Macros**: `q{reg}` records, `@{reg}` plays (with a count), `@@` plays the last one again.
- **Flash jumps**: `s` labels matches of what you type, `S` labels the code around the cursor.
- **Insert-mode keys**: `Ctrl+W`, `Ctrl+U`, `Ctrl+R {reg}`, `Ctrl+O {command}`.
- **Auto-pairs** for brackets and quotes; `<Space>up` turns them off.
- **Text objects**: `ia` / `aa` (argument), `if` / `af` (function), `ic` / `ac` (class).
- **LazyVim keys**: `<Space>bd` `<Space>bo` `<Space>qq` `<Space>fn` `<Space>fr` `<Space>,`,
  `Alt+J` / `Alt+K`, `gco` / `gcO`; `:enew`.
- **Relative line numbers** (`<Space>uL` turns them off) and a 4-line scroll margin.
- **Help examples**: `Ctrl+X` in `:help` shows, for every key and command, when to use it
  and an example.
- **`:s` repeats and asks**: `&` / `:&` / `:&&` / `:s` repeat the last replacement, `\u` `\l`
  `\U` `\L` `\e` change its case and `~` is the previous one; `:s/…/…/c` asks about every
  match (`y` `n` `a` `q` `l`).
- **Commands over a range of lines**: `:d`, `:y`, `:m`, `:t` / `:co`, `:>`, `:<`, and
  `:g/{pat}/{cmd}` / `:v/{pat}/{cmd}`, which run one of them on every matching line.
- **Folds**: `za` `zo` `zc` `zO` `zv` `zM` `zR`, `zj` / `zk`, `[z` / `]z`, by the syntax tree
  (by indent without one). A closed fold is one line with `··· N lines`; `j` / `k`, counts,
  scrolling and `dd` / `yy` treat it as one.
- **Undo across restarts**: each saved file's undo history is kept in `~/.yked/undo`, so `u`
  goes on after the file is opened again (unless it was changed outside yked).
- **Command-line history**: `<Up>` / `<Down>` on the `:` line and in the `/` prompt bring back
  earlier ones starting with what was typed (`Ctrl+P` / `Ctrl+N`: all of them); kept in
  `~/.yked/history`. `<Space>sc` lists the commands run before; `<CR>` runs one again.
- **`<Tab>` completion** on the `:` line: command names, and files after `:e` `:w` `:sp` `:vs`
  `:sav`; the choices show over the status bar.
- **`:w {path}`** writes a copy (a new file takes the name) and **`:sav {path}`** saves under
  a new name; `:global` / `:vglobal` spelled out.
- **Searches**: `<Space>sw` (the word under the cursor, or the selection, in every file),
  `<Space>sb` (lines of this file), `<Space>sR` (the last search again), `<Space>fb` (open
  files).
- **Key tutorial**: `make tutorial` opens a page in the browser listing every key from
  `:help`, each with when to use it and an example to try, and a box to tick once done
  (kept in `tutorial/progress.json`, outside git); filter, hide what is done, progress per
  section.
- **Git change keys**: `]H` / `[H` (the last / first change), `ih` (a change's lines, after an
  operator or in Visual mode), `<Space>ghp` (the diff at the change under the cursor).
- **`.` repeats a terminal paste**: a pasted text has no keys to record, so `.` replays the
  text itself, as it does the keys of a typed change.
- **Crash recovery**: the text of every changed file is kept under `~/.yked/recovery` (at
  most once a second), and offered when the file is opened again: `y` loads it as one change
  (`u` takes it back), `n` or `<Esc>` drops it. Saving or undoing back drops the kept text.
- **Settings panel**: `<Space>us` or `:settings` lists the toggles — relative line numbers,
  whitespace, auto-pairs, the tree's hidden and ignored files — plus the theme, and `<CR>`
  flips a toggle or opens the theme picker. The toggles come in groups (Editor, Project tree,
  Appearance), each with a switch, and the theme's row shows its colours; the box is as wide
  as the longest theme's name. Each project keeps its choices in
  `<project>/.yked/settings`, applied when it opens; a project with no file yet keeps the
  defaults. Both read a global `~/.yked/settings` (or `$YKED_HOME`) under the project's own,
  key by key.
- **Themes**: the settings panel's theme row opens a picker — type to narrow the list, `<CR>`
  takes the theme, drawn at once — or set `theme = {name}` in a settings file. Thirteen
  themes: Darcula — yked's own look, and the default — classic (Darcula's colours on the
  terminal's own background and text, as yked looked before themes), dracula, nord,
  solarized-dark and -light, gruvbox-dark and -light, catppuccin-mocha and -latte,
  tokyo-night, one-dark and monokai. The whole screen follows the theme: syntax colours, git status, diffs, the tree,
  tabs, popups, and the background under the text and the tree, so a light theme reads in a
  dark terminal. Each theme is a file in `themes/` built into the binary: a new one is a
  dozen colours (`themes/README.md`), the rest of the screen mixed from them.

### Changed

- **Grammars bumped to nvim-treesitter's pins** (`make grammars-outdated`, `make grammars-bump`):
  Go, HTML, JavaScript, JSON, Make, Python, TypeScript, YAML, Dockerfile, and the newly added C,
  C#, Kotlin, PHP, SQL, CMake, Elixir, Scala, Dart, Nix, Protobuf, Jinja, `.gitattributes` and
  Starlark, with nvim-treesitter's newest rules. Make now colours a variable's name rather than
  its value, as LazyVim does.
- **Grammars built in compressed**: every language's grammar is built into yked with its tables
  compressed and unpacked the first time the language is used, so 58 parsers fit in 16.5 MB
  (the 15 languages before took 15.6 MB).
- **The older languages use LazyVim's highlighting rules**: Rust, Go, Python, JavaScript,
  TypeScript, TSX, JSON, TOML, Bash, Markdown, HTML, CSS and Dockerfile are highlighted with
  nvim-treesitter's rules — the ones LazyVim uses — instead of tree-sitter's own. Colours change
  in places to match LazyVim: `fn` is `keyword.function`, JSON keys `property`, Markdown
  headings, bold and code `markup.*`, HTML attributes `tag.attribute`, a Dockerfile RUN's shell
  commands `function.call`. Dockerfile's grammar is now the one nvim-treesitter pins, so
  Containerfile is coloured by it too.
- **`n` / `N`** always search down / up, even after `?` or `#`, as in LazyVim.
- **`gc`** leaves the cursor where Neovim does (`gcc`: the line's first non-blank).
- **Visual `s` / `S`** are flash jumps now, as in LazyVim (`c` / `C` still change).
- **Help**: a list of sections on the left (`<Tab>` goes to the next), badges naming the modes
  a section's keys work in, keys coloured by kind, filter matches highlighted, long lines
  wrapped; it opens at the section about where you are.
- **A web link asks before it opens**: `gx`, `<CR>` or a click on an http, https or mailto
  link shows it and waits for `y`; any other key leaves it closed.
- **The git watcher skips ignored folders**: a change inside one git ignores (a build writing
  `target/`) no longer reads `git status`; 10 000 such writes read it zero times. Editing an
  ignore file takes effect at once.
- **Trusted folders**: yked warns when it opens a repository whose local config can run
  programs — `core.sshCommand`, hooks (`.git/hooks` or `core.hooksPath`) and `.gitattributes`
  filters — because a repository found online can carry them.

### Fixed

- **yked no longer works while idle.** Reading a folder, which the Project tree and `git status`
  do, counted as a change to it, so each read caused the next: in a git repository an idle
  yked ran `git status` without end and used most of a CPU core. Only real changes count now.

## [0.1.0-alpha.3] - 2026-12-05

### Added

- **Scrolling**: `Ctrl+D` / `Ctrl+U`, `Ctrl+F` / `Ctrl+B`, `Ctrl+E` / `Ctrl+Y`, `zz` / `zt` / `zb`.
- **`:s/old/new/g`** with vim's ranges (`%`, `'<,'>`, `3,7`, `.,$`), groups and flags; `:` in
  Visual mode acts on the selected lines; `:42` goes to a line.
- **Comments**: `gc` toggles them as Neovim does (`gcc`, `gcip`, `gc` in Visual mode).
- **Case operators**: `gu` / `gU` / `g~` (`gUiw`, `guu`), `u` / `U` in Visual mode.
- **Jump list**: `Ctrl+O` goes back to where `G`, a search, `%`, `:42` or opening a file came
  from, `Ctrl+I` (or `<Tab>` outside Markdown) forward again.
- **Copy, cut and paste in the Project tree**: `y` copies the selected file or folder, `x` cuts
  it, `p` pastes into the selected folder or beside the selected file; the waiting item stays
  highlighted, and a taken name proposes one with `-new`.
- **A cursor in every popup's input**: `<Left>` / `<Right>` / `<Home>` / `<End>` move through
  the typed text and typing inserts there, in the file dialogs, Git Branches, the help filter,
  Search Everywhere, Find / Replace in Files and the Git panel; long inputs scroll to keep it
  in sight.

### Changed

- **The Commit dialog groups files under their folders** in a tree: folder titles
  (`▾ [x] docs/ 3 files`) that `l` / `<CR>` open or close, `h` closes an open title or
  selects the folder above, `<Space>` (or a click on the title's `[x]`) ticking every file
  under it in its group; the title's tick shows all, some or none of them in, single-folder
  chains merge into one title (`▾ ui/deep/er/`) and files sort ignoring case. The grey
  folder after each file's name is gone, the tree shows it.
- **Hidden and git-ignored files are left out** of the Project tree, Search Everywhere and
  Find in Files, as in LazyVim; `H` / `I` in the Project tree take them in (`.env`, `target/`).
- **The empty window's tips show in two columns**: the Project tree's keys beside the ones that
  work everywhere, stacked in a narrow window; they left the Project panel's foot.

### Fixed

- **Undo in Insert mode matches LazyVim**: typing `,` `.` or `;` ends an undo step (LazyVim's
  break points), and so does moving with an arrow key or a click, so `u` takes back a long
  insert a piece at a time instead of all at once.
- **Vim keys yked lacks no longer misfire**: `qa`, `ma`, `'a` used to run `a` and start typing;
  they, and `R`, `s`, `Ctrl+V`, `Ctrl+A`, now say they are not in yked yet.
- **Pasting from the terminal** is fast and keeps the text's indentation: a paste now arrives in
  one piece (bracketed paste) instead of key by key, where every line break added autoindent
  and every char redrew the screen. In Normal mode it goes after the cursor, in Visual mode it
  replaces the selection, `u` takes back only the paste (not what was typed before it in the
  same Insert), and it never runs as keys (a pasted `dd:wq<CR>` no longer edits and
  saves).

## [0.1.0-alpha.2] - 2026-12-02

### Added

- **Suspend**: `Ctrl+Z` (or `:suspend` / `:stop`) puts yked in the background of the shell, as in
  Neovim; `fg` brings it back.
- **Commit and Push**: `Ctrl+P` (or `P` in the file list) in the Commit dialog commits, then
  pushes.
- **Mouse in the Commit dialog**: a click picks a file, a click on its `[x]` ticks it, a double
  click shows its diff, the wheel moves through the files.

- **Resizing splits**: `Ctrl+W +` / `-` / `>` / `<` (with counts), `Ctrl+W =`, LazyVim's
  `Ctrl+Up/Down/Left/Right`, and dragging the divider (or a lower window's tab bar).
- **Project tree file operations**: `a` adds a file or folder, `r` renames, `d` deletes (after
  asking), `u` refreshes; open tabs follow a rename and close on a delete.
- **The Project tree follows the current file**, opening its folders, as LazyVim's explorer.

- **Roll back from the Commit dialog**: `d` restores the selected file to the last commit,
  after asking.
- **Annotations**: coloured by age; a click shows the commit in the Git panel.
- **Log branch filter**: `<Space>` on a branch in the Git panel shows only its commits.
- **Markdown preview**: vim motions and `/` search on the page, a double click selects a
  word, links follow with `gx`, `<CR>` or a click, table columns honour their alignment, and
  the page opens where the text's cursor was.

- **Pictures in the terminal**: an image the terminal can draw (kitty graphics protocol:
  Kitty, Ghostty, WezTerm) shows where a Markdown page has it, at its own size or scaled to
  the room, sharp while it scrolls; a `.png`, `.jpg`, `.gif`, `.webp` or `.bmp` file opens as
  an image. JPEG, GIF, WebP, BMP and SVG are decoded by yked and scaled to the cells they are
  shown in, on a worker thread, so drawing never waits; `<Tab>` on an `.svg` file shows the
  drawing instead of its markup, filling the window however small its own size. On a page,
  an SVG with only a `viewBox` fills the width, as in a browser. An SVG only yked can draw in part — one whose `<image>` it may
  not read, or whose words no font on the machine can set — is not drawn at all, and its text
  stays, rather than a page with a hole in it. Animated GIFs and WebPs play, in their tab and
  on a page. Terminals without the protocol keep the
  `[image: name]` text.

- **Markdown preview rendering**: GitHub alerts, footnotes, definition lists, superscript and
  subscript, wikilinks, math, common HTML tags, web addresses as links, wrapped table cells
  and code lines, a code block's language, distinct heading levels; a link's target shows in
  the message line, `<Tab>` back to the text follows the page, and `file.md#heading` opens
  that file's page at the heading.

- **Line-level partial commits**: `J` / `K` and `X` in the Commit dialog tick single lines.
- **`>>` on disk**: in the diff viewer opened from the Commit dialog, it rolls the change back
  in the file.
- **Long histories**: the Git Log reads more than 10,000 commits as you scroll.
- **Tags**: `t` on a commit in the Git panel marks it, New Tag… in the Branches popup marks the
  last one; the Tags group lists them with the commit they mark, and a tag can be looked at (no
  branch checked out), branched from, sent to the remote or deleted (after asking). `<Space>` on
  a tag limits the Git Log to its commits. Push sends the branch only; **Push Tags** (`<Space>gt`,
  or its line at the top of the popup) sends the tags.
- **Remotes**: the Branches popup lists the remotes with their addresses; Fetch one, Push the
  current branch there, forget the branches that no longer exist there, change its address or
  remove it (after asking); Add Remote… asks for a name and then an address; a remote branch can
  be taken off the remote (after asking).
- **The Git panel's panes are resizable**: drag the `│` between Branches / Log / Files, as the
  window splits are; a pane and the Log never go under their minimum.
- **Long lines are not cut**: a commit message that does not fit the Details pane continues on
  the next row; in a narrow Log the author and date step out so the subject gets the room.
- **Filtering the branch, tag and remote list**: `/` in the Git panel's Branches pane types a
  filter there (the title shows `Branches / …`, `<CR>` keeps it, `<Esc>` clears it, and it survives
  the lists being read again); `/` in the Log or Files pane still filters the Log. A group longer
  than 40 lines is cut short with "… N more — type", so a repository with thousands of refs stays
  readable and typing narrows it.
- **The Git panel answers the mouse**: a click on a line of the Branches, Log or Files pane moves
  that pane's selection to it, and a double click opens it as `<Enter>` does; the wheel and
  dragging the `│` keep working.
- **Ahead and behind without the remote's name**: the Branches pane marks a branch `main ↑1 ↓2`
  instead of `main origin/main ↑1 ↓2`, which was cut off. What it follows is in the branch's
  actions, on a line of its own above them (`follows origin/main ↑1 ↓2`, `follows no remote
  branch`; a tag says `marks 1a2b3c4`, a remote its address).
- **A commit's actions in the Git Log**: `<Enter>` on a commit line, or a click on it, asks what
  to do — **Undo** takes the branch's last commit off and brings its changes back as uncommitted,
  unstaged ones (what it added is unversioned again, and nothing of it is left in git's index);
  **Revert** puts the opposite of any commit in the Log back into your files and opens the Commit
  window with git's own `Revert "subject"` ready, so you record it yourself (it can stop at
  conflicts, which are resolved as after a merge, and `a` aborts the revert). `<Esc>` from them is
  back at the Log.
- **Force Push**: `P` in the Git panel, asked about first. It sends your branch over what is on
  the remote, but only what you have seen: a remote nobody fetched is not overwritten.

### Changed

- **Commits run in the background**: a slow pre-commit hook no longer freezes the screen; the
  status line shows the commit running, and a refused commit keeps the dialog open.
- **One `<Esc>` is enough to leave a branch, tag or remote's actions**, a commit's actions, the
  New Branch…, New Tag… and Add Remote… name prompt, or a question, opened from the Git panel: the
  list they came from is on screen behind the popup, so `<Esc>` closes it and lands back on the
  Log. The Branches popup opened on its own (`<Space>gb`) still goes back to its own list.

### Security

- Opening a folder no longer runs the program a repository's `core.fsmonitor` names: git runs
  with `-c core.fsmonitor=false`.
- A branch named like a git option (`--exec=…`, `--output=…`, which a clone can bring) is
  refused before rebase, merge, checkout, rename, delete, the Log filter or Update Project.
- So are tag names, remote names and addresses, and the branch taken off a remote.
- Markdown links open in the browser only for `http`, `https` and `mailto`; file links open
  only inside the project.
- The Project tree's New and Rename can't create or move files outside the project.

### Fixed

- `<Enter>` on a branch, tag or remote found by filtering the Git panel's Branches pane opened the
  actions of whatever sat on that line number of the full list, and could run a Push or an Update
  Project instead.
- **A file gone from disk is not offered for a commit**: the Commit window lists what is on disk
  against the last commit, so a difference sitting only in git's index — a file staged as new and
  then deleted, what git calls `AD` — is no longer listed as a tracked change ready to commit.
- Rolling back one file no longer saves every other unsaved file.
- The Git Log filter's cursor lines up after a branch name with wide characters.
- A table column squeezed narrow keeps room for a wide character.
- An unreadable blame time no longer skews the annotations' age colours.

## [0.1.0-alpha.1] - 2026-11-28

The first alpha: a terminal code editor with vim keys (LazyVim style) and an IDE-style UI, in
one binary. Expect rough edges; LSP and debugging are not there yet.

### Added

- **Vim editing**: Normal, Insert, Visual and Visual Line modes; operators, motions, text
  objects, counts, registers, `.` repeat, undo / redo, search, `:` commands. Where LazyVim and
  Neovim differ, yked follows LazyVim. The unnamed register is the system clipboard.
- **IDE layout**: the Project tree, editor tabs, split windows, Search Everywhere
  (`<Space><Space>`), Find and Replace in Files (`<Space>/`, `<Space>sr`) with case, whole-word
  and regex toggles, and a which-key guide after `<Space>`.
- **Syntax highlighting** with tree-sitter for Rust, Go, Python, JavaScript, TypeScript, TSX,
  JSON, TOML, Bash, YAML, Markdown, HTML and CSS; a rendered Markdown preview on `<Tab>`.
- **Git**, through the installed `git`: gutter change markers, the Commit dialog with partial
  commits and a vim message box, a side-by-side diff, the Git panel with the log and its branch
  graph, branches, Update Project / Push / Fetch, conflicts with a three-way merge window, and
  blame.
- **`:help`** (`F1`): every key and command, filterable.

### Installing

Download the binary for your platform below (macOS arm64, Linux x86_64 or arm64), make it
executable and put it on your `PATH`. Check it against `SHA256SUMS`, or its `.sigstore.json`
bundle with `cosign verify-blob`. On macOS the binary is not notarized yet: after downloading
it with a browser, run `xattr -d com.apple.quarantine yked-aarch64-apple-darwin-*` once.

[Unreleased]: https://github.com/yuriy-kovalchuk/yked/compare/v0.1.0-alpha.6...HEAD
[0.1.0-alpha.6]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.6
[0.1.0-alpha.5]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.5
[0.1.0-alpha.4]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.1
