//! The themes: every colour yked draws with, as one set of roles. Each theme is a file in
//! `themes/` (its name is the file's, `themes/README.md` gives its keys), built into the binary.
//!
//! A theme names a few base colours (`[colors]`) and its syntax colours (`[syntax]`); the rest
//! of the screen — surfaces, selection, diff grounds, controls — is mixed from them, so a new
//! theme is a dozen lines. Any role can still be set outright under `[overrides]`.

use std::sync::LazyLock;

use ratatui::style::Color;

use crate::settings::DEFAULT_THEME;

include!(concat!(env!("OUT_DIR"), "/themes.rs"));

/// One theme: every role the screen draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    // syntax
    pub keyword: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
    pub doc_comment: Color,
    pub function: Color,
    pub field: Color,
    pub attribute: Color,
    pub tag: Color,
    // a file's git status
    pub git_modified: Color,
    pub git_added: Color,
    pub git_deleted: Color,
    pub git_untracked: Color,
    pub git_ignored: Color,
    pub git_conflict: Color,
    // the diff view
    pub diff_plus: Color,
    pub diff_minus: Color,
    pub diff_delta: Color,
    pub add_ground: Color,
    pub removed_ground: Color,
    pub modified_ground: Color,
    pub changed_chars_background: Color,
    pub conflict_background: Color,
    // text
    pub foreground: Color,
    pub text_bright: Color,
    pub text_dim: Color,
    pub muted: Color,
    pub muted_dim: Color,
    pub text_faint: Color,
    /// Text on a saturated control background (a selected list row, a button).
    pub on_accent: Color,
    /// Text on a mode badge or a jump label.
    pub on_badge: Color,
    pub mode_text: Color,
    // surfaces
    /// The base the other surfaces are mixed from; a closed fold's note, an empty bar.
    pub background: Color,
    /// The panels around the text: the tree, the tab strip, the status line.
    pub panel_background: Color,
    /// Under the text: the editor's windows and the command line.
    pub editor_background: Color,
    /// The text over it: what a cell shows unless something colours it.
    pub editor_foreground: Color,
    /// The gutter's line numbers, and the cursor line's.
    pub line_number: Color,
    pub current_line_number: Color,
    /// Under the cursor's line.
    pub current_line_background: Color,
    pub indent_guide: Color,
    pub scrollbar: Color,
    pub popup_background: Color,
    pub active_background: Color,
    pub shown_background: Color,
    pub selection: Color,
    pub search_match_background: Color,
    pub current_match_background: Color,
    pub code_block_background: Color,
    /// The faint background of a row: a diff's gap, a find result's line.
    pub dim_row_background: Color,
    pub example_background: Color,
    // states and controls
    pub whitespace: Color,
    pub flash_background: Color,
    pub jump_match_background: Color,
    pub jump_label_background: Color,
    pub error: Color,
    pub toggle_on_background: Color,
    pub list_selected_background: Color,
    pub button_background: Color,
    /// The mode label in the status bar: Normal mode, then the others.
    pub mode_background: Color,
    pub mode_insert_background: Color,
    pub mode_visual_background: Color,
    pub mode_replace_background: Color,
    pub mode_command_background: Color,
    /// While the tree, a popup, a git window or a Markdown page has the keys.
    pub mode_panel_background: Color,
    /// The block cursor drawn in a help example's text.
    pub cursor_background: Color,
    // accents
    pub border: Color,
    pub link: Color,
    pub yanked: Color,
    pub leader: Color,
    pub command: Color,
    pub tab_inactive: Color,
    /// Git blame's annotation ages: newest and brightest, then greyer.
    pub annotation_ages: [Color; 5],
    /// The git graph's lanes, cycled per lane.
    pub lanes: [Color; 7],
}

/// Every theme, in the order the settings panel lists them: Graphite, yked's default, first;
/// the rest by name. A file that does not read is left out (`every_theme_file_reads` names it).
pub fn all() -> &'static [Palette] {
    static THEMES: LazyLock<Vec<Palette>> = LazyLock::new(|| {
        THEME_FILES
            .iter()
            .filter_map(|(name, text)| read(name, text).ok())
            .collect()
    });
    &THEMES
}

/// The theme called `name`, or None when there is no such theme.
pub fn named(name: &str) -> Option<Palette> {
    all().iter().find(|p| p.name == name).copied()
}

/// Graphite: yked's own look, and the theme drawn with until a setting names another.
pub fn standard() -> Palette {
    named(DEFAULT_THEME).expect("the default theme's file reads")
}

/// A theme file's `[colors]`: the base colours the screen is mixed from.
struct Base {
    background: Color,
    foreground: Color,
    /// Links, the mode badge, selections and the controls' backgrounds.
    accent: Color,
    /// One of the git graph's lanes.
    info: Color,
    /// Added lines and files, search matches, the `:` command.
    success: Color,
    /// Yanked text, flash, blame's newest lines.
    warning: Color,
    /// Errors, removed lines, untracked and conflicted files.
    error: Color,
    /// Jump labels, the Visual mode label.
    highlight: Color,
    /// Hints, comments' grey, inactive tabs.
    muted: Color,
    border: Color,
}

/// A theme file's `[syntax]`: the colours code is highlighted with.
struct Syntax {
    keyword: Color,
    string: Color,
    number: Color,
    comment: Color,
    doc_comment: Color,
    function: Color,
    field: Color,
    attribute: Color,
    tag: Color,
}

/// A value in a theme file: one colour, or a list of them.
enum Value {
    One(Color),
    Many(Vec<Color>),
}

/// The theme `themes/{name}.toml` describes, or what is wrong with the file (and on which
/// line). A key yked does not know is a mistake, not ignored, so a typo does not go unseen.
fn read(name: &'static str, text: &str) -> Result<Palette, String> {
    let mut section = "";
    let mut base = Vec::new();
    let mut syntax = Vec::new();
    let mut overrides = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let at = |problem: String| format!("themes/{name}.toml, line {}: {problem}", index + 1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            section = header
                .strip_suffix(']')
                .filter(|header| ["colors", "syntax", "overrides"].contains(header))
                .ok_or_else(|| {
                    at(format!(
                        "[{header} is not [colors], [syntax] or [overrides]"
                    ))
                })?;
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| at("expected `key = \"#rrggbb\"`".to_string()))?;
        let key = key.trim();
        let value = value_of(value.trim()).map_err(at)?;
        match (section, value) {
            ("colors", Value::One(color)) => base.push((key, color)),
            ("syntax", Value::One(color)) => syntax.push((key, color)),
            ("overrides", value) => overrides.push((key, value, index + 1)),
            ("", _) => return Err(at(format!("{key} comes before any [section]"))),
            _ => return Err(at(format!("{key} takes one colour"))),
        }
    }
    check_keys(name, &base, "colors", &BASE_KEYS)?;
    let need = |key: &str| {
        find(&base, key).ok_or_else(|| format!("themes/{name}.toml: [colors] needs {key}"))
    };
    let base = Base {
        background: need("background")?,
        foreground: need("foreground")?,
        accent: need("accent")?,
        info: need("info")?,
        success: need("success")?,
        warning: need("warning")?,
        error: need("error")?,
        highlight: need("highlight")?,
        muted: need("muted")?,
        border: need("border")?,
    };
    check_keys(name, &syntax, "syntax", &SYNTAX_KEYS)?;
    let need = |key: &str| {
        find(&syntax, key).ok_or_else(|| format!("themes/{name}.toml: [syntax] needs {key}"))
    };
    let comment = need("comment")?;
    let syntax = Syntax {
        keyword: need("keyword")?,
        string: need("string")?,
        number: need("number")?,
        comment,
        doc_comment: find(&syntax, "doc_comment").unwrap_or(comment),
        function: need("function")?,
        field: need("field")?,
        attribute: need("attribute")?,
        tag: need("tag")?,
    };
    let mut palette = build(name, &base, &syntax);
    for (key, value, line) in overrides {
        let at = |problem: &str| format!("themes/{name}.toml, line {line}: {key} {problem}");
        match value {
            Value::One(color) => {
                *role(&mut palette, key).ok_or_else(|| at("is not a role"))? = color
            }
            Value::Many(colors) => {
                let roles: &mut [Color] = match key {
                    "annotation_ages" => &mut palette.annotation_ages,
                    "lanes" => &mut palette.lanes,
                    _ => return Err(at("is not a list of colours")),
                };
                if colors.len() != roles.len() {
                    return Err(at(&format!("takes {} colours", roles.len())));
                }
                roles.copy_from_slice(&colors);
            }
        }
    }
    Ok(palette)
}

/// A section's key that is not one of `keys`, as an error.
fn check_keys(
    name: &str,
    pairs: &[(&str, Color)],
    section: &str,
    keys: &[&str],
) -> Result<(), String> {
    match pairs.iter().find(|(key, _)| !keys.contains(key)) {
        Some((key, _)) => Err(format!("themes/{name}.toml: [{section}] has no key {key}")),
        None => Ok(()),
    }
}

/// The colour a section gives `key`; the last one when it is given twice.
fn find(pairs: &[(&str, Color)], key: &str) -> Option<Color> {
    pairs
        .iter()
        .rev()
        .find(|(k, _)| *k == key)
        .map(|(_, color)| *color)
}

const BASE_KEYS: [&str; 10] = [
    "background",
    "foreground",
    "accent",
    "info",
    "success",
    "warning",
    "error",
    "highlight",
    "muted",
    "border",
];

const SYNTAX_KEYS: [&str; 9] = [
    "keyword",
    "string",
    "number",
    "comment",
    "doc_comment",
    "function",
    "field",
    "attribute",
    "tag",
];

/// A value as a theme file writes it: `"#rrggbb"` (or a colour name, `"black"`, or a terminal
/// colour's index, `"8"`), or a list of them, `["#rrggbb", ...]`; a `#` comment may follow.
fn value_of(text: &str) -> Result<Value, String> {
    let (value, rest) = if let Some(list) = text.strip_prefix('[') {
        let (items, rest) = list
            .split_once(']')
            .ok_or_else(|| "a list needs its closing ]".to_string())?;
        let colors = items
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| match quoted(item)? {
                (color, "") => Ok(color),
                _ => Err(format!("unexpected text after {item}")),
            })
            .collect::<Result<_, _>>()?;
        (Value::Many(colors), rest)
    } else {
        let (color, rest) = quoted(text)?;
        (Value::One(color), rest)
    };
    let rest = rest.trim();
    if rest.is_empty() || rest.starts_with('#') {
        Ok(value)
    } else {
        Err(format!("unexpected {rest}"))
    }
}

/// The colour in quotes at the start of `text`, and what follows it.
fn quoted(text: &str) -> Result<(Color, &str), String> {
    let (color, rest) = text
        .strip_prefix('"')
        .and_then(|text| text.split_once('"'))
        .ok_or_else(|| format!("expected a colour in quotes, \"#rrggbb\", not {text}"))?;
    let color = color
        .parse()
        .map_err(|_| format!("{color} is not a colour (\"#rrggbb\")"))?;
    Ok((color, rest))
}

/// The role `[overrides]` names `key`; the syntax colours are set under `[syntax]` instead.
fn role<'a>(p: &'a mut Palette, key: &str) -> Option<&'a mut Color> {
    Some(match key {
        "git_modified" => &mut p.git_modified,
        "git_added" => &mut p.git_added,
        "git_deleted" => &mut p.git_deleted,
        "git_untracked" => &mut p.git_untracked,
        "git_ignored" => &mut p.git_ignored,
        "git_conflict" => &mut p.git_conflict,
        "diff_plus" => &mut p.diff_plus,
        "diff_minus" => &mut p.diff_minus,
        "diff_delta" => &mut p.diff_delta,
        "add_ground" => &mut p.add_ground,
        "removed_ground" => &mut p.removed_ground,
        "modified_ground" => &mut p.modified_ground,
        "changed_chars_background" => &mut p.changed_chars_background,
        "conflict_background" => &mut p.conflict_background,
        "foreground" => &mut p.foreground,
        "text_bright" => &mut p.text_bright,
        "text_dim" => &mut p.text_dim,
        "muted" => &mut p.muted,
        "muted_dim" => &mut p.muted_dim,
        "text_faint" => &mut p.text_faint,
        "on_accent" => &mut p.on_accent,
        "on_badge" => &mut p.on_badge,
        "mode_text" => &mut p.mode_text,
        "background" => &mut p.background,
        "panel_background" => &mut p.panel_background,
        "editor_background" => &mut p.editor_background,
        "editor_foreground" => &mut p.editor_foreground,
        "line_number" => &mut p.line_number,
        "current_line_number" => &mut p.current_line_number,
        "current_line_background" => &mut p.current_line_background,
        "indent_guide" => &mut p.indent_guide,
        "scrollbar" => &mut p.scrollbar,
        "popup_background" => &mut p.popup_background,
        "active_background" => &mut p.active_background,
        "shown_background" => &mut p.shown_background,
        "selection" => &mut p.selection,
        "search_match_background" => &mut p.search_match_background,
        "current_match_background" => &mut p.current_match_background,
        "code_block_background" => &mut p.code_block_background,
        "dim_row_background" => &mut p.dim_row_background,
        "example_background" => &mut p.example_background,
        "whitespace" => &mut p.whitespace,
        "flash_background" => &mut p.flash_background,
        "jump_match_background" => &mut p.jump_match_background,
        "jump_label_background" => &mut p.jump_label_background,
        "error" => &mut p.error,
        "toggle_on_background" => &mut p.toggle_on_background,
        "list_selected_background" => &mut p.list_selected_background,
        "button_background" => &mut p.button_background,
        "mode_background" => &mut p.mode_background,
        "mode_insert_background" => &mut p.mode_insert_background,
        "mode_visual_background" => &mut p.mode_visual_background,
        "mode_replace_background" => &mut p.mode_replace_background,
        "mode_command_background" => &mut p.mode_command_background,
        "mode_panel_background" => &mut p.mode_panel_background,
        "cursor_background" => &mut p.cursor_background,
        "border" => &mut p.border,
        "link" => &mut p.link,
        "yanked" => &mut p.yanked,
        "leader" => &mut p.leader,
        "command" => &mut p.command,
        "tab_inactive" => &mut p.tab_inactive,
        _ => return None,
    })
}

const WHITE: Color = Color::Rgb(0xff, 0xff, 0xff);
const NEAR_BLACK: Color = Color::Rgb(0x1e, 0x1f, 0x22);

/// A theme mixed from its base colours: the chrome is derived from them with the shares
/// below, the syntax comes as given. A light background gets darker text on its controls.
fn build(name: &'static str, a: &Base, syntax: &Syntax) -> Palette {
    let (bg, fg) = (a.background, a.foreground);
    let dark = is_dark(bg);
    // a control's background: the accent half-mixed, so its text reads on it either way
    let control = mix(a.accent, bg, 0.5);
    let panel = mix(bg, fg, 0.06);
    Palette {
        name,
        keyword: syntax.keyword,
        string: syntax.string,
        number: syntax.number,
        comment: syntax.comment,
        doc_comment: syntax.doc_comment,
        function: syntax.function,
        field: syntax.field,
        attribute: syntax.attribute,
        tag: syntax.tag,
        git_modified: syntax.number,
        git_added: a.success,
        git_deleted: a.muted,
        git_untracked: a.error,
        git_ignored: syntax.attribute,
        git_conflict: a.error,
        diff_plus: a.success,
        diff_minus: a.error,
        diff_delta: syntax.number,
        add_ground: mix(bg, a.success, 0.22),
        removed_ground: mix(bg, a.error, 0.22),
        modified_ground: mix(bg, syntax.number, 0.25),
        changed_chars_background: mix(bg, syntax.number, 0.45),
        conflict_background: mix(bg, a.error, 0.25),
        foreground: fg,
        text_bright: mix(fg, if dark { WHITE } else { NEAR_BLACK }, 0.35),
        text_dim: a.muted,
        muted: a.muted,
        muted_dim: a.muted,
        text_faint: a.muted,
        on_accent: if dark { WHITE } else { NEAR_BLACK },
        on_badge: NEAR_BLACK,
        mode_text: WHITE,
        background: bg,
        panel_background: panel,
        editor_background: bg,
        editor_foreground: fg,
        line_number: a.muted,
        current_line_number: fg,
        current_line_background: mix(bg, fg, 0.04),
        indent_guide: mix(bg, fg, 0.12),
        scrollbar: mix(bg, fg, 0.25),
        popup_background: panel,
        active_background: mix(bg, fg, 0.10),
        shown_background: mix(bg, fg, 0.05),
        selection: mix(bg, a.accent, if dark { 0.45 } else { 0.35 }),
        search_match_background: mix(bg, a.success, if dark { 0.25 } else { 0.30 }),
        current_match_background: mix(bg, a.success, if dark { 0.40 } else { 0.50 }),
        code_block_background: if dark {
            mix(bg, NEAR_BLACK, 0.35)
        } else {
            mix(bg, fg, 0.05)
        },
        dim_row_background: if dark {
            mix(bg, NEAR_BLACK, 0.25)
        } else {
            mix(bg, fg, 0.06)
        },
        example_background: if dark {
            mix(bg, NEAR_BLACK, 0.35)
        } else {
            mix(bg, fg, 0.08)
        },
        whitespace: mix(bg, fg, 0.20),
        flash_background: mix(bg, a.warning, 0.25),
        jump_match_background: mix(bg, a.accent, 0.35),
        jump_label_background: a.highlight,
        error: a.error,
        toggle_on_background: control,
        list_selected_background: control,
        button_background: control,
        mode_background: a.accent,
        mode_insert_background: a.success,
        mode_visual_background: a.highlight,
        mode_replace_background: a.error,
        mode_command_background: a.warning,
        mode_panel_background: a.info,
        cursor_background: Color::Rgb(0xbb, 0xbb, 0xbb),
        border: a.border,
        link: a.accent,
        yanked: a.warning,
        leader: syntax.field,
        command: a.success,
        tab_inactive: a.muted,
        annotation_ages: core::array::from_fn(|i| mix(a.warning, a.muted, i as f64 / 4.0)),
        lanes: [
            syntax.number,
            a.success,
            syntax.keyword,
            syntax.field,
            syntax.attribute,
            a.info,
            a.error,
        ],
    }
}

/// Text that reads on `background`: near black or white.
pub fn text_on(background: Color) -> Color {
    if is_dark(background) {
        WHITE
    } else {
        NEAR_BLACK
    }
}

/// Whether text on `background` should be light: a colour that is not hex (the terminal's
/// own) counts as dark.
fn is_dark(background: Color) -> bool {
    rgb(background).is_none_or(|[r, g, b]| {
        0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b) < 128.0
    })
}

/// The colour `share` of the way from `from` to `to`; a colour that is not hex (the terminal's
/// own, or an index) comes back unchanged, since there is nothing to mix with.
pub(super) fn mix(from: Color, to: Color, share: f64) -> Color {
    let (Some(a), Some(b)) = (rgb(from), rgb(to)) else {
        return from;
    };
    let step = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * share).round() as u8;
    Color::Rgb(step(a[0], b[0]), step(a[1], b[1]), step(a[2], b[2]))
}

pub(super) fn rgb(c: Color) -> Option<[u8; 3]> {
    match c {
        Color::Rgb(r, g, b) => Some([r, g, b]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A whole theme file, as small as one can be.
    const MINIMAL: &str = r##"
# a comment
[colors]
background = "#282a36"
foreground = "#f8f8f2"
accent = "#bd93f9"   # trailing comments are fine
info = "#8be9fd"
success = "#50fa7b"
warning = "#ffb86c"
error = "#ff5555"
highlight = "#ff79c6"
muted = "#6272a4"
border = "#44475a"

[syntax]
keyword = "#ff79c6"
string = "#f1fa8c"
number = "#bd93f9"
comment = "#6272a4"
function = "#50fa7b"
field = "#8be9fd"
attribute = "#ffb86c"
tag = "#ff79c6"
"##;

    #[test]
    fn every_theme_file_reads() {
        for (name, text) in THEME_FILES {
            if let Err(problem) = read(name, text) {
                panic!("{problem}");
            }
        }
        let names: Vec<_> = all().iter().map(|p| p.name).collect();
        assert_eq!(names.len(), THEME_FILES.len());
        // the default first; the rest by name
        assert_eq!(names[0], DEFAULT_THEME);
        assert!(names[1..].is_sorted());
        for name in [
            "dracula",
            "nord",
            "gruvbox-dark",
            "catppuccin-latte",
            "tokyo-night",
        ] {
            assert!(names.contains(&name), "missing {name}");
        }
        assert!(named("no such theme").is_none());
    }

    #[test]
    fn darcula_keeps_its_colours() {
        let p = named("darcula").unwrap();
        assert_eq!(p.keyword, Color::Rgb(0xcc, 0x78, 0x32));
        assert_eq!(p.background, Color::Rgb(0x3c, 0x3f, 0x41));
        assert_eq!(p.selection, Color::Rgb(0x21, 0x42, 0x83));
        assert_eq!(p.popup_background, Color::Rgb(0x2b, 0x2d, 0x30));
        assert_eq!(p.mode_text, Color::Black);
        assert_eq!(p.lanes[6], Color::Rgb(0xc7, 0x54, 0x50));
    }

    #[test]
    fn classic_is_darcula_on_the_terminal_s_own_colours() {
        let (classic, darcula) = (named("classic").unwrap(), named("darcula").unwrap());
        assert_eq!(classic.editor_background, Color::Reset);
        assert_eq!(classic.editor_foreground, Color::Reset);
        assert_eq!(classic.panel_background, Color::Reset);
        assert_eq!(classic.current_line_background, Color::Reset);
        assert_eq!(classic.line_number, Color::DarkGray);
        assert_eq!(classic.current_line_number, Color::Gray);
        // everything else as Darcula draws it
        let with_darcula_s_text = Palette {
            name: "darcula",
            editor_background: darcula.editor_background,
            editor_foreground: darcula.editor_foreground,
            line_number: darcula.line_number,
            current_line_number: darcula.current_line_number,
            panel_background: darcula.panel_background,
            current_line_background: darcula.current_line_background,
            ..classic
        };
        assert_eq!(with_darcula_s_text, darcula);
    }

    #[test]
    fn a_theme_mixes_the_rest_of_the_screen_from_its_base_colours() {
        let p = read("minimal", MINIMAL).unwrap();
        assert_eq!(p.name, "minimal");
        assert_eq!(p.background, Color::Rgb(0x28, 0x2a, 0x36));
        assert_eq!(p.keyword, Color::Rgb(0xff, 0x79, 0xc6));
        // the doc comment, left out, is a comment's colour
        assert_eq!(p.doc_comment, p.comment);
        // the raised tab surface is the background a share of the way to the text
        assert_ne!(p.active_background, p.background);
        assert_ne!(p.selection, p.background);
        // the panels and the cursor's line stand off the text's background
        assert_ne!(p.panel_background, p.editor_background);
        assert_ne!(p.current_line_background, p.editor_background);
        // the diff grounds are mixed from success and error
        assert_ne!(p.add_ground, p.background);
        assert_ne!(p.removed_ground, p.add_ground);
        assert_eq!(p.on_accent, WHITE);
    }

    #[test]
    fn a_light_background_gets_dark_text_on_its_controls() {
        let light = MINIMAL.replace("#282a36", "#fdf6e3");
        assert_eq!(read("light", &light).unwrap().on_accent, NEAR_BLACK);
        assert_eq!(named("solarized-light").unwrap().on_accent, NEAR_BLACK);
    }

    #[test]
    fn overrides_set_a_role_outright() {
        let text = format!(
            "{MINIMAL}\n[overrides]\nselection = \"#214283\"\nmode_text = \"black\"\n\
             lanes = [\"1\", \"2\", \"3\", \"4\", \"5\", \"6\", \"7\"]\n"
        );
        let p = read("t", &text).unwrap();
        assert_eq!(p.selection, Color::Rgb(0x21, 0x42, 0x83));
        assert_eq!(p.mode_text, Color::Black);
        assert_eq!(p.lanes[0], Color::Indexed(1));
    }

    #[test]
    fn a_mistake_in_a_theme_file_is_named_with_its_line() {
        let problem = |text: &str| read("t", text).unwrap_err();
        assert_eq!(
            problem(&MINIMAL.replace("accent", "acent")),
            "themes/t.toml: [colors] has no key acent"
        );
        assert_eq!(
            problem(&MINIMAL.replace("tag = \"#ff79c6\"", "")),
            "themes/t.toml: [syntax] needs tag"
        );
        assert_eq!(
            problem(&MINIMAL.replace("#44475a", "#4447")),
            "themes/t.toml, line 13: #4447 is not a colour (\"#rrggbb\")"
        );
        assert_eq!(
            problem("[colours]"),
            "themes/t.toml, line 1: [colours] is not [colors], [syntax] or [overrides]"
        );
        assert_eq!(
            problem("background = \"#000000\""),
            "themes/t.toml, line 1: background comes before any [section]"
        );
        assert_eq!(
            problem(&format!("{MINIMAL}[overrides]\nlanes = [\"#000000\"]")),
            "themes/t.toml, line 25: lanes takes 7 colours"
        );
        assert_eq!(
            problem(&format!("{MINIMAL}[overrides]\nkeyword = \"#000000\"")),
            "themes/t.toml, line 25: keyword is not a role"
        );
    }

    #[test]
    fn mixing_walks_one_colour_towards_another() {
        let black = Color::Rgb(0x00, 0x00, 0x00);
        let white = Color::Rgb(0xff, 0xff, 0xff);
        assert_eq!(mix(black, white, 0.0), black);
        assert_eq!(mix(black, white, 1.0), white);
        assert_eq!(mix(black, white, 0.5), Color::Rgb(0x80, 0x80, 0x80));
        // a colour that is not hex cannot be mixed: it comes back as it was
        assert_eq!(mix(Color::Reset, white, 0.5), Color::Reset);
    }
}
