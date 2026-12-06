//! File and folder icons: Nerd Font glyphs (as LazyVim's mini.icons uses), coloured by type.
//! They need a Nerd Font in the terminal.

use ratatui::style::Color;

const FOLDER: Icon = Icon("\u{f07b}", Color::Rgb(0x87, 0x93, 0x9a));
const OPEN_FOLDER: Icon = Icon("\u{f07c}", Color::Rgb(0x87, 0x93, 0x9a));
const FILE: Icon = Icon("\u{f15b}", Color::Rgb(0xa9, 0xb7, 0xc6));

/// A glyph and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon(pub &'static str, pub Color);

/// By exact file name first, then by extension.
const BY_NAME: [(&str, Icon); 8] = [
    ("Cargo.toml", Icon("\u{e7a8}", Color::Rgb(0xde, 0xa5, 0x84))),
    ("Cargo.lock", Icon("\u{f023}", Color::Rgb(0x87, 0x93, 0x9a))),
    ("Makefile", Icon("\u{f013}", Color::Rgb(0x6d, 0x80, 0x86))),
    ("Dockerfile", Icon("\u{f308}", Color::Rgb(0x45, 0x8e, 0xe6))),
    (".gitignore", Icon("\u{e702}", Color::Rgb(0xf1, 0x50, 0x2f))),
    (
        ".gitattributes",
        Icon("\u{e702}", Color::Rgb(0xf1, 0x50, 0x2f)),
    ),
    ("LICENSE", Icon("\u{f0219}", Color::Rgb(0xcb, 0xcb, 0x41))),
    ("go.mod", Icon("\u{e627}", Color::Rgb(0x00, 0xad, 0xd8))),
];

const BY_EXTENSION: [(&str, Icon); 24] = [
    ("rs", Icon("\u{e7a8}", Color::Rgb(0xde, 0xa5, 0x84))),
    ("go", Icon("\u{e627}", Color::Rgb(0x00, 0xad, 0xd8))),
    ("py", Icon("\u{e606}", Color::Rgb(0xff, 0xd4, 0x3b))),
    ("js", Icon("\u{e74e}", Color::Rgb(0xf1, 0xe0, 0x5a))),
    ("mjs", Icon("\u{e74e}", Color::Rgb(0xf1, 0xe0, 0x5a))),
    ("jsx", Icon("\u{e7ba}", Color::Rgb(0x61, 0xda, 0xfb))),
    ("ts", Icon("\u{e628}", Color::Rgb(0x31, 0x78, 0xc6))),
    ("tsx", Icon("\u{e7ba}", Color::Rgb(0x31, 0x78, 0xc6))),
    ("json", Icon("\u{e60b}", Color::Rgb(0xcb, 0xcb, 0x41))),
    ("toml", Icon("\u{e6b2}", Color::Rgb(0x9c, 0x42, 0x21))),
    ("yaml", Icon("\u{e6a8}", Color::Rgb(0xcb, 0x17, 0x1e))),
    ("yml", Icon("\u{e6a8}", Color::Rgb(0xcb, 0x17, 0x1e))),
    ("md", Icon("\u{e609}", Color::Rgb(0x51, 0x9a, 0xba))),
    ("html", Icon("\u{e736}", Color::Rgb(0xe3, 0x4c, 0x26))),
    ("css", Icon("\u{e749}", Color::Rgb(0x42, 0xa5, 0xf5))),
    ("sh", Icon("\u{f120}", Color::Rgb(0x4e, 0xaa, 0x25))),
    ("bash", Icon("\u{f120}", Color::Rgb(0x4e, 0xaa, 0x25))),
    ("lock", Icon("\u{f023}", Color::Rgb(0x87, 0x93, 0x9a))),
    ("txt", Icon("\u{f15c}", Color::Rgb(0xa9, 0xb7, 0xc6))),
    ("png", Icon("\u{f1c5}", Color::Rgb(0xa0, 0x74, 0xc4))),
    ("svg", Icon("\u{f1c5}", Color::Rgb(0xff, 0xb1, 0x3b))),
    ("sql", Icon("\u{f1c0}", Color::Rgb(0xda, 0xd8, 0xd8))),
    ("mk", Icon("\u{f013}", Color::Rgb(0x6d, 0x80, 0x86))),
    ("dockerfile", Icon("\u{f308}", Color::Rgb(0x45, 0x8e, 0xe6))),
];

/// The icon for a file called `name`.
pub fn for_file(name: &str) -> Icon {
    if let Some(&(_, icon)) = BY_NAME.iter().find(|(known, _)| *known == name) {
        return icon;
    }
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase());
    extension
        .and_then(|extension| BY_EXTENSION.iter().find(|(known, _)| *known == extension))
        .map_or(FILE, |&(_, icon)| icon)
}

pub fn for_folder(is_open: bool) -> Icon {
    if is_open { OPEN_FOLDER } else { FOLDER }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_beat_extensions_and_unknown_files_get_the_plain_icon() {
        assert_eq!(for_file("Cargo.lock"), BY_NAME[1].1);
        assert_eq!(for_file("main.rs").0, "\u{e7a8}");
        assert_eq!(for_file("README.MD").0, "\u{e609}");
        assert_eq!(for_file("notes"), FILE);
        assert_eq!(for_file("archive.xyz"), FILE);
    }
}
