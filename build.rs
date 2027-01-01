//! Compiles the grammars packed into `grammars/` (`make grammars`) for each `lang-*` feature
//! that is on. Their big tables were taken out of `parser.c` when they were packed and are
//! embedded compressed instead (`src/syntax/grammars.rs`, docs/compressed-grammars.md).
//! Also embeds every theme file in `themes/` (`src/ui/palettes.rs` reads them).

/// The parsers in `grammars/`: their `lang-*` feature and the folder holding their `parser.c`.
const GRAMMARS: [(&str, &str); 63] = [
    ("rust", "rust/src"),
    ("go", "go/src"),
    ("python", "python/src"),
    ("javascript", "javascript/src"),
    ("typescript", "typescript/typescript/src"),
    ("typescript", "typescript/tsx/src"),
    ("json", "json/src"),
    ("toml", "toml/src"),
    ("bash", "bash/src"),
    ("yaml", "yaml/src"),
    ("markdown", "markdown/tree-sitter-markdown/src"),
    ("markdown", "markdown/tree-sitter-markdown-inline/src"),
    ("html", "html/src"),
    ("css", "css/src"),
    ("dockerfile", "containerfile/src"),
    ("make", "make/src"),
    ("nim", "nim/src"),
    ("c", "c/src"),
    ("cpp", "cpp/src"),
    ("csharp", "c_sharp/src"),
    ("java", "java/src"),
    ("kotlin", "kotlin/src"),
    ("php", "php/php/src"),
    ("ruby", "ruby/src"),
    ("lua", "lua/src"),
    ("scss", "scss/src"),
    ("sql", "sql/src"),
    ("cmake", "cmake/src"),
    ("zig", "zig/src"),
    ("elixir", "elixir/src"),
    ("haskell", "haskell/src"),
    ("scala", "scala/src"),
    ("dart", "dart/src"),
    ("r", "r/src"),
    ("vue", "vue/src"),
    ("svelte", "svelte/src"),
    ("graphql", "graphql/src"),
    ("terraform", "hcl/src"),
    ("terraform", "hcl/dialects/terraform/src"),
    ("nix", "nix/src"),
    ("xml", "xml/xml/src"),
    ("diff", "diff/src"),
    ("protobuf", "proto/src"),
    ("gotmpl", "gotmpl/src"),
    ("gotmpl", "gotmpl/dialects/helm/src"),
    ("jinja", "jinja/tree-sitter-jinja/src"),
    ("jinja", "jinja/tree-sitter-jinja_inline/src"),
    ("ini", "ini/src"),
    ("properties", "properties/src"),
    ("sshconfig", "ssh_config/src"),
    ("git", "git_config/src"),
    ("git", "gitcommit/src"),
    ("git", "gitignore/src"),
    ("git", "gitattributes/src"),
    ("git", "git_rebase/src"),
    ("nginx", "nginx/src"),
    ("starlark", "starlark/src"),
    ("just", "just/src"),
    ("hyprlang", "hyprlang/src"),
    ("editorconfig", "editorconfig/src"),
    ("jsonnet", "jsonnet/src"),
    ("json5", "json5/src"),
    ("requirements", "requirements/src"),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    embed_themes();
    for (name, path) in GRAMMARS {
        let feature = format!("CARGO_FEATURE_LANG_{}", name.to_uppercase());
        if std::env::var_os(feature).is_none() {
            continue;
        }
        let folder = std::path::Path::new("grammars").join(path);
        // all of the grammar: a scanner can include files beside `src` too
        let grammar = path.split('/').next().unwrap();
        println!("cargo:rerun-if-changed=grammars/{grammar}");
        let mut build = cc::Build::new();
        build
            .std("c11")
            .include(&folder)
            .file(folder.join("parser.c"))
            // generated and third-party code: its warnings are not yked's to fix
            .warnings(false);
        let scanner = folder.join("scanner.c");
        if scanner.exists() {
            build.file(scanner);
        }
        build.compile(&format!("grammar-{}", path.replace('/', "-")));
    }
}

/// Writes `themes.rs` into `OUT_DIR`: `THEME_FILES`, every `themes/*.toml` as its name (the
/// file name without `.toml`) and its text. Graphite, the default, comes first; the rest by name.
fn embed_themes() {
    println!("cargo:rerun-if-changed=themes");
    let folder = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("themes");
    let mut themes: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(&folder)
        .expect("the themes/ folder")
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .map(|path| {
            (
                path.file_stem().unwrap().to_string_lossy().into_owned(),
                path,
            )
        })
        .collect();
    themes.sort_by_key(|(name, _)| (name != "graphite", name.clone()));
    let mut code = format!(
        "pub const THEME_FILES: [(&str, &str); {}] = [\n",
        themes.len()
    );
    for (name, path) in &themes {
        code += &format!(
            "    ({name:?}, include_str!({:?})),\n",
            path.display().to_string()
        );
    }
    code += "];\n";
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("themes.rs");
    std::fs::write(out, code).unwrap();
}
