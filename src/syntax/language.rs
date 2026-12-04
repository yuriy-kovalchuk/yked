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
    /// The language for a file, by its extension.
    pub fn for_path(path: &Path) -> Option<Language> {
        let extension = path.extension()?.to_str()?;
        all()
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
            extensions: &["toml"],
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
            grammar: || tree_sitter_css::LANGUAGE.into(),
            highlights: &[tree_sitter_css::HIGHLIGHTS_QUERY],
            injections: "",
            later_rules_win: false,
            comment: "/* %s */",
        },
    ]
    .into()
}
