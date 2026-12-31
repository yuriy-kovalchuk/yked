# yked

[![CI](https://github.com/yuriy-kovalchuk/yked/actions/workflows/ci.yml/badge.svg)](https://github.com/yuriy-kovalchuk/yked/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yuriy-kovalchuk/yked?include_prereleases)](https://github.com/yuriy-kovalchuk/yked/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A terminal code editor with vim keys and an IDE-style UI, in one self-contained binary.

Everything ships inside the binary: the syntax grammars, the themes, the help. There are no
plugins to install, no runtime files and no configuration needed. Copy it anywhere and run it.

## Features

- **Vim editing.** Normal, Insert, Visual (character, line, block) and `:` command modes;
  operators, motions and text objects with counts, registers, macros, marks, folds, `.` repeat
  and jump labels. Behaviour follows [LazyVim](https://www.lazyvim.org).
- **IDE-style UI.** A project tree, editor tabs, split windows, Search Everywhere and
  Find / Replace in Files, with mouse support.
- **Git built in.** Status in the tree and the gutter, a commit dialog, a side-by-side diff
  viewer, branches, a log graph, blame, and a three-pane merge window for conflicts.
- **Syntax highlighting** for 50+ languages with [tree-sitter](https://tree-sitter.github.io),
  and a Markdown preview with images.
- **Themes.** Graphite (the default), Darcula, Dracula, Nord, Solarized, Gruvbox, Catppuccin, Tokyo Night, One Dark and
  Monokai, switchable from the settings panel (`<Space>us`).
- **Discoverable.** `Ctrl+P` opens a command palette with the toggles, git and everything else;
  `F1` lists every key and command, each with an example.

## Supported platforms

| OS | Architecture |
|---|---|
| macOS | arm64 (Apple Silicon) |
| Linux | x86_64, arm64 (static binaries, any distribution) |

Windows and Intel Macs are not supported.

## Install

### A release binary

Download the file for your platform from the
[releases page](https://github.com/yuriy-kovalchuk/yked/releases), make it executable and put it
on your `PATH`:

```sh
chmod +x yked-*
mv yked-* ~/.local/bin/yked
```

Each release's notes show how to check its checksum and its [cosign](https://docs.sigstore.dev)
signature.

### From source

You need:

| Tool | macOS | Linux (Debian/Ubuntu) |
|---|---|---|
| Rust 1.100 or newer, via [rustup](https://rustup.rs) | `curl https://sh.rustup.rs -sSf \| sh` | same |
| A C compiler (the grammars are C) | `xcode-select --install` | `sudo apt install build-essential` |
| `make` and `git` | come with the Xcode tools | `sudo apt install make git` |

Then:

```sh
git clone https://github.com/yuriy-kovalchuk/yked.git
cd yked
make build      # release build into bin/yked
make install    # copies it to ~/.local/bin (make sure that is on your PATH)
```

`make install PREFIX=/usr/local` installs elsewhere; `make uninstall` removes it. For a smaller
binary, build only the languages you need: `FEATURES=lang-rust,lang-go make build` (this
replaces the whole default set, images included).

## Running

```sh
yked                  # the current folder
yked path/to/folder   # a project
yked file.rs          # a file
```

For the best experience:

- a truecolor terminal, and a [Nerd Font](https://www.nerdfonts.com) for the icons;
- `git`, for the Git features;
- for the system clipboard: `pbcopy` on macOS (built in); `wl-copy` (Wayland) or `xclip` (X11)
  on Linux.

## Contributing

Issues and pull requests are welcome. Before you open a pull request:

- run `make check` (formatting, clippy with warnings as errors, and every test);
- add a test for every change in behaviour;
- list any new key or `:` command in the help (`src/help.rs`).

[AGENTS.md](AGENTS.md) is the project guide: how the code is organised, step-by-step recipes
(a key binding, a `:` command, a language, a theme) and the conventions. After changing
dependencies, `make deny` (licences, advisories, sources) and `make scan` (known
vulnerabilities, needs Docker) check them.

## License

[MIT](LICENSE)
