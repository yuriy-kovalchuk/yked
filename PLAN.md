# yked: plan

What is left to build. Each milestone ends with something usable and tests that prove it. Do not
start the next one until `make check` is green. What is already built is in `COMPLETED.md`.

## M3: Syntax highlighting

- More languages.
- SQL highlighted inside strings (injections the grammars don't ship).

## M4: IDE shell

- Markdown preview: images (kitty / iTerm2 graphics), and Mermaid blocks drawn as text behind
  a `mermaid` feature (a new dependency such as `mermansi` or `meraid`: ask first; not the
  AGPL `graphs-tui`), or our own renderer, sequence diagrams first.
- `.` repeating a terminal paste (bracketed paste is not a recorded key).
- → verify: a manual pass in Ghostty and one other terminal.

## M7: Git

- Editing the result by hand in the merge window, and a three-way view for binary files.

## M8: LSP (`feature = "lsp"`)

- `rpc/` transport (reader/writer threads, request IDs, cancellation).
- Diagnostics first, then go-to-definition, hover, references, completion, rename, format;
  then a Symbols tab in Search Everywhere.
- Server config per language in TOML.
- → verify: transport tests on framed byte streams; a fake-server integration test.

## M9: DAP (`feature = "dap"`)

- Reuse `rpc/`. Launch/attach configs in TOML.
- Gutter breakpoints, Debug tool window (Frames, Variables, Watches), step toolbar, inline values.
- → verify: fake-adapter integration test; manual sessions with codelldb and delve.

## Security and robustness

- Ask before a link opens the browser (a click, `gx`, `<CR>` in the preview).
- Trusted folders: git actions still run the repository's hooks, `.gitattributes` filters
  and `core.sshCommand`; ask once per folder, or warn when the local config sets them.
- The git watcher: skip ignored folders (`target/`) instead of watching everything, and
  measure on a big repository.
- The Markdown preview rebuilds its page on every motion key: cache it.
- Crash recovery: keep a recovery file per changed buffer and offer it on the next start.

## Blocked

- On the kitty keyboard protocol: Double-Shift for Search Everywhere, Ctrl+Enter to commit.
- On a config file: a theme file (TOML), and `<Space>uf` (auto-format toggle; until M8 it
  can only switch autoindent, so decide global or per tab, and keep it across restarts).

## Working rules

- Tests come with every behavior change; the vim test table is the safety net.
- `#[cfg(feature)]` only at module boundaries.
- Measure size with `make bloat` after M3, M8 and M9.
- When an item is done, remove it from this file and describe it in `COMPLETED.md` under its
  milestone.
