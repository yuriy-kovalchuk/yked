# yked: rules

## Keep `:help` complete

`:help` (also `F1` and `<Space>sk`) is where a new user learns yked, so it must list every key and every `:` command.

**Whenever a key binding or `:` command is added, changed or removed, update `src/help.rs` in the same change.**

- Put the entry in the section a user would look in (moving, changing text, files and tabs, ...), or start a new section.
- Write the keys as the help shows them: Ctrl spelled out (`Ctrl+R`, and `Ctrl+W v` for Ctrl+W then v), `Alt+X` likewise, otherwise vim notation: `<Space>`, `<CR>`, `<Esc>`, `<Tab>`, `<BS>`. Use `{char}`, `{reg}` or `{path}` for what the user types next (`f{char}`, `:e {path}`).
- Describe what it does in plain words, the way you'd explain it to someone who has never used vim.
- If the feature needs an explanation beyond its keys (like the operator + motion grammar), add a line to the section's intro.
- A new `:` command also goes into `ex::NAMES` in `src/vim/ex.rs`.

This is checked by tests, so a forgotten entry fails `make check`:

| Test | Fails when |
|---|---|
| `help::tests::every_key_binding_is_in_the_help` | a key bound in any mode (Normal, Insert, Visual, after an operator, the Project tree, popups, the command line) is missing from the help; it names each one |
| `help::tests::every_command_is_in_the_help_and_every_listed_one_exists` | a name in `ex::NAMES` is missing from the help, or the help lists a `:` command that doesn't exist |
| `ex::tests::every_listed_name_is_a_command` | `ex::NAMES` lists something `:` doesn't understand |
