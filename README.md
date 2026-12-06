# yked

A terminal code editor: vim keys (LazyVim style), an IDE-style UI, one binary.

## Supported platforms

| OS | Architecture |
|---|---|
| macOS | arm64 (Apple Silicon) |
| Linux | x86_64, arm64 |

Windows and Intel Macs are not supported.

## Prerequisites

To build:

| Tool | macOS | Linux (Debian/Ubuntu) |
|---|---|---|
| Rust stable ≥ 1.85, via `rustup` | `curl https://sh.rustup.rs -sSf \| sh` | same |
| C compiler (the syntax grammars are C) | `xcode-select --install` | `sudo apt install build-essential` |
| `make` | comes with the Xcode tools | comes with `build-essential` |
| `git` | comes with the Xcode tools | `sudo apt install git` |

Then: `rustup default stable && rustup component add clippy rustfmt`.

To run:

- A truecolor terminal; a [Nerd Font](https://www.nerdfonts.com) for the icons (optional).
- `git`, for the Git features.
- For the clipboard: `pbcopy` on macOS (built in); `wl-copy` (Wayland) or `xclip` (X11) on Linux.

## Build and install

```sh
make build      # release build into bin/yked
make install    # copies it to ~/.local/bin (make sure that is on your PATH)
make uninstall  # removes it again
```

Install somewhere else with `make install PREFIX=/usr/local`. Build with only some languages
with `FEATURES=lang-rust,lang-go make build`; that replaces the whole default set, so a build
leaves out whatever it does not name, images included.

Then run `yked` (or `yked path/to/folder`) and press `F1` for every key and command.

## Licence

MIT, see `LICENSE`.
