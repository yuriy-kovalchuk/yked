# Grammars kept in this folder

Tree-sitter grammars that yked compiles itself rather than from a crate, written by
`make grammars` (`tools/grammars/pack.py`) from the repositories and revisions in
`grammars.toml`, at the same paths as in their repository. Packing moves the large tables out of
each `src/parser.c` into `src/tables.zst` and appends a list of where they go; that is the only
change to the upstream files (docs/compressed-grammars.md), and each file keeps its upstream
licence, copied next to it.

## bash, containerfile, css, go, html, javascript, json, make, markdown, python, rust, toml, typescript, yaml

MIT, each folder's `LICENSE`, for the grammar (containerfile's is Camden Cheek's, at the revision
nvim-treesitter pins; the others are the ones the crates yked used before published —
`grammars.toml` says which). Their highlight rules are nvim-treesitter's, unchanged, in
`queries/<language>/`, under the Apache License 2.0: each folder's `queries/nvim-treesitter.LICENSE`
— except make's and yaml's, which are the grammar repository's own.

## The languages added with nvim-treesitter's rules

Each grammar is under its repository's licence, copied into its folder (`LICENSE` and the
like):

- Apache-2.0: elixir, hcl, ini, jinja, just.
- MIT: c, c_sharp, cmake, cpp, dart, diff, editorconfig, git_config, git_rebase, gitattributes, gitcommit, gitignore, gotmpl, graphql, haskell, hyprlang, java, json5, jsonnet, kotlin, lua, nginx, nix, php, properties, proto, r, requirements, ruby, scala, scss, sql, ssh_config, starlark, svelte, vue, xml, zig.

Their highlight and injection rules are nvim-treesitter's, unchanged, in `queries/<language>/`,
under the Apache License 2.0: each folder's `queries/nvim-treesitter.LICENSE`.

## nim

- Grammar: <https://github.com/alaviss/tree-sitter-nim> (the revision nvim-treesitter pins).
  `src/` (`parser.c` modified as above, `tables.zst` taken from it) is under the Mozilla Public
  License 2.0: `nim/LICENSE.txt` and, per file, the REUSE notes (`*.license`, `LICENSES/`).
- Highlight rules: `queries/nim/highlights.scm` from
  <https://github.com/nvim-treesitter/nvim-treesitter>, unchanged; MPL-2.0 and Apache-2.0, as its
  header says: `nim/queries/nvim-treesitter.LICENSE` (Apache-2.0) and `nim/LICENSE.txt`.
