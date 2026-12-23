# Themes

One file per theme, built into yked: add `themes/<name>.toml`, rebuild (`make build`), and pick
it in the settings (`<Space>us`) or set `theme = <name>` in a settings file. The name is the
file's. `make check` reads every file and names any mistake with its line.

Colours are `"#rrggbb"`; a terminal colour's name (`"black"`) or index (`"8"`) works too.

```toml
# My Theme: https://example.com

[colors]              # the base colours; the rest of the screen is mixed from them
background = "#282a36"
foreground = "#f8f8f2"
accent = "#bd93f9"    # links, the mode badge, selections, buttons
info = "#8be9fd"      # a lane of the git graph
success = "#50fa7b"   # added lines and files, search matches
warning = "#ffb86c"   # yanked text, flash, blame's newest lines
error = "#ff5555"     # errors, removed lines, untracked files
highlight = "#ff79c6" # jump labels, the VISUAL label
muted = "#6272a4"     # hints, inactive tabs
border = "#44475a"

[syntax]              # how code is highlighted
keyword = "#ff79c6"
string = "#f1fa8c"
number = "#bd93f9"
comment = "#6272a4"
doc_comment = "#6272a4" # optional: the comment's colour when left out
function = "#50fa7b"
field = "#8be9fd"
attribute = "#ffb86c"
tag = "#ff79c6"

[overrides]           # optional: any role of `Palette` (src/ui/palettes.rs) set outright
selection = "#44475a"
lanes = ["#bd93f9", "#50fa7b", "#ff79c6", "#8be9fd", "#ffb86c", "#f1fa8c", "#ff5555"]
```

The mode label in the status bar takes `accent` (Normal), `success` (Insert), `highlight`
(Visual), `error` (Replace), `warning` (Command) and `info` (the tree, popups, git windows,
Markdown pages). `make check` fails when two of them look alike: set `mode_visual_background`,
`mode_command_background` ... under `[overrides]`.

`editor_background` and `editor_foreground` (the text and what is under it; `background` is
the bars') can be `"reset"` to keep the terminal's own, say a transparent one, as
`classic.toml` does. `panel_background` is the tree, the tab strip and the status line; give it
another shade than `editor_background`, or a line is drawn between the tree and the text.
`graphite.toml` is the default; `darcula.toml` sets every role under `[overrides]`.
