# yked: plan

What is left to build. Each milestone ends with something usable and tests that prove it. Do not
start the next one until `make check` is green. What is already built is in `COMPLETED.md`.

## M3: Syntax highlighting

- More languages.
- A theme file (TOML), once there is a config file.
- Injections the grammars don't ship rules for (SQL in strings).

## M4: IDE shell

- Resizing splits (keys and mouse).
- Double-Shift for Search Everywhere (needs the kitty keyboard protocol).
- A Symbols tab in Search Everywhere (with LSP in M8).
- Project tree: create, rename and delete files; refreshing it; revealing the current file in it.
- Markdown preview: images (kitty / iTerm2 graphics), clickable links, table column
  alignment, more vim motions on the page (`w b gg G`, `/` search), a double click selecting a
  word, opening the page where the text was.
- → verify: a manual pass in Ghostty and one other terminal.

## M5: Git, part 1

- Commit and Push.
- The commit running in the background (a slow pre-commit hook freezes the screen until it ends).
- Clicking files in the Commit dialog.
- Ctrl+Enter to commit (needs the kitty keyboard protocol).

## M6: Git, part 2

- Line-level ticking in partial commits.
- Rolling back from the Commit dialog.
- `>>` in the diff viewer on the working tree (not only the editor's text).

## M7: Git, part 3

- Editing the result by hand in the merge window.
- A three-way view for binary files.
- A branch filter in the Log.
- Loading more than 10,000 commits in the Log.
- Clicking an annotation to show its commit in the Git panel.
- Colouring annotations by age.

## M8: LSP (`feature = "lsp"`)

- `rpc/` transport (reader/writer threads, request IDs, cancellation).
- Diagnostics first, then go-to-definition, hover, references, completion, rename, format.
- Server config per language in TOML.
- → verify: transport tests on framed byte streams; a fake-server integration test.

## M9: DAP (`feature = "dap"`)

- Reuse `rpc/`. Launch/attach configs in TOML.
- Gutter breakpoints, Debug tool window (Frames, Variables, Watches), step toolbar, inline values.
- → verify: fake-adapter integration test; manual sessions with codelldb and delve.

## Working rules

- Tests come with every behavior change; the vim test table is the safety net.
- `#[cfg(feature)]` only at module boundaries.
- Measure size with `make bloat` after M3, M8 and M9.
- When an item is done, remove it from this file and describe it in `COMPLETED.md` under its
  milestone.
