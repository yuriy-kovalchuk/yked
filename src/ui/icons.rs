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
const BY_NAME: [(&str, Icon); 26] = [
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
    (
        "CMakeLists.txt",
        Icon("\u{f1064}", Color::Rgb(0xcc, 0x78, 0x32)),
    ),
    ("Gemfile", Icon("\u{f0d2d}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("Rakefile", Icon("\u{f0d2d}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("justfile", Icon("\u{f05b7}", Color::Rgb(0xcc, 0x78, 0x32))),
    (
        ".gitconfig",
        Icon("\u{f0493}", Color::Rgb(0xcc, 0x78, 0x32)),
    ),
    (
        ".gitmodules",
        Icon("\u{f0493}", Color::Rgb(0xcc, 0x78, 0x32)),
    ),
    (
        "COMMIT_EDITMSG",
        Icon("\u{f02a2}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    (
        "git-rebase-todo",
        Icon("\u{f02a2}", Color::Rgb(0x51, 0xa0, 0xcf)),
    ),
    (
        ".editorconfig",
        Icon("\u{e652}", Color::Rgb(0x87, 0x93, 0x9a)),
    ),
    (
        "requirements.txt",
        Icon("\u{f160e}", Color::Rgb(0x98, 0x76, 0xaa)),
    ),
    (
        "hyprland.conf",
        Icon("\u{f359}", Color::Rgb(0x4e, 0xc9, 0xb0)),
    ),
    (
        "BUILD.bazel",
        Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    (
        "MODULE.bazel",
        Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    (
        "WORKSPACE.bazel",
        Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    ("Tiltfile", Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59))),
    (
        ".dockerignore",
        Icon("\u{f0868}", Color::Rgb(0xcc, 0x78, 0x32)),
    ),
    (
        "nginx.conf",
        Icon("\u{f0c13}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    (".env", Icon("\u{e691}", Color::Rgb(0x87, 0x93, 0x9a))),
];

const BY_EXTENSION: [(&str, Icon); 84] = [
    ("rs", Icon("\u{e7a8}", Color::Rgb(0xde, 0xa5, 0x84))),
    ("go", Icon("\u{e627}", Color::Rgb(0x00, 0xad, 0xd8))),
    ("nim", Icon("\u{e677}", Color::Rgb(0xf3, 0xd4, 0x00))),
    ("nims", Icon("\u{e677}", Color::Rgb(0xf3, 0xd4, 0x00))),
    ("nimble", Icon("\u{e677}", Color::Rgb(0xf3, 0xd4, 0x00))),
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
    ("c", Icon("\u{f0671}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("h", Icon("\u{f0af5}", Color::Rgb(0x98, 0x76, 0xaa))),
    ("cpp", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("cc", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("cxx", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("hpp", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("hh", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("hip", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("cu", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("hxx", Icon("\u{f0672}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("cs", Icon("\u{f031b}", Color::Rgb(0x6a, 0x87, 0x59))),
    ("java", Icon("\u{f0b37}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("kt", Icon("\u{f1219}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("kts", Icon("\u{f1219}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("php", Icon("\u{f031f}", Color::Rgb(0x98, 0x76, 0xaa))),
    ("rb", Icon("\u{f0d2d}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("lua", Icon("\u{f08b1}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("scss", Icon("\u{f07ec}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("cmake", Icon("\u{f1064}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("zig", Icon("\u{e6a9}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("zon", Icon("\u{e6a9}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("ex", Icon("\u{e62d}", Color::Rgb(0x98, 0x76, 0xaa))),
    ("exs", Icon("\u{e653}", Color::Rgb(0x98, 0x76, 0xaa))),
    ("hs", Icon("\u{f0c92}", Color::Rgb(0x98, 0x76, 0xaa))),
    ("scala", Icon("\u{e737}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("sbt", Icon("\u{e737}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("dart", Icon("\u{e798}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("r", Icon("\u{f07d4}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("vue", Icon("\u{f0844}", Color::Rgb(0x6a, 0x87, 0x59))),
    ("svelte", Icon("\u{e697}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("graphql", Icon("\u{f0877}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("gql", Icon("\u{f0877}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("hcl", Icon("\u{f0af5}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("tf", Icon("\u{f0b01}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("tfvars", Icon("\u{f1062}", Color::Rgb(0x68, 0x97, 0xbb))),
    ("nix", Icon("\u{f1105}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("xml", Icon("\u{f05c0}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("plist", Icon("\u{f05c0}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("diff", Icon("\u{f0993}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("patch", Icon("\u{f0993}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("proto", Icon("\u{f1a0}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("gotmpl", Icon("\u{e627}", Color::Rgb(0x00, 0xad, 0xd8))),
    ("tmpl", Icon("\u{e627}", Color::Rgb(0x00, 0xad, 0xd8))),
    ("j2", Icon("\u{e66f}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("jinja", Icon("\u{e66f}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("ini", Icon("\u{f0bc2}", Color::Rgb(0x51, 0xa0, 0xcf))),
    ("cfg", Icon("\u{f0493}", Color::Rgb(0x68, 0x97, 0xbb))),
    (
        "properties",
        Icon("\u{f0b37}", Color::Rgb(0x6a, 0x87, 0x59)),
    ),
    ("nginx", Icon("\u{f0c13}", Color::Rgb(0x6a, 0x87, 0x59))),
    ("star", Icon("\u{e63a}", Color::Rgb(0xd1, 0x67, 0x5a))),
    ("bzl", Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59))),
    ("bazel", Icon("\u{e63a}", Color::Rgb(0x6a, 0x87, 0x59))),
    ("just", Icon("\u{f05b7}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("jsonnet", Icon("\u{f0af7}", Color::Rgb(0xff, 0xc6, 0x6d))),
    ("libsonnet", Icon("\u{f0af7}", Color::Rgb(0xff, 0xc6, 0x6d))),
    ("json5", Icon("\u{f0626}", Color::Rgb(0xcc, 0x78, 0x32))),
    ("env", Icon("\u{e691}", Color::Rgb(0x87, 0x93, 0x9a))),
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
