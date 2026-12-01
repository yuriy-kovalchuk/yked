# Changelog

What changed in yked, newest first, in the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
shape. The release notes are cut from this file: before tagging `vX.Y.Z`, move the `[Unreleased]`
entries under a new `[X.Y.Z] - YYYY-MM-DD` heading and start `[Unreleased]` again, because `cd.yml`
refuses a tag with no section or an empty one rather than publishing notes nobody wrote.

## [Unreleased]

### Added

- **Suspend**: `Ctrl+Z` (or `:suspend` / `:stop`) puts yked in the background of the shell, as in
  Neovim; `fg` brings it back.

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

[Unreleased]: https://github.com/yuriy-kovalchuk/yked/compare/v0.1.0-alpha.1...HEAD
[0.1.0-alpha.1]: https://github.com/yuriy-kovalchuk/yked/releases/tag/v0.1.0-alpha.1
