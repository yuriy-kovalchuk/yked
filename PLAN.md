# yked: plan

What is left to build. Each milestone ends with something usable and tests that prove it. Do not
start the next one until `make check` is green.

## M3: Syntax highlighting

- SQL highlighted inside strings (injections the grammars don't ship).

## M4: IDE shell

- Mermaid (`src/mermaid/`): the types not drawn yet (requirement, block, C4, architecture, use
  case, swimlanes; then Venn, Wardley, ZenUML, event modeling, railroad ...). Math in labels is a
  question of its own (about 1 MB).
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

## Blocked

- On a decision: `<Space>uf` (auto-format toggle; until M8 it can only switch autoindent;
  global or per project, now that settings are kept per project).

## Working rules

- Tests come with every behavior change; the vim test table is the safety net.
- `#[cfg(feature)]` only at module boundaries.
- Measure size with `make bloat` after M3, M8 and M9.
- When an item is done, remove it from this file.
