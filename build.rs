//! Compiles the grammars packed into `grammars/` (`make grammars`) for each `lang-*` feature
//! that is on. Their big tables were taken out of `parser.c` when they were packed and are
//! embedded compressed instead (`src/syntax/grammars.rs`, docs/compressed-grammars.md).

/// The parsers in `grammars/`: their `lang-*` feature and the folder holding their `parser.c`.
const GRAMMARS: [(&str, &str); 62] = [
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
    for (name, path) in GRAMMARS {
        let feature = format!("CARGO_FEATURE_LANG_{}", name.to_uppercase());
        if std::env::var_os(feature).is_none() {
            continue;
        }
        let folder = std::path::Path::new("grammars").join(path);
        println!("cargo:rerun-if-changed={}", folder.display());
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
