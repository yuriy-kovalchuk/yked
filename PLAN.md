# yked: plan

What is left to build. Each milestone ends with something usable and tests that prove it. Do not
start the next one until `make check` is green. What is already built is in `COMPLETED.md`.

## M3: Syntax highlighting

- More languages.
- A theme file (TOML), once there is a config file.
- Injections the grammars don't ship rules for (SQL in strings).

## M4: IDE shell

- Double-Shift for Search Everywhere (needs the kitty keyboard protocol).
- A Symbols tab in Search Everywhere (with LSP in M8).
- Markdown preview: images (kitty / iTerm2 graphics).
- Markdown preview: Mermaid diagrams (` ```mermaid ` blocks) drawn as text, behind a `mermaid`
  feature; a block that can't be drawn stays a code block. Candidates (new dependency: ask
  first): `mermansi` (MIT/Apache, a library, broad; pins `merman` alphas; check whether it gives
  plain text or ANSI), `meraid` (MIT, 6 diagram types, but pulls in clap); not `graphs-tui`
  (AGPL). Or our own renderer: sequence diagrams first, then flowcharts (layered layout).
  → verify: a set of typical diagrams by eye; `make bloat` for the size it adds.
- `<Space>uf`: toggle auto format, as LazyVim (`<Space>u` the "ui" toggles group, shown in
  the which-key guide). Until M8 brings a formatter it can only turn autoindent (Enter,
  `o` / `O`) on and off; decide first: global or per tab, shown in the status bar, kept
  across restarts (needs a config file). A paste is never autoindented, so this is for typing.
- `.` does not repeat a terminal paste (bracketed paste is not a recorded key).
- → verify: a manual pass in Ghostty and one other terminal.

## M5: Git, part 1

- Ctrl+Enter to commit (needs the kitty keyboard protocol).

## M6: Git, part 2

- Nothing left.

## M7: Git, part 3

- Editing the result by hand in the merge window.
- A three-way view for binary files.

## M8: LSP (`feature = "lsp"`)

- `rpc/` transport (reader/writer threads, request IDs, cancellation).
- Diagnostics first, then go-to-definition, hover, references, completion, rename, format.
- Server config per language in TOML.
- → verify: transport tests on framed byte streams; a fake-server integration test.

## M9: DAP (`feature = "dap"`)

- Reuse `rpc/`. Launch/attach configs in TOML.
- Gutter breakpoints, Debug tool window (Frames, Variables, Watches), step toolbar, inline values.
- → verify: fake-adapter integration test; manual sessions with codelldb and delve.

## LazyVim parity (from the 2026-12-04 comparison)

The basics a LazyVim user reaches for that yked lacks, most used first.

- Macros: `q{reg}` records, `@{reg}` plays, `@@` again (now they only say they are missing).
- Marks: `m{a-z}`, `'a` / `` `a ``, `''` / ``` `` ``` back to the last jump; `'a` in a `:` range.
  Marks and jumps should follow edits above them (now a jump keeps its line number).
- Visual block (`Ctrl+V`), with `I` / `A` / `c` / `$` on every line.
- `gv` (the last selection again), `gi` (Insert where it was left), `gJ`, `R` (Replace mode).
- Insert-mode keys: `Ctrl+W` / `Ctrl+U` (each its own undo step, as in Neovim), `Ctrl+R {reg}`,
  `Ctrl+O {command}`.
- Auto-pairs as LazyVim's mini.pairs: `(` `[` `{` `"` `'` `` ` `` close themselves, typing the
  closer steps over it, `<BS>` between a pair deletes both.
- `Ctrl+A` / `Ctrl+X`: add to / subtract from the number under or after the cursor.
- LazyVim's flash on `s` / `S` (jump by typed chars and labels).
- Persistent undo (LazyVim's `undofile`): undo history kept across restarts, per file.
- Relative line numbers (LazyVim's `relativenumber`), with the cursor line absolute.
- `scrolloff=4`: keep 4 lines above and below the cursor; `sidescrolloff=8`.
- LazyVim's leader keys: `<Space>bd` / `<Space>bo` (close this / other tabs), `<Space>qq`
  (quit all), `<Space>fn` (new file), `<Space>fr` (recent files), `<Space>,` (switch tabs),
  `Alt+J` / `Alt+K` (move lines), `gco` / `gcO` (a comment line below / above).
- mini.ai text objects: `if` / `af` (function), `ic` / `ac` (class), `ia` / `aa` (argument), from
  tree-sitter.
- `:s` leftovers: `:s` / `:&` / `&` repeat the last one, the `c` flag (confirm each), `\u` `\U`
  `\l` `\L` `\e` in the replacement, `~` (the previous replacement); other ranged commands
  (`:d`, `:y`, `:m`, `:t`, `:>`, `:g/pat/cmd`).
- Scrolling keys in a Markdown preview (`Ctrl+D` / `Ctrl+U` there now do nothing).
- Check against LazyVim: `n` / `N` always searching down / up whatever `/` or `?` started it
  (LazyVim maps them so); the cursor's column after `gc` and after undo.

## Security and robustness (from the 2026-12-01 review)

- Ask before a click on a web link opens the browser ("Open https://…?"), as lazygit and
  VS Code do; `gx` / `<CR>` could open without asking.
- Trusted folders: user-started git actions (Commit, Roll Back, Update Project, Smart
  Checkout, Fetch / Push) still run the repository's hooks (`core.hooksPath`), `.gitattributes`
  filters (`filter.*.smudge`) and `core.sshCommand`. Ask once per folder before git runs
  there, or warn when the local config sets any of these.
- The git watcher watches the whole repository recursively and status lists every untracked
  file: narrow it (skip ignored folders such as `target/`), and measure on a big repository.
- The Markdown preview rebuilds a rope of the whole page on each motion key: cache it until
  the page is drawn again.
- Crash recovery: `panic = "abort"` loses unsaved work; keep a swap / recovery file per
  modified buffer and offer it on the next start.

## Working rules

- Tests come with every behavior change; the vim test table is the safety net.
- `#[cfg(feature)]` only at module boundaries.
- Measure size with `make bloat` after M3, M8 and M9.
- When an item is done, remove it from this file and describe it in `COMPLETED.md` under its
  milestone.
