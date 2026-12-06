//! Darcula colours for highlight names. Plain text keeps the terminal's own colours.

use ratatui::style::{Color, Modifier, Style};

use crate::git::FileStatus;

/// Popups and dialogs: their background, frame, and the grey of hints in them (the search
/// popups and the help use a dimmer one).
pub const POPUP_STYLE: Style = Style::new().bg(Color::Rgb(0x2b, 0x2d, 0x30));
pub const BORDER_STYLE: Style = Style::new().fg(Color::Rgb(0x51, 0x51, 0x51));
pub const HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x80, 0x80, 0x80));
pub const DIM_HINT_STYLE: Style = Style::new().fg(Color::Rgb(0x6f, 0x73, 0x7a));
/// A popup's title.
pub const TITLE_STYLE: Style = Style::new().add_modifier(Modifier::BOLD);

const KEYWORD: Color = Color::Rgb(0xcc, 0x78, 0x32);
const STRING: Color = Color::Rgb(0x6a, 0x87, 0x59);
const NUMBER: Color = Color::Rgb(0x68, 0x97, 0xbb);
const COMMENT: Color = Color::Rgb(0x80, 0x80, 0x80);
const DOC_COMMENT: Color = Color::Rgb(0x62, 0x97, 0x55);
const FUNCTION: Color = Color::Rgb(0xff, 0xc6, 0x6d);
const FIELD: Color = Color::Rgb(0x98, 0x76, 0xaa);
const ATTRIBUTE: Color = Color::Rgb(0xbb, 0xb5, 0x29);
const TAG: Color = Color::Rgb(0xe8, 0xbf, 0x6a);

/// Highlight names (or their prefixes) and their style; the longest matching prefix wins,
/// so `function.method` falls back to `function`.
const STYLES: [(&str, Style); 33] = [
    ("keyword", Style::new().fg(KEYWORD)),
    ("string", Style::new().fg(STRING)),
    ("string.special.key", Style::new().fg(FIELD)),
    ("escape", Style::new().fg(KEYWORD)),
    ("number", Style::new().fg(NUMBER)),
    ("boolean", Style::new().fg(KEYWORD)),
    ("constant", Style::new().fg(FIELD)),
    ("constant.builtin", Style::new().fg(KEYWORD)),
    (
        "comment",
        Style::new().fg(COMMENT).add_modifier(Modifier::ITALIC),
    ),
    (
        "comment.documentation",
        Style::new().fg(DOC_COMMENT).add_modifier(Modifier::ITALIC),
    ),
    ("function", Style::new().fg(FUNCTION)),
    ("property", Style::new().fg(FIELD)),
    ("variable.builtin", Style::new().fg(KEYWORD)),
    ("attribute", Style::new().fg(ATTRIBUTE)),
    ("tag", Style::new().fg(TAG)),
    ("label", Style::new().fg(FIELD)),
    ("punctuation.special", Style::new().fg(KEYWORD)),
    // Markdown
    (
        "text.title",
        Style::new().fg(KEYWORD).add_modifier(Modifier::BOLD),
    ),
    ("text.literal", Style::new().fg(STRING)),
    ("text.strong", Style::new().add_modifier(Modifier::BOLD)),
    ("text.emphasis", Style::new().add_modifier(Modifier::ITALIC)),
    (
        "text.uri",
        Style::new().fg(NUMBER).add_modifier(Modifier::UNDERLINED),
    ),
    ("text.reference", Style::new().fg(FIELD)),
    // the same, as nvim-treesitter's rules name them (commit messages, gitcommit, ...)
    (
        "markup.heading",
        Style::new().fg(KEYWORD).add_modifier(Modifier::BOLD),
    ),
    ("markup.raw", Style::new().fg(STRING)),
    ("markup.strong", Style::new().add_modifier(Modifier::BOLD)),
    ("markup.italic", Style::new().add_modifier(Modifier::ITALIC)),
    (
        "markup.link.url",
        Style::new().fg(NUMBER).add_modifier(Modifier::UNDERLINED),
    ),
    ("markup.link", Style::new().fg(FIELD)),
    // diffs: the colours of git's added, deleted and changed files
    ("diff.plus", Style::new().fg(Color::Rgb(0x62, 0x97, 0x55))),
    ("diff.minus", Style::new().fg(Color::Rgb(0xd1, 0x67, 0x5a))),
    ("diff.delta", Style::new().fg(NUMBER)),
    // plain text again inside something coloured (a code block's content)
    ("none", Style::reset()),
];

/// A file name's colour for its git status, as Darcula draws them.
pub fn git_color(status: FileStatus) -> Color {
    match status {
        FileStatus::Modified | FileStatus::Renamed => Color::Rgb(0x68, 0x97, 0xbb),
        FileStatus::Added => Color::Rgb(0x62, 0x97, 0x55),
        FileStatus::Deleted => Color::Rgb(0x6c, 0x6c, 0x6c),
        FileStatus::Untracked => Color::Rgb(0xd1, 0x67, 0x5a),
        FileStatus::Ignored => Color::Rgb(0x84, 0x85, 0x04),
        FileStatus::Conflict => Color::Rgb(0xd5, 0x75, 0x6c),
    }
}

/// The style for a highlight name; names with no style keep the default text colour.
pub fn style_for(name: &str) -> Style {
    STYLES
        .iter()
        .filter(|(prefix, _)| {
            name == *prefix
                || name
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|(prefix, _)| prefix.len())
        .map_or_else(Style::new, |(_, style)| *style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_prefix_wins() {
        assert_eq!(style_for("function.method"), style_for("function"));
        assert_eq!(style_for("constant.builtin").fg, Some(KEYWORD));
        assert_eq!(style_for("constant").fg, Some(FIELD));
        assert_eq!(style_for("string.special.key").fg, Some(FIELD));
        assert_eq!(style_for("string.special").fg, Some(STRING));
    }

    #[test]
    fn none_resets_to_plain_text() {
        let code_block = style_for("text.literal");
        assert_eq!(code_block.patch(style_for("none")).fg, Some(Color::Reset));
    }

    #[test]
    fn prefixes_match_whole_parts_only() {
        assert_eq!(style_for("keywordish"), Style::new());
        assert_eq!(style_for("punctuation.bracket"), Style::new());
    }
}
