//! The languages compiled in. Each is behind its `lang-*` Cargo feature; this list is the only
//! place those features appear.
//!
//! Adding one: a `tree-sitter-*` optional dependency, a `lang-*` feature, an entry here.

use std::path::Path;

#[derive(Clone, Copy)]
pub struct Language {
    pub name: &'static str,
    /// Other names it goes by after a Markdown code fence or in injection rules (`js`, `sh`).
    aliases: &'static [&'static str],
    extensions: &'static [&'static str],
    /// Whole file names, lowercased, for files with no extension (`Makefile`, `Dockerfile`) or an
    /// extension another language claims (`Cargo.lock`). Checked before the extension.
    names: &'static [&'static str],
    pub grammar: fn() -> tree_sitter::Language,
    /// Highlight rules, joined in order (TypeScript builds on JavaScript's).
    pub highlights: &'static [&'static str],
    /// Rules for parts written in another language (`<script>` in HTML); empty if none.
    pub injections: &'static str,
    /// When two rules match the same text, whether the later one wins. Grammars written for
    /// Neovim expect this; the others expect the first rule to win, as tree-sitter's tools do.
    pub later_rules_win: bool,
    /// How `gc` comments a line out, as Neovim's 'commentstring': the text around `%s`
    /// (`// %s`); empty when the language has no comments.
    pub comment: &'static str,
}

impl Language {
    /// The language for a file, by its whole name first, then by its extension.
    pub fn for_path(path: &Path) -> Option<Language> {
        let languages = all();
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let name = name.to_lowercase();
            if let Some(language) = languages
                .iter()
                .find(|language| language.names.contains(&name.as_str()))
            {
                return Some(*language);
            }
        }
        let extension = path.extension()?.to_str()?;
        languages
            .into_iter()
            .find(|language| language.extensions.contains(&extension))
    }

    /// The language a code fence names (`rust`, `sh`), if yked knows it.
    pub fn named(name: &str) -> Option<Language> {
        all().into_iter().find(|language| language.is_called(name))
    }

    /// Whether a code fence or injection rule naming `name` means this language: by name,
    /// alias or extension, ignoring case.
    pub fn is_called(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase();
        self.name.to_lowercase() == name
            || self.aliases.contains(&name.as_str())
            || self.extensions.contains(&name.as_str())
    }
}

pub fn all() -> Vec<Language> {
    [
        #[cfg(feature = "lang-rust")]
        Language {
            name: "Rust",
            aliases: &[],
            extensions: &["rs"],
            names: &[],
            grammar: || tree_sitter_rust::LANGUAGE.into(),
            highlights: &[tree_sitter_rust::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "// %s",
        },
        #[cfg(feature = "lang-go")]
        Language {
            name: "Go",
            aliases: &["golang"],
            extensions: &["go"],
            names: &[],
            grammar: || tree_sitter_go::LANGUAGE.into(),
            highlights: &[tree_sitter_go::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "// %s",
        },
        #[cfg(feature = "lang-python")]
        Language {
            name: "Python",
            aliases: &["py"],
            extensions: &["py", "pyi"],
            names: &[],
            grammar: || tree_sitter_python::LANGUAGE.into(),
            highlights: &[tree_sitter_python::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "# %s",
        },
        #[cfg(feature = "lang-javascript")]
        Language {
            name: "JavaScript",
            aliases: &["js"],
            extensions: &["js", "mjs", "cjs", "jsx"],
            names: &[],
            grammar: || tree_sitter_javascript::LANGUAGE.into(),
            highlights: &[
                tree_sitter_javascript::HIGHLIGHT_QUERY,
                tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
            ],
            injections: "",
            later_rules_win: false,
            comment: "// %s",
        },
        #[cfg(feature = "lang-typescript")]
        Language {
            name: "TypeScript",
            aliases: &["ts"],
            extensions: &["ts", "mts", "cts"],
            names: &[],
            grammar: || tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            highlights: &[
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
                tree_sitter_javascript::HIGHLIGHT_QUERY,
            ],
            injections: "",
            later_rules_win: false,
            comment: "// %s",
        },
        #[cfg(feature = "lang-typescript")]
        Language {
            name: "TSX",
            aliases: &[],
            extensions: &["tsx"],
            names: &[],
            grammar: || tree_sitter_typescript::LANGUAGE_TSX.into(),
            highlights: &[
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
                tree_sitter_javascript::HIGHLIGHT_QUERY,
                tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
            ],
            injections: "",
            later_rules_win: false,
            comment: "// %s",
        },
        #[cfg(feature = "lang-json")]
        Language {
            name: "JSON",
            aliases: &[],
            extensions: &["json"],
            names: &[],
            grammar: || tree_sitter_json::LANGUAGE.into(),
            highlights: &[tree_sitter_json::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "",
        },
        #[cfg(feature = "lang-toml")]
        Language {
            name: "TOML",
            aliases: &[],
            // `yarn.lock` and `Gemfile.lock` are not TOML, so lock files are named, not taken by
            // their extension
            extensions: &["toml"],
            names: &["cargo.lock", "poetry.lock", "uv.lock"],
            grammar: || tree_sitter_toml_ng::LANGUAGE.into(),
            highlights: &[tree_sitter_toml_ng::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "# %s",
        },
        #[cfg(feature = "lang-bash")]
        Language {
            name: "Bash",
            aliases: &["sh", "shell", "zsh"],
            extensions: &["sh", "bash"],
            names: &[],
            grammar: || tree_sitter_bash::LANGUAGE.into(),
            highlights: &[tree_sitter_bash::HIGHLIGHT_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "# %s",
        },
        #[cfg(feature = "lang-yaml")]
        Language {
            name: "YAML",
            aliases: &[],
            extensions: &["yaml", "yml"],
            names: &[],
            grammar: || tree_sitter_yaml::LANGUAGE.into(),
            highlights: &[tree_sitter_yaml::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-markdown")]
        Language {
            name: "Markdown",
            aliases: &["md"],
            extensions: &["md", "markdown"],
            names: &[],
            grammar: || tree_sitter_md::LANGUAGE.into(),
            highlights: &[tree_sitter_md::HIGHLIGHT_QUERY_BLOCK],
            injections: tree_sitter_md::INJECTION_QUERY_BLOCK,
            later_rules_win: false,
            comment: "<!-- %s -->",
        },
        // the text inside Markdown blocks (emphasis, `code`, links); only ever injected
        #[cfg(feature = "lang-markdown")]
        Language {
            name: "Markdown inline",
            aliases: &["markdown_inline"],
            extensions: &[],
            names: &[],
            grammar: || tree_sitter_md::INLINE_LANGUAGE.into(),
            highlights: &[tree_sitter_md::HIGHLIGHT_QUERY_INLINE],
            injections: tree_sitter_md::INJECTION_QUERY_INLINE,
            later_rules_win: false,
            comment: "",
        },
        #[cfg(feature = "lang-html")]
        Language {
            name: "HTML",
            aliases: &[],
            extensions: &["html", "htm"],
            names: &[],
            grammar: || tree_sitter_html::LANGUAGE.into(),
            highlights: &[tree_sitter_html::HIGHLIGHTS_QUERY],
            injections: tree_sitter_html::INJECTIONS_QUERY,
            later_rules_win: false,
            comment: "<!-- %s -->",
        },
        #[cfg(feature = "lang-css")]
        Language {
            name: "CSS",
            aliases: &[],
            extensions: &["css"],
            names: &[],
            grammar: || tree_sitter_css::LANGUAGE.into(),
            highlights: &[tree_sitter_css::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "/* %s */",
        },
        // Containerfile is Dockerfile's other name; one grammar covers both
        #[cfg(feature = "lang-dockerfile")]
        Language {
            name: "Dockerfile",
            aliases: &["dockerfile", "containerfile"],
            extensions: &["dockerfile"],
            names: &["dockerfile", "containerfile"],
            grammar: || tree_sitter_containerfile::LANGUAGE.into(),
            highlights: &[tree_sitter_containerfile::HIGHLIGHTS_QUERY],
            injections: tree_sitter_containerfile::INJECTIONS_QUERY,
            later_rules_win: false,
            comment: "# %s",
        },
        #[cfg(feature = "lang-make")]
        Language {
            name: "Make",
            aliases: &["make", "makefile"],
            extensions: &["mk", "mak"],
            names: &["makefile", "gnumakefile"],
            grammar: || tree_sitter_make::LANGUAGE.into(),
            highlights: &[tree_sitter_make::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "# %s",
        },
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(path: &str) -> Option<&'static str> {
        Language::for_path(Path::new(path)).map(|language| language.name)
    }

    #[test]
    fn a_whole_file_name_picks_the_language() {
        assert_eq!(named("Makefile"), Some("Make"));
        assert_eq!(named("GNUmakefile"), Some("Make"));
        assert_eq!(named("Dockerfile"), Some("Dockerfile"));
        assert_eq!(named("containerfile"), Some("Dockerfile"));
        assert_eq!(named("notes"), None);
    }

    #[test]
    fn only_the_toml_lock_files_are_toml() {
        assert_eq!(named("Cargo.lock"), Some("TOML"));
        assert_eq!(named("poetry.lock"), Some("TOML"));
        // yarn.lock and Gemfile.lock are other formats
        assert_eq!(named("yarn.lock"), None);
        assert_eq!(named("Gemfile.lock"), None);
    }

    #[test]
    fn an_extension_still_picks_the_language() {
        assert_eq!(named("main.rs"), Some("Rust"));
        assert_eq!(named("rules.mk"), Some("Make"));
        assert_eq!(named("app.dockerfile"), Some("Dockerfile"));
    }
}
