# AGENTS.md: working on yked

Read this whole file before changing anything. Follow the steps in order. When a step says
"run", run it and read the output before going on.

## 1. What yked is

yked is a terminal code editor written in Rust, shipped as one binary.

- **Vim keys.** Normal, Insert, Visual, Visual Line and Command (`:`) modes. Behaviour is copied
  from **LazyVim** (Neovim with the LazyVim config). Where LazyVim and plain Neovim differ,
  LazyVim wins.
- **IDE-style UI.** Project tree on the left, editor tabs on top, split windows, Search
  Everywhere, Find/Replace in Files, flat panels told apart by shade, Nerd Font icons.
- **Syntax highlighting** with tree-sitter. Every language is a Cargo feature (`lang-*`).
- **Targets:** macOS arm64, Linux x86_64 and arm64. No Windows, no x86_64 macOS.
- Git through the installed `git`. Planned (see `PLAN.md`): LSP, DAP.

Other documents:

| File | What it holds |
|---|---|
| `README.md` | For people finding the project: what yked is, its main features, platforms, install (a release or from source), contributing. Keep it to that. |
| `PLAN.md` | What is left: open items per milestone. Remove an item when you finish it; a finished feature needs no other record (`CHANGELOG.md` and `git log` are it). |
| `CHANGELOG.md` | What each release changed; its section is the release's notes. |
| `AGENTS.md` | This file. |
| `tutorial/` | A page that lists every key from `:help` with a box to tick once tried (`make tutorial`). Its list, `keys.js`, is made from `src/help.rs`. |

## 2. Hard rules (never break these)

1. **Never commit or push** unless the user asks you to in this conversation. Leave changes in
   the working tree and tell the user what changed.
2. **Commit format** (only when asked): `type: short description`, max 72 chars, no scope.
   Types: `feat fix refactor test docs build ci chore perf style`. Body: bullet points.
3. **Every behaviour change needs a test.** Bug fix: first write a test that fails, then fix.
   Never delete, skip or weaken a test to make it pass.
4. **Every key binding and every `:` command must be in `:help`** (`src/help.rs`). Tests fail
   if you forget. See section 4.
5. **`make check` must pass** before you say you are done. It runs `cargo fmt --check`,
   `cargo clippy -D warnings` and all tests.
6. **Minimal changes.** Only touch what the task needs. Do not reformat or "improve" other
   code. Do not add options nobody asked for. Remove code your change made unused.
7. **No new dependencies** unless the user agrees; a new one must pass `make deny`. Exception: a grammar added to
   `grammars/grammars.toml` when adding a language (section 6.4).
8. **Keep the code well structured** (section 5.4): one job per file, per type and per
   function. When a change would break that, restructure first, as its own step that changes no
   behaviour, then make the change.
9. **Never touch the user's real clipboard, files or Neovim data** in experiments. Tests use
   `FakeClipboard` and temp folders (`std::env::temp_dir()`), and delete those folders at the end.

## 3. Commands

If `cargo` is not found, run `source ~/.cargo/env` first.

| Command | Use it to |
|---|---|
| `make check` | Lint + all tests. **Run before saying "done".** |
| `cargo fmt` | Fix formatting (then run `make check` again). |
| `cargo test NAME` | Run tests whose name contains `NAME`. |
| `make check-features` | Build each `lang-*` feature alone. Run after touching languages or `#[cfg(feature)]`. |
| `make scan` | Check `Cargo.lock` for known vulnerabilities with trivy (in Docker, pinned). Run after changing dependencies. |
| `make deny` | cargo-deny with `deny.toml`: advisories, licences (permissive only; a reviewed exception per crate otherwise), bans, crates.io only. Run after changing dependencies; CI runs it weekly and on each change to them. |
| `make build` | Release build into `bin/yked`. |
| `make run ARGS=path` | Build and open yked on `path`. |
| `make tutorial` | Open the key tutorial in the browser (`tutorial/`); ticks are kept in `progress.json` there (not in git). |
| `make tutorial-keys` | Write `tutorial/keys.js` again from `src/help.rs` (after any help change). |
| `make grammars` | Pack the grammars in `grammars/grammars.toml` into `grammars/` (`GRAMMAR=nim` for one). Only after changing the lock file; needs network, zstd 1.6.0 exactly (`pack.py` refuses another: CI checks that packing again changes nothing) and a C compiler writing ELF. |
| `make grammars-outdated` | Show which grammars have newer versions: nvim-treesitter's current pins and each repository's newest commit. Only reports. |
| `make grammars-bump` | Move the grammars (`GRAMMAR=go` for one) to nvim-treesitter's pins in `grammars/grammars.toml`; then `make grammars` and `make check` (section 6.8). |
| `FEATURES=lang-rust,lang-go make build` | Build with only some languages. |

### Releasing

CI (`.github/workflows/ci.yml`) runs `make check` and `make check-features`, checks that
`grammars/` is what `grammars/grammars.toml` packs to, and builds and starts the three binaries
(each on its own platform) on every push to `main` and every PR. A `vX.Y.Z` tag (`v0.1.0-alpha.1` for a
pre-release) runs `cd.yml`: the same checks, then a GitHub Release whose binaries are signed
(cosign) and carry build provenance. Before tagging, move
`CHANGELOG.md`'s `[Unreleased]` entries under `## [X.Y.Z] - YYYY-MM-DD`: that section opens the
release notes (CD adds the downloads, install and verify steps, and a link to everything since
the last tag), and a tag without one fails. Only tag or push when the user asks.

## 4. Keep `:help` up to date (most important rule)

`:help` (also `F1`, `<Space>sk`) lists every key and `:` command. It lives in
`src/help.rs` as the `SECTIONS` table. Each section has a `title`, `intro` lines and `entries`.

**Every time you add, change or remove a key binding or a `:` command, do all of this in the
same change:**

1. Open `src/help.rs`. Find the section a user would look in (titles: "Start here", "Moving
   the cursor (motions)", "Changing text", "Files and tabs", "Split windows", "Project tool
   window", "Commands (type : first)", ...). If none fits, add a new `Section`; its `modes`
   lists the modes its keys work in (they show as badges after its title). A feature that needs
   more than its keys explained (the operator + motion grammar, say) gets a line in the
   section's `intro`.
2. Add or edit an `entry(&["keys", "other keys"], "what it does")`:
   - Write Ctrl keys spelled out: `Ctrl+R`; a key after one gets a space: `Ctrl+W v`
     (`Key::sequence_notation` writes them so). Alt likewise: `Alt+X`. Other keys in vim
     notation: `<Space>`, `<CR>` (Enter), `<Esc>`, `<Tab>`, `<BS>`, `<F1>`. Leader keys start
     with `<Space>`. (Tests still type keys as `<C-r>`: section 7.)
   - For a typed argument use `{char}`, `{reg}`, `{path}` or `{command}`: `f{char}`,
     `:e {path}<CR>`, `Ctrl+O {command}`.
   - In "Commands (type : first)" write commands without `<CR>`: `:close`. Elsewhere add it:
     `:close<CR>`.
   - Describe the effect in plain words for someone who never used vim. Keep it short: a
     description longer than its column wraps onto more lines.
   - **Every entry needs an example** (the help shows the selected key's;
     `help::tests::every_entry_has_an_example` fails without one). `why` is one short line:
     when you would reach for the key.
     - Keys that change text or move the cursor: `.text(why, before, keys, after)`.
       `before` and `after` mark the cursor with `|`; `keys` are in test notation (section 7:
       `<Esc>`, `<C-r>`, `<lt>` for `<`). `every_example_does_what_it_shows` types them and
       prints what they really give; check that against Neovim before changing the example.
     - Everything else (popups, git, windows, the tree, the mouse): `.steps(why, steps)`,
       one or two short sentences.
3. **New `:` command:** also add its usual short name to `ex::NAMES` in `src/vim/ex.rs`, and
   increase the array length in its type (`[&str; N]`).
4. If you changed what a key does, update its old description too. Search for the key:
   `grep -n '"Ctrl+W v"' src/help.rs`.
5. **Update the tutorial:** run `make tutorial-keys`. It writes `tutorial/keys.js` again from
   `src/help.rs`, so the tutorial (`tutorial/index.html`, opened with `make tutorial`) asks the
   user to try the new key too. Commit `keys.js` with the change; never edit it by hand.
6. Run `cargo test help`. These tests must pass:
   - `help::tests::every_key_binding_is_in_the_help`: prints every bound key that is missing,
     as `Mode: keys`: missing from every section whose `modes` has that mode. Add it there, or
     add the mode to the section it is in when the key does the same in that mode.
   - `help::tests::every_command_is_in_the_help_and_every_listed_one_exists`: a name in
     `ex::NAMES` is missing from the help, or the help names a command that does not exist.
   - `ex::tests::every_listed_name_is_a_command`.
   - `ui::help::tests::the_tutorial_lists_every_help_entry`: `tutorial/keys.js` no longer
     matches the help. Run `make tutorial-keys`.

## 5. How the code is organised

### 5.1 How a key press flows

```
terminal event (src/app.rs)
  -> Key                          src/input/key.rs
  -> Dispatcher                   src/input/mod.rs   counts, registers, operator + motion, f{char}
  -> Keymap lookup by Mode        src/input/keymap.rs, bindings in src/vim/bindings.rs
  -> Action(s)                    src/action.rs
  -> Session::handle_key          src/session.rs     hands it to what has focus (src/session/)
  -> Editor::apply                src/editor.rs      changes text, cursor, mode, tabs, windows
  -> ui::render                   src/ui/mod.rs      draws the Editor, never changes it
```

Rule: **the session handles actions about the project tree, popups and focus; everything
else goes to `Editor::apply`.** `Editor::apply` has one arm that ignores session-only actions;
a new session-only action goes in that arm.

### 5.2 Files

Every source file says what it holds in its `//!` header — read that first. This table lists
where **new** code goes, and what a file's own header cannot say (what draws it, what else
follows it).

| Path | What it does |
|---|---|
| `src/vim/bindings.rs` | **All default key bindings.** One `bind_*` function per area. |
| `src/vim/motion/`, `text_object/` (`argument.rs`: `ia` / `aa`; `if` / `ic` come from `SyntaxObject` in `src/syntax/mod.rs`), `operator.rs`, `search.rs`, `register.rs`, `indent.rs`, `comment.rs`, `number.rs`, `format.rs` | Vim logic (`comment.rs`: `gc`'s toggle; `number.rs`: `Ctrl+A`; `format.rs`: `=` and `gq`). |
| `src/session.rs`, `src/session/` | The session: `session.rs` holds its state, the key flow and the background tick; each topic's methods are in a file of their own (`mouse.rs`, `macros.rs`, `popups.rs`, `tree.rs`, `git_panel.rs`, `branches.rs` ...). |
| `src/editor/windows.rs` | Tabs, split windows, opening/closing files, quitting — and the only way to switch tab or window (section 5.3). |
| `src/editor/preview.rs` | A Markdown tab's preview (`View.preview`): its cursor, selection and copying; drawn by `src/ui/page.rs` with pages from `src/ui/markdown.rs`. |
| `src/editor/edit.rs`, `operate.rs`, `viewport.rs` | Editing, operators, scrolling (`Ctrl+D`, `zz`). |
| `src/editor/command.rs`, `jumps.rs` | `:` ranges, `:42` and `:s`; the jump list (`Ctrl+O` / `Ctrl+I`, one per window). |
| `src/editor/marks.rs`, `block.rs` | Marks (`m`, `'`, following edits); Visual block mode (`Ctrl+V`). |
| `src/editor/folds.rs` | Folds (`za`, `zc`, `zM` ...): `Folds` (a view's closed folds) maps lines to screen rows; scrolling, `j` / `k`, drawing and clicks go through `row_of` / `line_at_row`. |
| `src/editor/pairs.rs`, `jump_labels.rs` | Auto-pairs (mini.pairs); `s` / `S` jump labels (flash): while they show, the session sends every key to them. |
| `src/recent.rs` | Recent files (`<Space>fr`) and `yked_home()` (`$YKED_HOME` or `~/.yked`), where yked keeps things between runs. |
| `src/syntax/language.rs` | The language list (section 6.4). |
| `grammars/`, `tools/grammars/` | Grammars yked compiles itself, their tables compressed (`docs/compressed-grammars.md`); `build.rs` compiles them, `src/syntax/grammars.rs` unpacks them. Never edit them by hand: change `grammars/grammars.toml` and run `make grammars`. |
| `src/project.rs` | Project tree model; `FileFilter`, what the tree and searches leave out (`H` / `I`). |
| `src/change_tree.rs`, `src/diff_pane.rs` | What the Commit dialog and the Git panel share: changed files as a tree of folders, and a file's diff in one column with a cursor on its changes; drawn by the files of the same name in `src/ui/`. |
| `src/commit.rs` | Commit dialog model (its three panes, ticks, line counts, message, Amend, commit); drawn as a popup by `src/ui/commit.rs`. Its message box (`src/message_box.rs`) is a small `Editor` with its own `Dispatcher`, borrowing the main editor's registers for each key. |
| `src/branches.rs` | Git Branches popup model (list, a branch's actions, name prompt, confirmations); hands a `Request` to the session, which runs it with `src/git/branch.rs`; drawn by `src/ui/branches.rs`. |
| `src/conflicts.rs`, `src/merge_view.rs` | Conflicts dialog and three-pane merge window models (with `src/git/merge.rs`: regions, versions, accept, resolve, continue / abort); drawn by `src/ui/conflicts.rs` and `src/ui/merge.rs`. |
| `src/git_panel.rs` | Git panel model (Branches / Log / Files / Diff panes and where they go, filter, the selected commit's details, its line counts and diff read on another thread; `reload` keeps the selection), with `src/git/log.rs` (log, a commit's files and texts) and `src/git/graph.rs` (lane graph); drawn by `src/ui/git.rs`. Open over the editor while it or what it opened (diff, Commit dialog, popup) has focus. |
| `src/diff_view.rs` | Side-by-side diff viewer model (rows, folds, scrolling, going from change to change); drawn by `src/ui/diff.rs`, which also holds `code_line` (code in syntax colours over a background) and the diff colours. |
| `src/git/` | Git through the installed `git` command: `run` (how every command is built, and why), `GitWatch` (file watcher + worker thread), one file per operation. Tests use `testing::git_repository` and `testing::git_repository_with_remote` (a bare remote and a second clone). |
| `src/graphics/` | Showing images in the terminal (the Markdown preview's pictures, kitty graphics protocol): `payload` (an image file's size and base64, cached), `protocol` (the escape sequences — the only place they are written), and the diff-based sync; the preview's image slots come from `src/ui/markdown.rs`. |
| `src/mermaid/` | Mermaid diagrams as SVG, pure: text in, a picture out (`draw` is its only way in). One `Diagram` per type, picked in `read` by the text's first word; a new type is a folder with its parser and its drawer, and a line there. What is boxes joined by lines (flowchart, class, state, ER, use case, requirement, C4, swimlanes, JSON) is a `chart::Chart` of its own `Figure`s, put together with `chart::Builder`; `chart/` arranges and draws it, over `layered/`, or in rows and columns with `chart/grid/`. `chart/embedded.rs` is a diagram in a box of another. A box's shape is a row of `SHAPES`. Charts share `legend.rs`, `palette.rs` (colours told apart) and `nesting.rs` (trees by indentation). `src/ui/diagram.rs` puts one on a page in the theme's colours; `graphics::Picture` is a file or such a drawing. |
| `src/search.rs`, `find_in_files.rs`, `popup.rs` | Search Everywhere, Find/Replace in Files, and the popup a query is typed in. |
| `src/blame_card.rs` | The card about one line (`<Space>ghb`), filled from `src/git/blame.rs`, which the session reads in the background (`BlameRead`); drawn by `src/ui/blame.rs`, with the blame column. |
| `src/prompt_history.rs`, `command_picker.rs` | The `:` line's and the search prompt's history (`<Up>` / `<Down>`), and `<Space>sc`'s list of earlier commands (drawn by `src/ui/command_picker.rs`); `name_picker.rs` is a list to pick from by name (drawn by `src/ui/name_picker.rs`), which `theme_picker.rs` (the settings panel's theme row) and `language_picker.rs` (the palette's Change language) fill. |
| `src/palette.rs` | The command palette (`Ctrl+P`): `ENTRIES`, what it lists (add a new action worth finding by name there); the session runs them; drawn by `src/ui/palette.rs`. |
| `src/file_dialog.rs` | The Project tree's New / Rename / Delete dialogs (a `Popup`) and carrying them out on disk; drawn by `src/ui/file_dialog.rs`. |
| `src/settings.rs`, `settings_panel.rs` | The settings (`<Space>us` / `:settings`): the view toggles and the theme, kept in the project's `.yked/settings` under a global `~/.yked/settings`, and the panel's list and selection; drawn by `src/ui/settings.rs`. |
| `src/which_key.rs` | The leader's guide (which-key): short names for leader keys and groups (`LABELS`, `GROUPS`; name a new leader key there), the keys that can follow; drawn by `src/ui/which_key.rs`. |
| `src/ui/` | Drawing: `mod.rs` (what goes where on the screen), `window.rs` (a window: gutter, text, scrollbar), `text_line.rs` (one line of text in its colours), `page.rs` (a Markdown preview), `status.rs` (the bottom rows), `popup_frame.rs` (what popups share), `screen_layout.rs` (`ScreenLayout`, for the mouse), one file per popup, `theme.rs` (the active theme and the styles drawn from it), `palettes.rs` (the roles a theme sets, read from `themes/`), `icons.rs`, `markdown.rs` (the Markdown preview's page, cached per text and width), `start.rs` (the keys an empty window shows; update `HINTS` and its test if those keys change). |
| `src/testing.rs` | Test helpers (section 7). |

### 5.3 Editor state you must know

- **Checked-out document.** The focused tab's document and view live in `Editor.doc` and
  `Editor.view`. All other documents are in `Editor.docs`, other views in `Editor.windows`.
  Code in `editor.rs`, `edit.rs` and `operate.rs` only uses `self.doc` / `self.view`.
  To switch tabs or windows, only use the functions in `windows.rs` (`activate`,
  `switch_tab`, `focus_window_id`, ...); they keep this consistent. Never swap `doc` by hand.
- **Modes:** `Mode::Normal, Insert, Replace, Command, Visual, VisualLine, VisualBlock`. Eleven more are keymap layers
  only: `OperatorPending` (keys after `d`, `c`, `y`), `ProjectTree`, `Popup`, `CommitFiles`, `CommitDiff`, `CommitMessage`, `DiffView`, `MergeView`, `GitPanel`, `GitFilter`, `MarkdownPreview` (Normal mode on a tab showing its Markdown preview).
- **Clipboard:** the unnamed register is the system clipboard (LazyVim's `unnamedplus`).

### 5.4 Structure: what every change keeps

- **One job per file.** Its `//!` line says the job in one sentence. If that sentence needs an
  "and" between unrelated things, or the code (without tests) grows past about 800 lines, split
  it by topic. Tables (`help.rs`, `vim/bindings.rs`, `syntax/language.rs`) may be longer.
- **One job per function.** Past about 80 lines, or when comments start naming its steps, give
  the steps names of their own. A `match` that only hands each case on may be longer.
- **State that changes together is a type**, with the methods that change it: `Repeat`, `Macros`,
  `Mouse`. Do not add a loose field to `Session` or `Editor` for a topic that has a type, or
  that needs two fields or more.
- **States that exclude each other are an `enum`**, not several flags or `Option`s (`Drag`).
- **Big types are split by topic, not by size**: a child module with its own `impl Session`
  (`src/session/blame.rs`). What only that file uses stays private; what its siblings use is
  `pub(super)`.
- **Dependencies point down**: `ui` -> `session` -> popup and panel models -> `editor` ->
  `vim`, `syntax`, `git` -> `text`. Lower code never names `ui` or `session`; what both need
  lives in the lower one. (`ui::theme` and `ui::palettes` hold colours and are the exception.)
- **Models do not draw, drawing does not decide**: a popup's model is in `src/`, its drawing in
  the file of the same name in `src/ui/`.
- **Engines are pure**: text in, a value out, with no session, screen or disk, so tests can
  call them directly (`src/git/graph.rs`, `src/vim/motion/`).
- **Write it twice before sharing it**: no trait, generic or parameter for a single user.
- **Restructuring changes no behaviour** and no test: move first, run `make check`, and only
  then change what the code does. Tests too long to sit in their file go in `tests.rs` beside it.

## 6. Recipes

Do the steps in order. After the last step, run `make check`.

### 6.1 Bind a key to something that already exists

1. Find the `Action` in `src/action.rs` (or a `Motion` / `TextObject` in `src/vim/`).
2. **Check that the key is free in that mode:** `grep -n "ctrl('x')" src/vim/bindings.rs`
   (use your key). Binding the same keys again silently replaces the old binding.
3. In `src/vim/bindings.rs`, add it in the right `bind_*` function:
   ```rust
   keymap.bind(Mode::Normal, &[Key::ctrl('x')], actions([Action::Something]));
   keymap.bind(Mode::Normal, &chars("gx"), actions([Action::Something]));
   keymap.bind(Mode::Normal, &[Key::char(LEADER), Key::char('x')], actions([Action::Something]));
   ```
   `Key::char('a')`, `Key::ctrl('a')`, `Key::plain(KeyCode::Enter)`.
   Use `Binding::Repeat(action)` instead of `actions([...])` if a count should repeat it (`3L`).
4. Add a test (section 7) that types the key and checks the result.
5. Add it to `:help` (section 4).

### 6.2 Add a new action (new behaviour on a key)

1. Add a variant to `Action` in `src/action.rs` with a `///` comment naming its keys.
2. Implement it:
   - Editor behaviour (text, cursor, tabs, windows): add an arm in `Editor::apply`
     (`src/editor.rs`) that calls a method. Put the method in the file that matches its topic
     (`edit.rs`, `operate.rs`, `windows.rs`, ...).
   - Tree, popup or focus behaviour: add an arm in `Session::perform` (`src/session.rs`) that
     calls a method in the `src/session/` file of its topic,
     and add the variant to the "session owns these" arm in `Editor::apply`.
3. Bind it (section 6.1, steps 2 and 3).
4. Tests: editor behaviour in the `tests` module of the file you changed; session behaviour in
   `src/session/tests.rs`.
5. `:help` (section 4). Remove it from `PLAN.md` if it is listed there.

### 6.3 Add a `:` command

1. `src/vim/ex.rs`: add an `ExCommand` variant with a `///` comment.
2. In `parse`, add its spellings: `"clo" | "close" => ExCommand::Close,`. If it takes an
   argument, `return Ok(...)` early like `"e" | "edit"` does; otherwise trailing text is an error.
3. Add its short name to `NAMES` and increase the array length.
4. Add a parse test in `ex.rs` tests.
5. Carry it out in `Editor::run` (`src/editor.rs`). If the session must handle it (it opens a
   popup, like `:help`), catch it in `Session::handle_key` the way `ExCommand::Help` is caught,
   and leave an empty arm with a comment in `Editor::run`.
6. Test the behaviour: `editor_after(Buffer::from_text("a"), ":close<CR>")`.
7. `:help` (section 4): an entry in "Commands (type : first)".

### 6.4 Add syntax highlighting for a language

Example: adding Lua. Replace `lua` / `Lua` with your language. Grammars are not crates: they
are packed into `grammars/` with their tables compressed (`docs/compressed-grammars.md`), so a
language costs a tenth of what its crate would. yked stays one binary: never load a grammar at
runtime.

1. Find the grammar nvim-treesitter uses (LazyVim's): its entry in
   `lua/nvim-treesitter/parsers.lua` gives `url`, `revision` and `location`. If it says
   `generate = true` (the repository has no generated `parser.c`), stop and ask the user. Its queries
   are in nvim-treesitter's `runtime/queries/lua/`.
2. `grammars/grammars.toml`: add an entry (the file's header explains the fields), with
   `sha256 = ""`:
   ```toml
   [lua]
   url = "https://github.com/tree-sitter-grammars/tree-sitter-lua"
   revision = "<from parsers.lua>"
   sha256 = ""
   license = "MIT"
   parsers = ["."]
   queries = ["nvim-treesitter:runtime/queries/lua/highlights.scm"]
   ```
   Run `make grammars GRAMMAR=lua`; it refuses and prints the archive's sha256: put it in, and
   run it again. It writes `grammars/lua/`. If it refuses for another reason, stop and ask.
   Add the grammar's licence to `grammars/LICENSES.md`.
3. `Cargo.toml`, `[features]`: `lang-lua = ["dep:ruzstd"]`, and `"lang-lua"` in `default`.
4. `build.rs`: `("lua", "lua/src")` in `GRAMMARS` (the folder holding `parser.c`), and increase
   the array length. `src/syntax/grammars.rs`: a line like the others; the names come from
   `grammars/lua/src/parser.c` (`tree_sitter_lua`, `yked_tables_lua`):
   ```rust
   grammar!("lang-lua", lua, "lua/src", tree_sitter_lua, yked_tables_lua, yked_tables_lua_count);
   ```
   Add the feature to the `any(...)` before `mod grammars;` in `src/syntax/mod.rs`.
5. `src/syntax/language.rs`, in `all()`, add (put it at the end):
   ```rust
   #[cfg(feature = "lang-lua")]
   Language {
       name: "Lua",
       aliases: &[],
       extensions: &["lua"],
       names: &[],
       grammar: super::grammars::lua,
       highlights: &[include_str!("../../grammars/lua/queries/highlights.scm")],
       injections: "",
       later_rules_win: true,
       comment: "-- %s",
   },
   ```
   - `aliases`: other names used after a Markdown code fence (```` ```sh ````).
   - `names`: whole file names (`Makefile`), lowercase.
   - `injections`: an injections query file, or `""`.
   - `comment`: how `gc` comments a line, as Neovim's `commentstring` for the language
     (`-- %s`, `<!-- %s -->`); `""` if it has no comments.
   - `later_rules_win`: `true` for nvim-treesitter's queries (the last matching rule wins;
     yked translates their `#lua-match?` and Vim `\c` regexes and checks `#has-ancestor?` /
     `#has-parent?`, see `src/syntax/mod.rs`);
     `false` for a grammar's own queries written for tree-sitter's highlighter. If
     highlighting looks wrong (e.g. everything is one colour), try flipping it.
6. Highlight names: `src/ui/theme.rs` `STYLES` maps names (`keyword`, `string`, `function`,
   `property`, ...) to colours; the longest prefix wins. Only add a new name there if the
   language uses a name that is not covered and the user wants it coloured. Increase the array
   length if you do.
7. Icon: `src/ui/icons.rs`, add `("lua", Icon("\u{e620}", Color::Rgb(0x51, 0xa0, 0xcf)))` to
   `BY_EXTENSION` (Nerd Font glyph code, colour of the language logo) and increase the array
   length.
8. Test in `src/syntax/mod.rs` tests, like `nim_keywords_strings_and_comments`:
   ```rust
   #[test]
   #[cfg(feature = "lang-lua")]
   fn lua_keywords_and_strings() {
       let (buffer, syntax) = highlighted("x.lua", "local s = \"hi\"");
       let spans = syntax.highlights(&buffer, 0..1);
       assert_eq!(name_at(&spans, 0, 0), Some("keyword"));
       assert_eq!(name_at(&spans, 0, 10), Some("string"));
   }
   ```
   `name_at(&spans, line, col)` gives the highlight name at a char (0-based). If you are not
   sure what name a rule gives, print `spans` once with `dbg!` and then write the assertion.
   `every_language_parses_and_its_rules_compile` already checks that the queries compile.
9. Run `make check` and `make check-features` (must build with only `lang-lua` too).

### 6.5 Add a file icon only

`src/ui/icons.rs`: exact file names go in `BY_NAME`, extensions (lowercase) in
`BY_EXTENSION`. Increase the array length. Glyphs are Nerd Font code points.

### 6.6 Add a motion, text object or operator

- Motion: a variant in `Motion` (`src/vim/motion/mod.rs`), its logic in the matching file
  there, a binding in `bind_motions` (it then works alone, after operators and in Visual mode).
- Text object: `src/vim/text_object/`, bound in `bind_operator_pending` and Visual mode.
- Test with `assert_normal` (section 7). Compare with LazyVim behaviour, including the cursor
  position after the command, and counts (`3w`, `d2w`).

### 6.7 UI changes

- Drawing code only reads state. The exceptions: `View.viewport` and `center_cursor`
  are `Cell`s that drawing updates to keep the cursor visible, and `Editor.windows_area`
  records where the windows were drawn, so `Ctrl+W +` resizes by screen cells.
- Colours: Graphite (`themes/graphite.toml`) by default. The styles every popup shares (background, border, hints, titles)
  and the theme's roles are in `src/ui/theme.rs` and `src/ui/palettes.rs`; a file's own colours
  are small functions of `theme::active()`. Draw a popup's
  box with `popup_frame` and place it with `popup_area` (`src/ui/popup_frame.rs`); a typed field
  with `render_field`, the keys along the bottom with `render_clickable_keys` (`src/ui/search.rs`).
- A popup's typed query: implement `popup::QueryInput` (`edit_query`) and get typing,
  `<BS>`, `Ctrl+W` and `Ctrl+U` from it.
- Counts in text: `text::counted(3, "file")` gives `3 files`; moving in a list:
  `text::moved_within`.
- Mouse: `ScreenLayout` records where things were drawn; `target_at` turns a click into a
  `MouseTarget`. If you draw something clickable, record it there.
- Test drawing with ratatui's `TestBackend`: see `screen()` and `layout_of()` in
  `src/ui/tests.rs`.

### 6.8 Check grammars for updates and bump them

Grammars are not crates, so nothing warns when one moves on: check now and then, and before a
release. yked follows nvim-treesitter's pins (what LazyVim uses).

1. **Check:** `make grammars-outdated`. One row per grammar: `pinned` (the lock file),
   `nvim-treesitter` (what it pins today), `newest` (the repository's newest commit); `=` means
   the pinned one. It changes nothing.
2. **Bump:** `make grammars-bump` (all) or `make grammars-bump GRAMMAR=go` (one). It rewrites
   each moved entry of `grammars/grammars.toml` (revision, sha256; the repository too when
   nvim-treesitter moved the grammar) and prints where each went and why:
   - nvim-treesitter pins it: to that pin;
   - nvim-treesitter uses another grammar for the language or does not have it: to the newest
     commit;
   - nvim-treesitter's rules (`[query-sources.nvim-treesitter]`): to its newest commit.
3. **Pack:** `make grammars`. If it refuses one, read why; never edit `grammars/` by hand.
4. **Test:** `make check`.
   - A rule naming a node the grammar no longer has fails
     `every_language_parses_and_its_rules_compile`.
   - A highlighting test that fails means the colours changed: check the new ones against
     LazyVim before changing the test, and tell the user.
   - A repository that rewrote its own rules in nvim-treesitter's style (`@spell`,
     `@keyword.function`) needs `later_rules_win: true` in `src/syntax/language.rs`.
5. **Look:** open a file of each bumped language (`make run ARGS=file`).
6. **Record:** a line in `CHANGELOG.md` (`### Changed`) naming the bumped languages, and the
   licences in `grammars/LICENSES.md` if a repository changed.

### 6.9 Add a theme

1. Copy a theme in `themes/` (`dracula.toml`) to `themes/<name>.toml`; the name is the file's.
   `themes/README.md` says what each key colours. Take the colours from the theme's own
   Neovim colourscheme (what LazyVim shows).
2. `make check`: `palettes::tests::every_theme_file_reads` names a mistake with its line.
3. Look: `make run`, `<Space>us`, pick it.
4. A line in `CHANGELOG.md`.

## 7. Writing tests

Test helpers are in `src/testing.rs`. Keys are written in vim notation:
`<Esc> <CR> <BS> <Del> <Tab> <lt> <F1> <C-x> <M-x>`. **A space is a literal `' '`**
(there is no `<Space>` in tests): `" e"` is `<Space>e`.

```rust
// text with | as the cursor, keys, expected text and cursor; must end in Normal mode
assert_normal(&[("a|bc", "x", "a|c"), ("|ab cd", "dw", "|cd")]);

// any mode: returns (marked text, mode)
assert_eq!(type_keys("|ab", "ix"), ("x|ab".to_string(), Mode::Insert));

// full editor state after keys
let editor = editor_after(Buffer::from_text("a\nb"), "<C-w>vjx");
assert_eq!(editor.layout().windows().len(), 2);
```

- Session tests (tree, popups, focus, mouse) are in `src/session/tests.rs`: `on_folder(name, keys)`
  creates a temp project, `on_repository(dir, buffer)` a session on a git repository;
  `session.press("keys")` types keys; `after_mouse(text, events)` replays mouse events.
- Files on disk: `testing::TempDir::new("name")` makes an empty folder under the temp folder
  and deletes it when dropped, even when the test fails (keep it in a named variable, `_dir`
  if unused: `_` drops it at once). Its path is already canonical, as yked keeps paths (on
  macOS the temp folder is a symlink). `git_repository` and `git_repository_with_remote`
  return one.
- A drawn screen as text: `testing::screen_row(buffer, y)` and `screen_rows(buffer)`.
- Name tests after the behaviour: `closing_a_tab_activates_its_neighbour`.

## 8. Before you say "done"

1. `make check` passes (if formatting fails, run `cargo fmt`, then `make check` again).
2. If you touched languages or features: `make check-features` passes.
3. New/changed keys and `:` commands are in `src/help.rs`; new commands in `ex::NAMES`;
   `make tutorial-keys` run, so `tutorial/keys.js` lists them.
4. `PLAN.md`: the item removed if the feature was finished.
5. Read your own diff (`git diff`): no debug prints, no unused code, no unrelated changes.
6. Tell the user: what changed, which keys/commands, what you tested, anything skipped or
   uncertain. **Do not commit** unless they asked.
