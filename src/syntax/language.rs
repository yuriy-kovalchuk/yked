//! The languages compiled in. Each is behind its `lang-*` Cargo feature, which also picks the
//! grammars `build.rs` compiles and `grammars.rs` hands out.
//!
//! Adding one: AGENTS.md section 6.4 (an entry in `grammars/grammars.toml`, `make grammars`, a
//! `lang-*` feature, a line in `build.rs` and in `grammars.rs`, an entry here).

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

/// The Helm language's name.
pub(super) const HELM: &str = "Helm";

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
        if is_helm_template(path)
            && let Some(helm) = languages.iter().find(|language| language.name == HELM)
        {
            return Some(*helm);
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

/// Which language a file is taken for.
#[derive(Clone, Copy, Default)]
pub enum LanguageChoice {
    /// The one its name tells.
    #[default]
    ByName,
    /// None: no colours.
    PlainText,
    /// This one, whatever its name.
    Chosen(Language),
}

impl LanguageChoice {
    /// Every choice there is, the languages by name.
    pub fn all() -> Vec<Self> {
        let mut languages = all();
        languages.sort_by_key(|language| language.name.to_lowercase());
        let chosen = languages.into_iter().map(Self::Chosen);
        [Self::ByName, Self::PlainText]
            .into_iter()
            .chain(chosen)
            .collect()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ByName => "Automatic (by the file's name)",
            Self::PlainText => "Plain text",
            Self::Chosen(language) => language.name,
        }
    }

    /// The language this is for the file at `path`.
    pub fn language(self, path: Option<&Path>) -> Option<Language> {
        match self {
            Self::ByName => Language::for_path(path?),
            Self::PlainText => None,
            Self::Chosen(language) => Some(language),
        }
    }
}

/// HIP's and CUDA's words for where a function or a variable lives. The C++ grammar takes them
/// for a type, and a built-in type after them for a name.
#[cfg(feature = "lang-cpp")]
const GPU_HIGHLIGHTS: &str = r#"
([(identifier) (type_identifier)] @keyword.modifier
  (#any-of? @keyword.modifier
    "__global__" "__device__" "__host__" "__shared__" "__constant__" "__managed__"))
((identifier) @type.builtin
  (#any-of? @type.builtin "void" "bool" "char" "int" "float" "double" "size_t"))
"#;

pub fn all() -> Vec<Language> {
    [
        #[cfg(feature = "lang-rust")]
        Language {
            name: "Rust",
            aliases: &[],
            extensions: &["rs"],
            names: &[],
            grammar: super::grammars::rust,
            highlights: &[include_str!(
                "../../grammars/rust/queries/rust/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-go")]
        Language {
            name: "Go",
            aliases: &["golang"],
            extensions: &["go"],
            names: &[],
            grammar: super::grammars::go,
            highlights: &[include_str!("../../grammars/go/queries/go/highlights.scm")],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-python")]
        Language {
            name: "Python",
            aliases: &["py"],
            extensions: &["py", "pyi"],
            names: &[],
            grammar: super::grammars::python,
            highlights: &[include_str!(
                "../../grammars/python/queries/python/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-javascript")]
        Language {
            name: "JavaScript",
            aliases: &["js"],
            extensions: &["js", "mjs", "cjs", "jsx"],
            names: &[],
            grammar: super::grammars::javascript,
            highlights: &[
                include_str!("../../grammars/javascript/queries/ecma/highlights.scm"),
                include_str!("../../grammars/javascript/queries/jsx/highlights.scm"),
                include_str!("../../grammars/javascript/queries/javascript/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-typescript")]
        Language {
            name: "TypeScript",
            aliases: &["ts"],
            extensions: &["ts", "mts", "cts"],
            names: &[],
            grammar: super::grammars::typescript,
            highlights: &[
                include_str!("../../grammars/typescript/queries/ecma/highlights.scm"),
                include_str!("../../grammars/typescript/queries/typescript/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-typescript")]
        Language {
            name: "TSX",
            aliases: &[],
            extensions: &["tsx"],
            names: &[],
            grammar: super::grammars::tsx,
            highlights: &[
                include_str!("../../grammars/typescript/queries/ecma/highlights.scm"),
                include_str!("../../grammars/typescript/queries/typescript/highlights.scm"),
                include_str!("../../grammars/typescript/queries/jsx/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-json")]
        Language {
            name: "JSON",
            aliases: &[],
            extensions: &["json"],
            names: &[],
            grammar: super::grammars::json,
            highlights: &[include_str!(
                "../../grammars/json/queries/json/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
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
            grammar: super::grammars::toml,
            highlights: &[include_str!(
                "../../grammars/toml/queries/toml/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-bash")]
        Language {
            name: "Bash",
            aliases: &["sh", "shell", "zsh"],
            extensions: &["sh", "bash", "env"],
            // LazyVim colours .env files as shell too
            names: &[".env"],
            grammar: super::grammars::bash,
            highlights: &[include_str!(
                "../../grammars/bash/queries/bash/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-yaml")]
        Language {
            name: "YAML",
            aliases: &[],
            extensions: &["yaml", "yml"],
            names: &[],
            grammar: super::grammars::yaml,
            highlights: &[include_str!("../../grammars/yaml/queries/highlights.scm")],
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
            grammar: super::grammars::markdown,
            highlights: &[include_str!(
                "../../grammars/markdown/queries/markdown/highlights.scm"
            )],
            injections: include_str!(
                "../../grammars/markdown/tree-sitter-markdown/queries/injections.scm"
            ),
            later_rules_win: true,
            comment: "<!-- %s -->",
        },
        // the text inside Markdown blocks (emphasis, `code`, links); only ever injected
        #[cfg(feature = "lang-markdown")]
        Language {
            name: "Markdown inline",
            aliases: &["markdown_inline"],
            extensions: &[],
            names: &[],
            grammar: super::grammars::markdown_inline,
            highlights: &[include_str!(
                "../../grammars/markdown/queries/markdown_inline/highlights.scm"
            )],
            injections: include_str!(
                "../../grammars/markdown/tree-sitter-markdown-inline/queries/injections.scm"
            ),
            later_rules_win: true,
            comment: "",
        },
        #[cfg(feature = "lang-html")]
        Language {
            name: "HTML",
            aliases: &[],
            extensions: &["html", "htm"],
            names: &[],
            grammar: super::grammars::html,
            highlights: &[
                include_str!("../../grammars/html/queries/html_tags/highlights.scm"),
                include_str!("../../grammars/html/queries/html/highlights.scm"),
            ],
            injections: include_str!("../../grammars/html/queries/injections.scm"),
            later_rules_win: true,
            comment: "<!-- %s -->",
        },
        #[cfg(feature = "lang-css")]
        Language {
            name: "CSS",
            aliases: &[],
            extensions: &["css"],
            names: &[],
            grammar: super::grammars::css,
            highlights: &[include_str!(
                "../../grammars/css/queries/css/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "/* %s */",
        },
        // Containerfile is Dockerfile's other name; one grammar covers both
        #[cfg(feature = "lang-dockerfile")]
        Language {
            name: "Dockerfile",
            aliases: &["dockerfile", "containerfile"],
            extensions: &["dockerfile"],
            names: &["dockerfile", "containerfile"],
            grammar: super::grammars::dockerfile,
            highlights: &[include_str!(
                "../../grammars/containerfile/queries/dockerfile/highlights.scm"
            )],
            injections: include_str!(
                "../../grammars/containerfile/queries/dockerfile/injections.scm"
            ),
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-make")]
        Language {
            name: "Make",
            aliases: &["make", "makefile"],
            extensions: &["mk", "mak"],
            names: &["makefile", "gnumakefile"],
            grammar: super::grammars::make,
            highlights: &[include_str!("../../grammars/make/queries/highlights.scm")],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-nim")]
        Language {
            name: "Nim",
            aliases: &[],
            extensions: &["nim", "nims", "nimble"],
            names: &[],
            grammar: super::grammars::nim,
            // nvim-treesitter's rules, as LazyVim shows Nim
            highlights: &[include_str!(
                "../../grammars/nim/queries/nim/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-c")]
        Language {
            name: "C",
            aliases: &[],
            extensions: &["c", "h"],
            names: &[],
            grammar: super::grammars::c,
            highlights: &[include_str!("../../grammars/c/queries/c/highlights.scm")],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-cpp")]
        Language {
            name: "C++",
            aliases: &["c++", "cxx"],
            extensions: &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "ino", "hip", "cu"],
            names: &[],
            grammar: super::grammars::cpp,
            highlights: &[
                include_str!("../../grammars/cpp/queries/c/highlights.scm"),
                include_str!("../../grammars/cpp/queries/cpp/highlights.scm"),
                GPU_HIGHLIGHTS,
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-csharp")]
        Language {
            name: "C#",
            aliases: &["csharp", "cs", "c#"],
            extensions: &["cs", "csx"],
            names: &[],
            grammar: super::grammars::c_sharp,
            highlights: &[include_str!(
                "../../grammars/c_sharp/queries/c_sharp/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-java")]
        Language {
            name: "Java",
            aliases: &[],
            extensions: &["java"],
            names: &[],
            grammar: super::grammars::java,
            highlights: &[include_str!(
                "../../grammars/java/queries/java/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-kotlin")]
        Language {
            name: "Kotlin",
            aliases: &["kt"],
            extensions: &["kt", "kts"],
            names: &[],
            grammar: super::grammars::kotlin,
            highlights: &[include_str!(
                "../../grammars/kotlin/queries/kotlin/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-php")]
        Language {
            name: "PHP",
            aliases: &[],
            extensions: &["php", "phtml"],
            names: &[],
            grammar: super::grammars::php,
            highlights: &[
                include_str!("../../grammars/php/queries/php_only/highlights.scm"),
                include_str!("../../grammars/php/queries/php/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-ruby")]
        Language {
            name: "Ruby",
            aliases: &["rb"],
            extensions: &["rb", "rake", "gemspec", "ru"],
            names: &["gemfile", "rakefile", "vagrantfile", "podfile", "brewfile"],
            grammar: super::grammars::ruby,
            highlights: &[include_str!(
                "../../grammars/ruby/queries/ruby/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-lua")]
        Language {
            name: "Lua",
            aliases: &[],
            extensions: &["lua"],
            names: &[],
            grammar: super::grammars::lua,
            highlights: &[include_str!(
                "../../grammars/lua/queries/lua/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "-- %s",
        },
        #[cfg(feature = "lang-scss")]
        Language {
            name: "SCSS",
            aliases: &[],
            extensions: &["scss"],
            names: &[],
            grammar: super::grammars::scss,
            highlights: &[
                include_str!("../../grammars/scss/queries/css/highlights.scm"),
                include_str!("../../grammars/scss/queries/scss/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-sql")]
        Language {
            name: "SQL",
            aliases: &[],
            extensions: &["sql"],
            names: &[],
            grammar: super::grammars::sql,
            highlights: &[include_str!(
                "../../grammars/sql/queries/sql/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "-- %s",
        },
        #[cfg(feature = "lang-cmake")]
        Language {
            name: "CMake",
            aliases: &[],
            extensions: &["cmake"],
            names: &["cmakelists.txt"],
            grammar: super::grammars::cmake,
            highlights: &[include_str!(
                "../../grammars/cmake/queries/cmake/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-zig")]
        Language {
            name: "Zig",
            aliases: &[],
            extensions: &["zig", "zon"],
            names: &[],
            grammar: super::grammars::zig,
            highlights: &[include_str!(
                "../../grammars/zig/queries/zig/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-elixir")]
        Language {
            name: "Elixir",
            aliases: &[],
            extensions: &["ex", "exs"],
            names: &[],
            grammar: super::grammars::elixir,
            highlights: &[include_str!(
                "../../grammars/elixir/queries/elixir/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-haskell")]
        Language {
            name: "Haskell",
            aliases: &["hs"],
            extensions: &["hs"],
            names: &[],
            grammar: super::grammars::haskell,
            highlights: &[include_str!(
                "../../grammars/haskell/queries/haskell/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "-- %s",
        },
        #[cfg(feature = "lang-scala")]
        Language {
            name: "Scala",
            aliases: &[],
            extensions: &["scala", "sc", "sbt"],
            names: &[],
            grammar: super::grammars::scala,
            highlights: &[include_str!(
                "../../grammars/scala/queries/scala/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-dart")]
        Language {
            name: "Dart",
            aliases: &[],
            extensions: &["dart"],
            names: &[],
            grammar: super::grammars::dart,
            highlights: &[include_str!(
                "../../grammars/dart/queries/dart/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-r")]
        Language {
            name: "R",
            aliases: &[],
            extensions: &["r", "R"],
            names: &[".rprofile"],
            grammar: super::grammars::r,
            highlights: &[include_str!("../../grammars/r/queries/r/highlights.scm")],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-vue")]
        Language {
            name: "Vue",
            aliases: &[],
            extensions: &["vue"],
            names: &[],
            grammar: super::grammars::vue,
            highlights: &[
                include_str!("../../grammars/vue/queries/html_tags/highlights.scm"),
                include_str!("../../grammars/vue/queries/vue/highlights.scm"),
            ],
            injections: concat!(
                include_str!("../../grammars/vue/queries/html_tags/injections.scm"),
                include_str!("../../grammars/vue/queries/vue/injections.scm"),
            ),
            later_rules_win: true,
            comment: "<!-- %s -->",
        },
        #[cfg(feature = "lang-svelte")]
        Language {
            name: "Svelte",
            aliases: &[],
            extensions: &["svelte"],
            names: &[],
            grammar: super::grammars::svelte,
            highlights: &[
                include_str!("../../grammars/svelte/queries/html_tags/highlights.scm"),
                include_str!("../../grammars/svelte/queries/html/highlights.scm"),
                include_str!("../../grammars/svelte/queries/svelte/highlights.scm"),
            ],
            injections: concat!(
                include_str!("../../grammars/svelte/queries/html_tags/injections.scm"),
                include_str!("../../grammars/svelte/queries/svelte/injections.scm"),
            ),
            later_rules_win: true,
            comment: "<!-- %s -->",
        },
        #[cfg(feature = "lang-graphql")]
        Language {
            name: "GraphQL",
            aliases: &["gql"],
            extensions: &["graphql", "gql", "graphqls"],
            names: &[],
            grammar: super::grammars::graphql,
            highlights: &[include_str!(
                "../../grammars/graphql/queries/graphql/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-terraform")]
        Language {
            name: "HCL",
            aliases: &[],
            extensions: &["hcl"],
            names: &[],
            grammar: super::grammars::hcl,
            highlights: &[include_str!(
                "../../grammars/hcl/queries/hcl/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-terraform")]
        Language {
            name: "Terraform",
            aliases: &["tf"],
            extensions: &["tf", "tfvars"],
            names: &[],
            grammar: super::grammars::terraform,
            highlights: &[
                include_str!("../../grammars/hcl/queries/hcl/highlights.scm"),
                include_str!("../../grammars/hcl/queries/terraform/highlights.scm"),
            ],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-nix")]
        Language {
            name: "Nix",
            aliases: &[],
            extensions: &["nix"],
            names: &[],
            grammar: super::grammars::nix,
            highlights: &[include_str!(
                "../../grammars/nix/queries/nix/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-xml")]
        Language {
            name: "XML",
            aliases: &[],
            extensions: &[
                "xml", "xsd", "xsl", "xslt", "svg", "plist", "csproj", "xaml",
            ],
            names: &[],
            grammar: super::grammars::xml,
            highlights: &[include_str!(
                "../../grammars/xml/queries/xml/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "<!-- %s -->",
        },
        #[cfg(feature = "lang-diff")]
        Language {
            name: "Diff",
            aliases: &["patch"],
            extensions: &["diff", "patch"],
            names: &[],
            grammar: super::grammars::diff,
            highlights: &[include_str!(
                "../../grammars/diff/queries/diff/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "",
        },
        #[cfg(feature = "lang-protobuf")]
        Language {
            name: "Protobuf",
            aliases: &["proto"],
            extensions: &["proto"],
            names: &[],
            grammar: super::grammars::proto,
            highlights: &[include_str!(
                "../../grammars/proto/queries/proto/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-gotmpl")]
        Language {
            name: "Go template",
            aliases: &["gotmpl", "gotemplate"],
            extensions: &["gotmpl", "tmpl", "tpl"],
            names: &[],
            grammar: super::grammars::gotmpl,
            highlights: &[include_str!(
                "../../grammars/gotmpl/queries/gotmpl/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "{{/* %s */}}",
        },
        // a chart's templates: YAML around Go templates (`is_helm_template`)
        #[cfg(feature = "lang-gotmpl")]
        Language {
            name: HELM,
            aliases: &[],
            extensions: &[],
            names: &[],
            grammar: super::grammars::helm,
            highlights: &[
                include_str!("../../grammars/gotmpl/queries/gotmpl/highlights.scm"),
                include_str!("../../grammars/gotmpl/queries/helm/highlights.scm"),
            ],
            injections: include_str!("../../grammars/gotmpl/queries/helm/injections.scm"),
            later_rules_win: true,
            comment: "{{/* %s */}}",
        },
        #[cfg(feature = "lang-jinja")]
        Language {
            name: "Jinja",
            aliases: &["jinja2"],
            extensions: &["j2", "jinja", "jinja2"],
            names: &[],
            grammar: super::grammars::jinja,
            highlights: &[
                include_str!("../../grammars/jinja/queries/jinja_inline/highlights.scm"),
                include_str!("../../grammars/jinja/queries/jinja/highlights.scm"),
            ],
            injections: concat!(include_str!(
                "../../grammars/jinja/queries/jinja/injections.scm"
            ),),
            later_rules_win: true,
            comment: "{# %s #}",
        },
        #[cfg(feature = "lang-jinja")]
        Language {
            name: "Jinja inline",
            aliases: &["jinja_inline"],
            extensions: &[],
            names: &[],
            grammar: super::grammars::jinja_inline,
            highlights: &[include_str!(
                "../../grammars/jinja/queries/jinja_inline/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "",
        },
        #[cfg(feature = "lang-ini")]
        Language {
            name: "INI",
            aliases: &["dosini"],
            extensions: &["ini", "cfg"],
            names: &[],
            grammar: super::grammars::ini,
            highlights: &[include_str!(
                "../../grammars/ini/queries/ini/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "; %s",
        },
        #[cfg(feature = "lang-properties")]
        Language {
            name: "Properties",
            aliases: &[],
            extensions: &["properties"],
            names: &[],
            grammar: super::grammars::properties,
            highlights: &[include_str!(
                "../../grammars/properties/queries/properties/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-sshconfig")]
        Language {
            name: "SSH config",
            aliases: &["ssh_config", "sshconfig"],
            extensions: &[],
            names: &["ssh_config", "sshd_config"],
            grammar: super::grammars::ssh_config,
            highlights: &[include_str!(
                "../../grammars/ssh_config/queries/ssh_config/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-git")]
        Language {
            name: "Git config",
            aliases: &["git_config", "gitconfig"],
            extensions: &["gitconfig"],
            names: &[".gitconfig", ".gitmodules"],
            grammar: super::grammars::git_config,
            highlights: &[include_str!(
                "../../grammars/git_config/queries/git_config/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-git")]
        Language {
            name: "Git commit",
            aliases: &["gitcommit"],
            extensions: &[],
            names: &["commit_editmsg", "tag_editmsg", "merge_msg"],
            grammar: super::grammars::gitcommit,
            highlights: &[include_str!(
                "../../grammars/gitcommit/queries/gitcommit/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-git")]
        Language {
            name: "Git ignore",
            aliases: &["gitignore"],
            extensions: &[],
            names: &[".gitignore", ".dockerignore", ".ignore"],
            grammar: super::grammars::gitignore,
            highlights: &[include_str!(
                "../../grammars/gitignore/queries/gitignore/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-git")]
        Language {
            name: "Git attributes",
            aliases: &["gitattributes"],
            extensions: &[],
            names: &[".gitattributes"],
            grammar: super::grammars::gitattributes,
            highlights: &[include_str!(
                "../../grammars/gitattributes/queries/gitattributes/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-git")]
        Language {
            name: "Git rebase",
            aliases: &["git_rebase", "gitrebase"],
            extensions: &[],
            names: &["git-rebase-todo"],
            grammar: super::grammars::git_rebase,
            highlights: &[include_str!(
                "../../grammars/git_rebase/queries/git_rebase/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-nginx")]
        Language {
            name: "nginx",
            aliases: &[],
            extensions: &["nginx"],
            names: &["nginx.conf"],
            grammar: super::grammars::nginx,
            highlights: &[include_str!(
                "../../grammars/nginx/queries/nginx/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-starlark")]
        Language {
            name: "Starlark",
            aliases: &["bazel", "bzl"],
            extensions: &["star", "bzl", "bazel"],
            names: &["build.bazel", "workspace.bazel", "module.bazel", "tiltfile"],
            grammar: super::grammars::starlark,
            highlights: &[include_str!(
                "../../grammars/starlark/queries/starlark/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-just")]
        Language {
            name: "Just",
            aliases: &[],
            extensions: &["just"],
            names: &["justfile", ".justfile"],
            grammar: super::grammars::just,
            highlights: &[include_str!(
                "../../grammars/just/queries/just/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-hyprlang")]
        Language {
            name: "Hyprlang",
            aliases: &["hypr"],
            extensions: &[],
            names: &[
                "hyprland.conf",
                "hyprlock.conf",
                "hypridle.conf",
                "hyprpaper.conf",
            ],
            grammar: super::grammars::hyprlang,
            highlights: &[include_str!(
                "../../grammars/hyprlang/queries/hyprlang/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-editorconfig")]
        Language {
            name: "EditorConfig",
            aliases: &[],
            extensions: &[],
            names: &[".editorconfig"],
            grammar: super::grammars::editorconfig,
            highlights: &[include_str!(
                "../../grammars/editorconfig/queries/editorconfig/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
        #[cfg(feature = "lang-jsonnet")]
        Language {
            name: "Jsonnet",
            aliases: &[],
            extensions: &["jsonnet", "libsonnet"],
            names: &[],
            grammar: super::grammars::jsonnet,
            highlights: &[include_str!(
                "../../grammars/jsonnet/queries/jsonnet/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-json5")]
        Language {
            name: "JSON5",
            aliases: &[],
            extensions: &["json5"],
            names: &[],
            grammar: super::grammars::json5,
            highlights: &[include_str!(
                "../../grammars/json5/queries/json5/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "// %s",
        },
        #[cfg(feature = "lang-requirements")]
        Language {
            name: "pip requirements",
            aliases: &["requirements"],
            extensions: &[],
            names: &[
                "requirements.txt",
                "requirements-dev.txt",
                "constraints.txt",
            ],
            grammar: super::grammars::requirements,
            highlights: &[include_str!(
                "../../grammars/requirements/queries/requirements/highlights.scm"
            )],
            injections: "",
            later_rules_win: true,
            comment: "# %s",
        },
    ]
    .into()
}

/// Whether `path` is a template of a Helm chart (a file in the `templates` folder beside a
/// `Chart.yaml`) or a helmfile, as LazyVim's Helm extra tells them; the `Chart.yaml` keeps
/// other tools' `templates` folders out.
fn is_helm_template(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let ends_with = |endings: &[&str]| endings.iter().any(|ending| name.ends_with(ending));
    if name.starts_with("helmfile") {
        return ends_with(&[".yaml", ".yml", ".yaml.gotmpl", ".yml.gotmpl"]);
    }
    if !ends_with(&[".yaml", ".yml", ".tpl", ".txt"]) {
        return false;
    }
    // a file opened by a relative path may be in a chart above the current folder
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.ancestors()
        .skip(1)
        .filter(|folder| folder.ends_with("templates"))
        .any(|folder| folder.with_file_name("Chart.yaml").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(path: &str) -> Option<&'static str> {
        Language::for_path(Path::new(path)).map(|language| language.name)
    }

    #[test]
    #[cfg(all(feature = "lang-gotmpl", feature = "lang-yaml"))]
    fn a_charts_templates_are_helm() {
        let dir = crate::testing::TempDir::new("helm-chart");
        std::fs::create_dir_all(dir.join("app/templates/tests")).unwrap();
        std::fs::write(dir.join("app/Chart.yaml"), "name: app\n").unwrap();
        let of = |name: &str| named(dir.join(name).to_str().unwrap());
        for name in [
            "pvc.yaml",
            "a.yml",
            "_helpers.tpl",
            "NOTES.txt",
            "tests/a.yaml",
        ] {
            assert_eq!(of(&format!("app/templates/{name}")), Some("Helm"), "{name}");
        }
        assert_eq!(of("app/values.yaml"), Some("YAML"));
        assert_eq!(of("app/templates/a.json"), named("a.json"));
        // another tool's templates
        assert_eq!(of("other/templates/a.yaml"), Some("YAML"));
        assert_eq!(of("other/templates/a.txt"), None);
        assert_eq!(named("helmfile.yaml"), Some("Helm"));
        assert_eq!(named("helmfile.d.yaml.gotmpl"), Some("Helm"));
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
