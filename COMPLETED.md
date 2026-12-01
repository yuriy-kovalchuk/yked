# yked: completed

What is built, by milestone. What is left is in `PLAN.md`.

## M0: Toolchain and skeleton

1. Install the toolchain: `rustup` (stable), then `make setup` (release targets, zig, cargo-zigbuild, cargo-hack, cargo-bloat).
   → verify: `cargo --version`, `zig version`
2. `git init`, `cargo init --name yked`, `.gitignore` (`target/`, `dist/`, `bin/`).
3. Add `Cargo.toml` with the release profile and an empty `[features]` table:
   ```toml
   [profile.release]
   opt-level = 3
   lto = "fat"
   codegen-units = 1
   strip = true
   panic = "abort"
   ```
4. `main.rs`: `--version` prints `option_env!("YKED_VERSION").unwrap_or("dev")`.
   → verify: `make build && ./bin/yked --version`
5. CI/CD on GitHub Actions (`.github/workflows/`): `ci.yml` runs `make check`, `make check-features` and builds the three binaries (Linux musl with zig on Ubuntu, macOS natively on a macOS arm64 runner) on every push to `main` and every PR; `cd.yml` turns a `v*` tag into a GitHub Release with the binaries, `SHA256SUMS` and cosign signatures, its notes from `CHANGELOG.md`.
   → verify: all four binaries appear in `dist/`

## M1: Open, edit, save, on the vim pipeline

- Terminal setup/teardown with crossterm (raw mode, alternate screen, restore on panic).
- `text::Buffer` on `ropey`: load, insert, delete, save; final newline held aside like vim.
- Key → Dispatcher → Keymap → Action → Editor pipeline with Normal/Insert modes.
- Starter keys: `h j k l 0 $ gg G i a x`, arrows, Home/End, Esc, Enter, Backspace, Delete, Tab; Ctrl+S save.
- Render the buffer with a line-number gutter and a status bar; scroll both ways.
- → verify: unit tests for buffer, motions, keymap, editor keys, viewport; manually open, type, save, reopen.

## M2: Vim engine (the core subset)

Built in four checkpoints: **2a** counts + motions and command mode `:w :q :q! :wq :x`, **2b** operators, registers, Visual and V-Line mode, **2d-1** undo/redo, **2c** text objects + `>`/`<`, **2d-2** `.` repeat, `:e`, and the missing insert/edit keys `A I o O J r ~`.
Ctrl+C follows Neovim: leaves Insert or the command line, and in Normal mode only explains how to exit.
Reference behaviour is LazyVim (where it differs from plain Neovim). Checked during development by replaying the test cases in headless Neovim with the LazyVim config (script kept outside the repo).

- Modes: Normal, Insert, Visual (char/line), Command (`:w`, `:q`, `:wq`, `:e`).
- Motions: `h j k l w b e W B E 0 ^ $ gg G f t F T ; , % { }`, counts.
- Operators: `d c y` + motions, `dd cc yy`, `x p P`, `.` repeat.
- Text objects: `iw aw i" a" i( a( i{ a{ ip ap`.
- Undo/redo (`u`, `Ctrl+R`), unnamed and named registers, system clipboard via `"+`.
- Suspend as in Neovim: `Ctrl+Z` (Normal, Visual, the Project tree) and `:sus[pend]` / `:st[op]` hand the terminal back to the shell and stop yked (SIGTSTP); `fg` takes the terminal again and redraws everything.
- → verify: table-driven tests of the form *(text, cursor, keys) → (text, cursor)*. This suite grows with every motion added.

## M3: Syntax highlighting

- Feature-gated grammars (`lang-rust`, `lang-go`, `lang-python`, `lang-javascript`, `lang-typescript`, `lang-json`, `lang-toml`, `lang-bash`, `lang-yaml`, `lang-markdown`, `lang-html`, `lang-css`) with the highlight rules bundled in each grammar crate.
- Injections from each grammar's own rules: Markdown inline text, code fences, front matter; HTML `<script>`/`<style>`.
- Incremental re-parse on each edit; only visible lines are queried. Measured fast enough to stay on the main thread (2.5 ms per keystroke on 50k lines).
- Darcula colours in code for now; a TOML theme waits for the config file.

## M4: IDE shell

Built in four checkpoints: **4a** editor tabs, **4b** leader key + Project tool window, **4d** mouse (pulled forward), **4c** Search Everywhere.

- 4a: one `Document` per tab (text, syntax, cursor, scroll); tab bar on top with modified marks and folder names for same-named files; `:e` opens or switches tabs; `H`/`L`, `[b`/`]b`, `:bn`/`:bp`; `:bd[!]`; `:wa`, `:wqa`/`:xa`; `:q` checks every tab; `yked a b c` opens three tabs.
- 4b: `yked folder` opens the Project tool window focused (folders first, `.git` hidden, folders read on expand); `j k gg G`, `l`/Enter/→ open or expand, `h`/← close or go to parent, `q` hide, Esc back to the editor; `<Space>e` shows/hides/focuses; `Ctrl+H`/`Ctrl+L` move focus.
- 4d: yked takes the mouse: click places the cursor / selects a tree row / switches tabs; drag selects inside the editor only (Visual mode); double-click selects a word or opens a tree item; wheel scrolls the text or moves the tree selection; mouse reporting is turned off again on exit and on panic.
- 4c: Search Everywhere (Files) on `<Space><Space>` / `<Space>ff`: popup (tab strip, query, results with icon, name with matched letters, folder in grey); files from the project root honouring `.gitignore`; fuzzy matching with nucleo; ↑↓ / Ctrl+N/P / Ctrl+J/K, Enter, Esc, Ctrl+W, Ctrl+U; mouse click/double-click/wheel, click outside closes.
- Also: the unnamed register is the system clipboard, like LazyVim's `unnamedplus`; Nerd Font file icons in the tree, tabs and search results.
- Search in the file: `/` `?` `n` `N` `*` `#`, counts, with operators (`d/foo<CR>`) and in Visual mode; vim's magic syntax translated to Rust regex (`\<`, `\(`, `\c`); smart case as in LazyVim; wraps with vim's messages; matches highlighted as you type and after, current one brighter; Esc / `:noh` clear.
- Find in Files on `<leader>/` / `<leader>sg`: dialog (Cc / W / .* toggles on Ctrl+T/E/G, results with file and line, preview with syntax colours); searches on a background thread, results stream in, a new query cancels the old search; honours `.gitignore`, skips binary files, stops at 1,000 matches; Enter opens at the match, centred.
- Replace in Files on `<leader>sr` (Tab between fields, Ctrl+R replace selected, Ctrl+A replace all; open tabs change as one undo step, other files on disk; regex `$1` groups); In Project / Directory scope on Ctrl+D; a Text tab in Search Everywhere (Tab switches, query kept); parallel search (16k files: ~0.4 s); searches see unsaved text of open files.
- `:help` / `:h` / `F1` / `<Space>sk`: every key and command in sections with short explanations (vim grammar, text objects, registers ...), filterable; tests fail when a binding or `:` command is missing from it (RULES.md).
- Split windows: `<Space>|` / `Ctrl+W v` / `:vs [path]` beside, `<Space>-` / `Ctrl+W s` / `:sp [path]` below; each window has its own tabs and windows on one file share its text; `Ctrl+H/J/K/L` and `Ctrl+W h/j/k/l/w` move focus (`Ctrl+H` from the leftmost window goes into the tree); `<Space>wd` / `Ctrl+W c` / `:close` close a window and hand its tabs to the next one, `Ctrl+W o` / `:only`; `:q` closes a window while there are others, `:qa` quits; a click focuses a window; in the Project tree `Ctrl+V` / `Ctrl+S` open the file in a split beside / below, as in LazyVim's explorer.
- An empty window (no file in it, as `yked` or `yked .` starts, with the current folder in the Project tree, or after `:q` closes the last file) shows no tab and the main keys in its middle: Search Everywhere, Find in Files, Project, Git, Commit, help and quit; they go away once you type; a test checks each listed key is bound to what it names.
- Find / Replace in Files and Search Everywhere's Text tab show tips while there is nothing to list (no query yet, or a bad regex): each toggle with its key and whether it is on, regex examples, and in Replace in Files how replacing and `$1` / `${name}` groups work; `:help` explains case, whole words, regex and replacing, with examples a test checks against the real search.
- Keys are written with Ctrl spelled out in `:help` and the popups' hints (`Ctrl+R`, `Ctrl+W v`), not vim's `<C-r>`; the help filter still finds a key typed as `<c-r>`.
- Leader guide, as LazyVim's which-key: `<Space>` and a 200 ms pause show a small window at the bottom right with the keys that can follow and a short name for each (`+git`, `+hunks`, `+search` ... open more); it follows each key typed, a click on a key runs it, `<Esc>` or a click elsewhere cancels; a test checks every leader key has a name.
- The Project tree follows the disk: the root and every open folder are watched (each on its own, so an unopened `target/` costs nothing), and files or folders added, removed or renamed outside yked show up within a moment, open folders staying open and the selection staying on its file.
- The Project tool window's right edge (`│`) drags with the mouse to make it wider or narrower (at least 16 columns, and the editor keeps 20); the width stays while the tree is hidden.
- The key guide also shows after `Ctrl+W` (as LazyVim's which-key): the window keys, the new resize ones included; on-screen tips for the new keys: the Git panel's `Space this branch only`, the Commit dialog diff's `J K line  x X tick  d roll back`, the diff viewer offering `>>` only where it works, the Project tree's `a new  r rename  d delete  u refresh` at its foot while focused, and a message-line tip when a Markdown page opens or annotations turn on.
- Resizing splits: `Ctrl+W +` / `-` (a line taller / shorter) and `Ctrl+W >` / `<` (a column wider / narrower), with counts, LazyVim's `Ctrl+Up/Down/Left/Right` (by 2), `Ctrl+W =` (all equal); the room comes from the windows after, then before, each keeping 2 lines / 4 columns; a drag of the divider between side-by-side windows, or of a lower window's tab bar past its tabs, moves the edge; sizes keep their proportions when the terminal resizes, and opening or closing a window in a split makes its windows equal again (Neovim's `equalalways`).
- Project tree file operations, as LazyVim's explorer: `a` makes a file in the selected folder (or beside the selected file), with any folders its name needs, or a folder when the name ends in `/`; `r` renames (starting from the name), `d` deletes after asking (a folder with what is in it); a name already taken is never replaced and keeps the dialog open; an open file that is renamed keeps its tabs and unsaved changes, one that is deleted has its tabs closed; `u` reads the folders again; while the tree shows it follows the file being edited, opening its folders and selecting it.
- Copied text lights up for 150 ms after any yank (`yy`, `yw`, `y` in Visual mode, `y` on the Markdown preview), as LazyVim's yank highlight; deletes don't.
- Markdown preview: `<Tab>` in Normal mode on a `.md` / `.markdown` file shows the rendered page instead of the text, `<Tab>` again the text; parsed with `pulldown-cmark`; headings underlined (`═` / `─`), bold, italic, strikethrough, inline code on a background, links underlined, bullet and numbered lists that nest, task boxes (`☐` / `☑`), quotes with a bar, rules, tables lined up with box-drawing lines, code blocks in their fence language's syntax colours, `[image: alt]`, front matter hidden; the page is read-only with its own cursor: `hjkl` and the arrows move (counts repeat), the wheel scrolls, a click places the cursor and a drag selects, `v` / `V` select, `y` copies the text as shown to the clipboard, `:` still types commands; each page is rendered once per text and width (55 ms for a 22,000-line file, then about 3 ms per key); each language's highlight rules are compiled once and shared, which also speeds up opening files and the diff previews.

- Markdown preview, more: vim's motions and searches on the page (`w b e W B E 0 ^ $ gg G { } % f t ; ,`, `/ ? n N` with counts and wrapping, on the page's text as shown, through the editor's own motions); a double click selects a word; links follow with `gx` / `<CR>` or a click (`#heading` jumps on the page by GitHub's anchor names, `http(s)` / `mailto:` open in the browser through `open` / `xdg-open`, a relative path opens the file in a tab); table columns follow their `:--` / `:-:` / `--:` alignment; `<Tab>` opens the page at the text's cursor (each page line knows the text line it came from).
- Markdown preview, rendering: GitHub alerts (`> [!NOTE]` … `[!CAUTION]`, a coloured bar and title); footnotes as `¹` (`gx` goes to the note) with their notes numbered; definition lists; `^sup^` / `~sub~` in small raised or lowered chars where Unicode has them; wikilinks (`[[Page]]` opens `Page.md`); math in code style; the common HTML tags (`<br>`, `<b>`, `<i>`, `<kbd>`, `<a href>`, `<img alt>`, `<details>` / `<summary>`, block tags; comments and others left out); web addresses in text as links; quote bars on blank lines inside quotes; headings 4–6 each a step quieter; loose lists spaced out; table cells wrap in their columns when the table is too wide (narrow columns keep their width); long code lines go on below after `↪`, and a code block shows its language at the right of its first line. Behaviour: on a link the message line shows where it goes; `<Tab>` back to the text puts the text's cursor at the part of the page moved to; `file.md#heading` opens that file's page at the heading. No new dependencies: pulldown-cmark's own options.

## M5: Git, part 1

- 5a: runs the installed `git` (`--no-optional-locks`), `status --porcelain=v2` parsed on a worker thread; `notify` (+ `notify-debouncer-mini`) watches the repository and reads status again 200 ms after files settle, so outside changes (another terminal's `git commit`) show too; branch (or short commit id) on the right of the status bar; file names coloured as in Darcula in the Project tree and tabs (modified blue, added green, untracked red, ignored olive, conflict red), folders holding changes blue.
- 5b: gutter markers against the last commit (HEAD), worked out with `similar` whenever the text changes (about 7 ms per keystroke on a 50,000-line file, diff and drawing together): green bar added, blue bar modified, grey notch deleted; files added since the commit show all lines added, untracked and ignored ones none; `]h` / `[h` jump between changed blocks and wrap (LazyVim's gitsigns keys); branch moved to the left of the status bar, after the mode.
- 5c: Commit dialog on `<leader>gc` (`<leader>gg` until the Git panel took it in 7d), a popup over the editor (`<Esc>`/`q`/a click outside close it, ticks and message kept; committing closes it): Changes (ticked) and Unversioned Files (unticked) groups with git colours and grey folders; `j k` move, `<Space>` ticks, `<CR>`/`l` open, `<Tab>`/`i` type the message, `Ctrl+A`/`A` Amend (starts from the last message), `Ctrl+C`/`c` commits exactly the ticked files (`git commit -- paths`, unversioned ones `git add`ed first; other staged changes stay staged); ticks and the message survive status refreshes and hiding; every untracked file listed (`--untracked-files=all`), folders of only-untracked files red; the selected file's diff on the right (unified, 3 lines of context, old and new line numbers, added lines on green and removed on grey, `+n -n` counts, `Ctrl+D`/`Ctrl+U` scroll), against the last commit and the file on disk, so it is what gets committed; it follows the selection and changes on disk.
- Syntax colours in the Commit dialog's diff: removed lines coloured from the old text, the others from the new, so each side's strings and comments stay whole.
- The commit runs on a worker thread (`commit::Request`, run as a background `remote::Task`, one git operation at a time), its progress in the message line, so a slow pre-commit hook leaves the screen working; done, the dialog clears and closes; refused, it stays open with its ticks, its message and git's complaint in the message line.
- Commit and Push: `Ctrl+P` (also while typing) / `P` in the file list commits, then pushes as `<leader>gp` does.
- Mouse in the Commit dialog: a click selects a file (and leaves the message), a click on its `[x]` ticks it, a double click shows its side-by-side diff, the wheel moves through the files.

## M6: Git, part 2

- 6a: side-by-side viewer over the whole screen: HEAD on the left, the working tree (from the Commit dialog's `<CR>`) or the editor's text with unsaved edits (`<leader>gd`) on the right; rows lined up with `similar`, modified rows blue, added green, removed grey, gaps darker; syntax colours on both sides; `j k Ctrl+D Ctrl+U gg G` scroll, `]c [c` (and `]h [h`) jump between changes and wrap, `q`/`<Esc>` go back where you were.
- 6b: the changed characters inside a modified row picked out in a brighter blue (`similar`'s char diff, skipped for lines that hardly match).
- 6c: rollback to the last commit as one undoable edit: `<leader>ghr` the change under the cursor, `<leader>ghR` the whole file (gitsigns' keys); `>>` / `do` in the viewer on the change `]c` jumped to (marked »), when it shows the editor's text.
- The Commit dialog's message box is a small vim editor (its own `Editor` and dispatcher): typing in Insert mode, `<Esc>` for Normal mode with motions, `v` / `V`, `y` / `d` / `p` through the editor's registers (so copy and paste are shared with the editor), `u`; `<Esc>` in Normal mode goes back to the file list; the dialog's keys (`<Tab>`, `Ctrl+C`, `Ctrl+A`, `Ctrl+D` / `Ctrl+U`) still work; its mode shows in the box and in the cursor's shape.
- 6d: partial commits instead of a staging area: in the Commit dialog `]c` / `[c` pick a change of the previewed file and `x` ticks it in or out (`[-]` in the list, left-out changes lose their colour); the commit is built in a temporary index (`read-tree HEAD`, `git add` for whole files, `hash-object` + `update-index` for partial ones), so the working tree keeps the left-out edits and other staged changes stay staged.
- Rolling back from the Commit dialog: `d` on a file asks, then restores it to the last commit on disk and in the index (`git restore --source=HEAD --staged --worktree`: a modified or deleted file gets its committed text back, an added one goes, a renamed one is back under its old name); unsaved edits are saved first and so go too, open tabs reload; unversioned files and conflicts are refused.
- Line-level ticking in partial commits: `J` / `K` move `»` from one changed line to the next, `X` (or a click on a line's tick column) takes just that line in or out, `x` still takes the whole change; a change's first line shows `[x]`, `[-]` or `[ ]`; the commit records the last commit's text with only the ticked lines changed (a removed line ticked goes, an added one comes in).
- `>>` / `do` in the diff viewer opened from the Commit dialog rolls the change back in the file on disk (unsaved edits saved first, line endings kept, open tabs reload, the view and the dialog follow); in a commit's diff from the Git panel it says history stays as it is.

## M7: Git, part 3

- 7a: Git Branches popup on `<leader>gb` or a click on the branch in the status bar: New Branch, Local and Remote branches with their upstream and ↑↓ counts, typing filters; a branch's actions: Checkout (a remote one gets a local tracking branch), New Branch from it, Merge into current, Rebase current onto it, Rename, Delete; Smart Checkout (stash, checkout, unstash) offered when local changes are in the way, a forced delete when a branch isn't merged; merge / rebase stopping at conflicts says so (resolving them: 7c); open files without unsaved edits reload when they change on disk.
- 7b: Update Project (`<leader>gu`: fetch, stash local changes, merge or rebase per `pull.rebase`, unstash), Push (`<leader>gp`: a new branch gets `-u` to origin or the only remote; a rejected push says to update first) and Fetch (all remotes, pruned), also at the top of the Git Branches popup; run on a worker thread with git's progress line at the bottom; git never prompts (`GIT_TERMINAL_PROMPT=0`, ssh in BatchMode unless `core.sshCommand`/`GIT_SSH_COMMAND` is set); unsaved files are saved first.
- 7c: conflicts: the Conflicts dialog opens by itself when a merge, rebase, Update Project or Smart Checkout stops at conflicts (and on `<leader>gm`): `y` Accept Yours, `t` Accept Theirs, `Enter`/`m` the merge window, `a` Abort, `c` Continue Rebase once all are resolved; the merge window shows Yours | Result | Theirs lined up (three-way regions from `similar`), non-conflicting changes applied at once, conflicts red, `]c [c`, `>>` / `<<` take a side (both when both), `x` neither, `Ctrl+S` saves and marks resolved; during a rebase Yours is still your work; when a merge has no conflicts left the Commit dialog opens with git's merge message, and a merge is committed from the real index so it keeps what the merge brought.
- 7d: the Git panel on `<leader>gg`: Branches (the Git Branches list; `<CR>` its actions in the popup) | Log of every branch (`--topo-order`, up to 10,000 commits) with a lane graph (each line of history keeps its column and colour, merges fork and join with box-drawing lines) and branch labels | the selected commit's changed files and message; `<Tab>` between panes, `<CR>` on a file shows its diff in that commit, `/` filters by message, author, hash or branch; lazygit-style one-key `u` Update, `p` Push, `f` Fetch, `c` Commit dialog (over the panel); `<leader>gf` one file's history; read again on a commit, checkout, merge or fetch.
- 7e: Annotate with Git Blame on `<leader>ghB` (gitsigns' key): date and author before the line numbers, read once per file at the last commit (`git blame --porcelain HEAD`) and following edits through a line diff, so typing never runs git; lines not committed yet are blank; read again after a commit; `<leader>ghb` puts the cursor line's commit (hash, author, date, subject) in the message line.
- Annotations coloured by age, from warm and bright for a file's newest change to grey for its oldest (each commit's time from `git blame --porcelain`); a click on one opens the Git panel with its commit selected (a Log filter that hides it is cleared).
- The Log reads 10,000 commits at a time and the next 10,000 when the selection gets within 100 of the last one read (its header says "more below" until all are read); selecting a commit from an annotation reads on until it is there.
- A branch filter in the Log: `<Space>` on a branch in the Git panel's Branches pane shows only its commits (`git log <branch>`), the Log's title names it; `<Space>` again shows every branch.
- Incoming / outgoing commits next to the branch in the status bar (`main ↓3 ↑1`, from status's `branch.ab`, as of the last fetch).
