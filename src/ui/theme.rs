//! The theme the screen draws with: the active palette, the highlight-name styles built from
//! it, and the chrome styles every popup shares. Graphite until a setting says otherwise.

use std::cell::Cell;

use ratatui::style::{Color, Modifier, Style};

use crate::git::FileStatus;

use super::palettes::{self, Palette};

thread_local! {
    /// The theme set last; None draws with the default.
    /// Only the thread that draws asks for it (and each test has its own).
    static PALETTE: Cell<Option<Palette>> = const { Cell::new(None) };
}

/// The theme the screen draws with; Graphite until a setting says otherwise.
pub fn active() -> Palette {
    PALETTE.get().unwrap_or_else(palettes::standard)
}

/// Draw with `palette` from now on; startup and the settings panel call this.
pub fn set(palette: Palette) {
    PALETTE.set(Some(palette));
}

/// The theme called `name`, or the default when there is no such theme.
pub fn named_or_default(name: &str) -> Palette {
    palettes::named(name).unwrap_or_else(palettes::standard)
}

/// What every cell starts as: the theme's text over its editor background. Nothing is left
/// to the terminal's own colours, so a light theme reads in a dark terminal.
pub fn base_style() -> Style {
    let p = active();
    Style::new().fg(p.editor_foreground).bg(p.editor_background)
}

/// Popups and dialogs: their background and the grey of hints in them. The search popups and
/// the help use a dimmer hint.
pub fn popup_style() -> Style {
    Style::new().bg(active().popup_background)
}
pub fn border_style() -> Style {
    Style::new().fg(active().border)
}
pub fn hint_style() -> Style {
    Style::new().fg(active().muted)
}
pub fn dim_hint_style() -> Style {
    Style::new().fg(active().muted_dim)
}
/// A popup's title.
pub const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);

/// A highlight name's colour, as a role of the active palette.
#[derive(Clone, Copy)]
enum Role {
    Keyword,
    String,
    Number,
    Comment,
    DocComment,
    Function,
    Field,
    Attribute,
    Tag,
    Plus,
    Minus,
    Delta,
    /// `none`: plain text again inside something coloured.
    Plain,
}

impl Palette {
    fn color(&self, role: Role) -> Color {
        match role {
            Role::Keyword => self.keyword,
            Role::String => self.string,
            Role::Number => self.number,
            Role::Comment => self.comment,
            Role::DocComment => self.doc_comment,
            Role::Function => self.function,
            Role::Field => self.field,
            Role::Attribute => self.attribute,
            Role::Tag => self.tag,
            Role::Plus => self.diff_plus,
            Role::Minus => self.diff_minus,
            Role::Delta => self.diff_delta,
            Role::Plain => self.editor_foreground,
        }
    }
}

/// Highlight names (or their prefixes) and their role; the longest matching prefix wins,
/// so `function.method` falls back to `function`.
const STYLES: [(&str, Role, Modifier); 33] = [
    ("keyword", Role::Keyword, Modifier::empty()),
    ("string", Role::String, Modifier::empty()),
    ("string.special.key", Role::Field, Modifier::empty()),
    ("escape", Role::Keyword, Modifier::empty()),
    ("number", Role::Number, Modifier::empty()),
    ("boolean", Role::Keyword, Modifier::empty()),
    ("constant", Role::Field, Modifier::empty()),
    ("constant.builtin", Role::Keyword, Modifier::empty()),
    ("comment", Role::Comment, Modifier::ITALIC),
    ("comment.documentation", Role::DocComment, Modifier::ITALIC),
    ("function", Role::Function, Modifier::empty()),
    ("property", Role::Field, Modifier::empty()),
    ("variable.builtin", Role::Keyword, Modifier::empty()),
    ("attribute", Role::Attribute, Modifier::empty()),
    ("tag", Role::Tag, Modifier::empty()),
    ("label", Role::Field, Modifier::empty()),
    ("punctuation.special", Role::Keyword, Modifier::empty()),
    // Markdown
    ("text.title", Role::Keyword, Modifier::BOLD),
    ("text.literal", Role::String, Modifier::empty()),
    ("text.strong", Role::Plain, Modifier::BOLD),
    ("text.emphasis", Role::Plain, Modifier::ITALIC),
    ("text.uri", Role::Number, Modifier::UNDERLINED),
    ("text.reference", Role::Field, Modifier::empty()),
    // the same, as nvim-treesitter's rules name them (commit messages, gitcommit, ...)
    ("markup.heading", Role::Keyword, Modifier::BOLD),
    ("markup.raw", Role::String, Modifier::empty()),
    ("markup.strong", Role::Plain, Modifier::BOLD),
    ("markup.italic", Role::Plain, Modifier::ITALIC),
    ("markup.link.url", Role::Number, Modifier::UNDERLINED),
    ("markup.link", Role::Field, Modifier::empty()),
    // diffs: the colours of git's added, deleted and changed files
    ("diff.plus", Role::Plus, Modifier::empty()),
    ("diff.minus", Role::Minus, Modifier::empty()),
    ("diff.delta", Role::Delta, Modifier::empty()),
    // plain text again inside something coloured (a code block's content)
    ("none", Role::Plain, Modifier::empty()),
];

/// A file name's colour for its git status, in the active theme.
pub fn git_color(status: FileStatus) -> Color {
    let p = active();
    match status {
        FileStatus::Modified | FileStatus::Renamed => p.git_modified,
        FileStatus::Added => p.git_added,
        FileStatus::Deleted => p.git_deleted,
        FileStatus::Untracked => p.git_untracked,
        FileStatus::Ignored => p.git_ignored,
        FileStatus::Conflict => p.git_conflict,
    }
}

/// The style for a highlight name in `palette`; names with no style keep the default text
/// colour.
pub fn style_for_with(palette: Palette, name: &str) -> Style {
    STYLES
        .iter()
        .filter(|(prefix, _, _)| {
            name == *prefix
                || name
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|(prefix, _, _)| prefix.len())
        .map_or_else(Style::new, |(_, role, modifier)| match role {
            Role::Plain => Style::new()
                .fg(palette.editor_foreground)
                .remove_modifier(Modifier::all())
                .add_modifier(*modifier),
            role => Style::new()
                .fg(palette.color(*role))
                .add_modifier(*modifier),
        })
}

/// The style for a highlight name in the active theme.
pub fn style_for(name: &str) -> Style {
    style_for_with(active(), name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn darcula() -> Palette {
        palettes::named("darcula").unwrap()
    }

    #[test]
    fn the_longest_prefix_wins() {
        // pure: no test changes the active theme, they share the process
        assert_eq!(
            style_for_with(darcula(), "function.method"),
            style_for_with(darcula(), "function")
        );
        assert_eq!(
            style_for_with(darcula(), "constant.builtin").fg,
            Some(darcula().keyword)
        );
        assert_eq!(
            style_for_with(darcula(), "constant").fg,
            Some(darcula().field)
        );
        assert_eq!(
            style_for_with(darcula(), "string.special.key").fg,
            Some(darcula().field)
        );
        assert_eq!(
            style_for_with(darcula(), "string.special").fg,
            Some(darcula().string)
        );
    }

    #[test]
    fn none_resets_to_plain_text() {
        let code_block = style_for_with(darcula(), "text.literal");
        assert_eq!(
            code_block.patch(style_for_with(darcula(), "none")).fg,
            Some(darcula().editor_foreground)
        );
    }

    #[test]
    fn prefixes_match_whole_parts_only() {
        assert_eq!(style_for_with(darcula(), "keywordish"), Style::new());
        assert_eq!(
            style_for_with(darcula(), "punctuation.bracket"),
            Style::new()
        );
    }

    #[test]
    fn a_theme_changes_the_styles_it_draws_with() {
        let dracula = palettes::named("dracula").unwrap();
        assert_eq!(style_for_with(dracula, "keyword").fg, Some(dracula.keyword));
        assert_eq!(style_for_with(dracula, "constant").fg, Some(dracula.field));
        assert_eq!(
            style_for_with(darcula(), "keyword").fg,
            Some(darcula().keyword)
        );
    }

    #[test]
    fn an_unknown_theme_name_falls_back_to_the_default() {
        assert_eq!(named_or_default("no such theme").name, "graphite");
        assert_eq!(named_or_default("nord").name, "nord");
    }
}
