//! The grammars compiled from `grammars/` by `build.rs`. Their big tables were taken out of
//! `parser.c` when they were packed (`make grammars`) and are embedded here compressed with
//! zstd, in a tenth of the room or less; they are filled in the first time the language is used
//! (docs/compressed-grammars.md).

use std::ffi::c_ulong;
use std::sync::Once;

/// Where one of a grammar's tables lives: the list the packing appended to its `parser.c`,
/// in the order the tables are packed in.
#[repr(C)]
struct Table {
    data: *mut u8,
    len: c_ulong,
}

/// `pub fn $name() -> tree_sitter::Language` for the parser packed in `grammars/$path`, whose
/// `parser.c` names it `$lang` (`tree_sitter_$lang`, `yked_tables_$lang`); `build.rs` compiles
/// it when `$feature` is on.
macro_rules! grammar {
    ($feature:literal, $name:ident, $path:literal,
     $language:ident, $tables:ident, $count:ident) => {
        #[cfg(feature = $feature)]
        pub fn $name() -> tree_sitter::Language {
            unsafe extern "C" {
                fn $language() -> *const ();
                static $tables: Table;
                static $count: c_ulong;
            }
            const PACKED: &[u8] = include_bytes!(concat!("../../grammars/", $path, "/tables.zst"));
            static FILLED: Once = Once::new();
            FILLED.call_once(|| {
                // SAFETY: the list and its length come from the same packed parser.c; the
                // tables are written once, here, before the language is handed out, and only
                // read after
                let tables =
                    unsafe { std::slice::from_raw_parts(&raw const $tables, $count as usize) };
                unsafe { fill(&unpack(PACKED), tables) };
            });
            // SAFETY: it returns the grammar's static TSLanguage, now complete
            unsafe { tree_sitter_language::LanguageFn::from_raw($language) }.into()
        }
    };
}

grammar!(
    "lang-rust",
    rust,
    "rust/src",
    tree_sitter_rust,
    yked_tables_rust,
    yked_tables_rust_count
);
grammar!(
    "lang-go",
    go,
    "go/src",
    tree_sitter_go,
    yked_tables_go,
    yked_tables_go_count
);
grammar!(
    "lang-python",
    python,
    "python/src",
    tree_sitter_python,
    yked_tables_python,
    yked_tables_python_count
);
grammar!(
    "lang-javascript",
    javascript,
    "javascript/src",
    tree_sitter_javascript,
    yked_tables_javascript,
    yked_tables_javascript_count
);
grammar!(
    "lang-typescript",
    typescript,
    "typescript/typescript/src",
    tree_sitter_typescript,
    yked_tables_typescript,
    yked_tables_typescript_count
);
grammar!(
    "lang-typescript",
    tsx,
    "typescript/tsx/src",
    tree_sitter_tsx,
    yked_tables_tsx,
    yked_tables_tsx_count
);
grammar!(
    "lang-json",
    json,
    "json/src",
    tree_sitter_json,
    yked_tables_json,
    yked_tables_json_count
);
grammar!(
    "lang-toml",
    toml,
    "toml/src",
    tree_sitter_toml,
    yked_tables_toml,
    yked_tables_toml_count
);
grammar!(
    "lang-bash",
    bash,
    "bash/src",
    tree_sitter_bash,
    yked_tables_bash,
    yked_tables_bash_count
);
grammar!(
    "lang-yaml",
    yaml,
    "yaml/src",
    tree_sitter_yaml,
    yked_tables_yaml,
    yked_tables_yaml_count
);
grammar!(
    "lang-markdown",
    markdown,
    "markdown/tree-sitter-markdown/src",
    tree_sitter_markdown,
    yked_tables_markdown,
    yked_tables_markdown_count
);
grammar!(
    "lang-markdown",
    markdown_inline,
    "markdown/tree-sitter-markdown-inline/src",
    tree_sitter_markdown_inline,
    yked_tables_markdown_inline,
    yked_tables_markdown_inline_count
);
grammar!(
    "lang-html",
    html,
    "html/src",
    tree_sitter_html,
    yked_tables_html,
    yked_tables_html_count
);
grammar!(
    "lang-css",
    css,
    "css/src",
    tree_sitter_css,
    yked_tables_css,
    yked_tables_css_count
);
grammar!(
    "lang-dockerfile",
    dockerfile,
    "containerfile/src",
    tree_sitter_dockerfile,
    yked_tables_dockerfile,
    yked_tables_dockerfile_count
);
grammar!(
    "lang-make",
    make,
    "make/src",
    tree_sitter_make,
    yked_tables_make,
    yked_tables_make_count
);
grammar!(
    "lang-nim",
    nim,
    "nim/src",
    tree_sitter_nim,
    yked_tables_nim,
    yked_tables_nim_count
);
grammar!(
    "lang-c",
    c,
    "c/src",
    tree_sitter_c,
    yked_tables_c,
    yked_tables_c_count
);
grammar!(
    "lang-cpp",
    cpp,
    "cpp/src",
    tree_sitter_cpp,
    yked_tables_cpp,
    yked_tables_cpp_count
);
grammar!(
    "lang-csharp",
    c_sharp,
    "c_sharp/src",
    tree_sitter_c_sharp,
    yked_tables_c_sharp,
    yked_tables_c_sharp_count
);
grammar!(
    "lang-java",
    java,
    "java/src",
    tree_sitter_java,
    yked_tables_java,
    yked_tables_java_count
);
grammar!(
    "lang-kotlin",
    kotlin,
    "kotlin/src",
    tree_sitter_kotlin,
    yked_tables_kotlin,
    yked_tables_kotlin_count
);
grammar!(
    "lang-php",
    php,
    "php/php/src",
    tree_sitter_php,
    yked_tables_php,
    yked_tables_php_count
);
grammar!(
    "lang-ruby",
    ruby,
    "ruby/src",
    tree_sitter_ruby,
    yked_tables_ruby,
    yked_tables_ruby_count
);
grammar!(
    "lang-lua",
    lua,
    "lua/src",
    tree_sitter_lua,
    yked_tables_lua,
    yked_tables_lua_count
);
grammar!(
    "lang-scss",
    scss,
    "scss/src",
    tree_sitter_scss,
    yked_tables_scss,
    yked_tables_scss_count
);
grammar!(
    "lang-sql",
    sql,
    "sql/src",
    tree_sitter_sql,
    yked_tables_sql,
    yked_tables_sql_count
);
grammar!(
    "lang-cmake",
    cmake,
    "cmake/src",
    tree_sitter_cmake,
    yked_tables_cmake,
    yked_tables_cmake_count
);
grammar!(
    "lang-zig",
    zig,
    "zig/src",
    tree_sitter_zig,
    yked_tables_zig,
    yked_tables_zig_count
);
grammar!(
    "lang-elixir",
    elixir,
    "elixir/src",
    tree_sitter_elixir,
    yked_tables_elixir,
    yked_tables_elixir_count
);
grammar!(
    "lang-haskell",
    haskell,
    "haskell/src",
    tree_sitter_haskell,
    yked_tables_haskell,
    yked_tables_haskell_count
);
grammar!(
    "lang-scala",
    scala,
    "scala/src",
    tree_sitter_scala,
    yked_tables_scala,
    yked_tables_scala_count
);
grammar!(
    "lang-dart",
    dart,
    "dart/src",
    tree_sitter_dart,
    yked_tables_dart,
    yked_tables_dart_count
);
grammar!(
    "lang-r",
    r,
    "r/src",
    tree_sitter_r,
    yked_tables_r,
    yked_tables_r_count
);
grammar!(
    "lang-vue",
    vue,
    "vue/src",
    tree_sitter_vue,
    yked_tables_vue,
    yked_tables_vue_count
);
grammar!(
    "lang-svelte",
    svelte,
    "svelte/src",
    tree_sitter_svelte,
    yked_tables_svelte,
    yked_tables_svelte_count
);
grammar!(
    "lang-graphql",
    graphql,
    "graphql/src",
    tree_sitter_graphql,
    yked_tables_graphql,
    yked_tables_graphql_count
);
grammar!(
    "lang-terraform",
    hcl,
    "hcl/src",
    tree_sitter_hcl,
    yked_tables_hcl,
    yked_tables_hcl_count
);
grammar!(
    "lang-terraform",
    terraform,
    "hcl/dialects/terraform/src",
    tree_sitter_terraform,
    yked_tables_terraform,
    yked_tables_terraform_count
);
grammar!(
    "lang-nix",
    nix,
    "nix/src",
    tree_sitter_nix,
    yked_tables_nix,
    yked_tables_nix_count
);
grammar!(
    "lang-xml",
    xml,
    "xml/xml/src",
    tree_sitter_xml,
    yked_tables_xml,
    yked_tables_xml_count
);
grammar!(
    "lang-diff",
    diff,
    "diff/src",
    tree_sitter_diff,
    yked_tables_diff,
    yked_tables_diff_count
);
grammar!(
    "lang-protobuf",
    proto,
    "proto/src",
    tree_sitter_proto,
    yked_tables_proto,
    yked_tables_proto_count
);
grammar!(
    "lang-gotmpl",
    gotmpl,
    "gotmpl/src",
    tree_sitter_gotmpl,
    yked_tables_gotmpl,
    yked_tables_gotmpl_count
);
grammar!(
    "lang-gotmpl",
    helm,
    "gotmpl/dialects/helm/src",
    tree_sitter_helm,
    yked_tables_helm,
    yked_tables_helm_count
);
grammar!(
    "lang-jinja",
    jinja,
    "jinja/tree-sitter-jinja/src",
    tree_sitter_jinja,
    yked_tables_jinja,
    yked_tables_jinja_count
);
grammar!(
    "lang-jinja",
    jinja_inline,
    "jinja/tree-sitter-jinja_inline/src",
    tree_sitter_jinja_inline,
    yked_tables_jinja_inline,
    yked_tables_jinja_inline_count
);
grammar!(
    "lang-ini",
    ini,
    "ini/src",
    tree_sitter_ini,
    yked_tables_ini,
    yked_tables_ini_count
);
grammar!(
    "lang-properties",
    properties,
    "properties/src",
    tree_sitter_properties,
    yked_tables_properties,
    yked_tables_properties_count
);
grammar!(
    "lang-sshconfig",
    ssh_config,
    "ssh_config/src",
    tree_sitter_ssh_config,
    yked_tables_ssh_config,
    yked_tables_ssh_config_count
);
grammar!(
    "lang-git",
    git_config,
    "git_config/src",
    tree_sitter_git_config,
    yked_tables_git_config,
    yked_tables_git_config_count
);
grammar!(
    "lang-git",
    gitcommit,
    "gitcommit/src",
    tree_sitter_gitcommit,
    yked_tables_gitcommit,
    yked_tables_gitcommit_count
);
grammar!(
    "lang-git",
    gitignore,
    "gitignore/src",
    tree_sitter_gitignore,
    yked_tables_gitignore,
    yked_tables_gitignore_count
);
grammar!(
    "lang-git",
    gitattributes,
    "gitattributes/src",
    tree_sitter_gitattributes,
    yked_tables_gitattributes,
    yked_tables_gitattributes_count
);
grammar!(
    "lang-git",
    git_rebase,
    "git_rebase/src",
    tree_sitter_git_rebase,
    yked_tables_git_rebase,
    yked_tables_git_rebase_count
);
grammar!(
    "lang-nginx",
    nginx,
    "nginx/src",
    tree_sitter_nginx,
    yked_tables_nginx,
    yked_tables_nginx_count
);
grammar!(
    "lang-starlark",
    starlark,
    "starlark/src",
    tree_sitter_starlark,
    yked_tables_starlark,
    yked_tables_starlark_count
);
grammar!(
    "lang-just",
    just,
    "just/src",
    tree_sitter_just,
    yked_tables_just,
    yked_tables_just_count
);
grammar!(
    "lang-hyprlang",
    hyprlang,
    "hyprlang/src",
    tree_sitter_hyprlang,
    yked_tables_hyprlang,
    yked_tables_hyprlang_count
);
grammar!(
    "lang-editorconfig",
    editorconfig,
    "editorconfig/src",
    tree_sitter_editorconfig,
    yked_tables_editorconfig,
    yked_tables_editorconfig_count
);
grammar!(
    "lang-jsonnet",
    jsonnet,
    "jsonnet/src",
    tree_sitter_jsonnet,
    yked_tables_jsonnet,
    yked_tables_jsonnet_count
);
grammar!(
    "lang-json5",
    json5,
    "json5/src",
    tree_sitter_json5,
    yked_tables_json5,
    yked_tables_json5_count
);
grammar!(
    "lang-requirements",
    requirements,
    "requirements/src",
    tree_sitter_requirements,
    yked_tables_requirements,
    yked_tables_requirements_count
);

/// Copies `raw` into `tables`, one after another.
///
/// # Safety
///
/// Each table's `data` must point to `len` writable bytes that nothing reads yet.
unsafe fn fill(raw: &[u8], tables: &[Table]) {
    let total: usize = tables.iter().map(|table| table.len as usize).sum();
    // the blob and the tables come from one packing run: anything else is a broken build
    assert_eq!(raw.len(), total, "a grammar's packed tables do not fit it");
    let mut at = 0;
    for table in tables {
        let len = table.len as usize;
        // SAFETY: `raw` holds `len` more bytes (checked above), and the caller vouches for
        // the destination
        unsafe { std::ptr::copy_nonoverlapping(raw[at..].as_ptr(), table.data, len) };
        at += len;
    }
}

/// The packed tables, decompressed: zstd, which packs them in half the room deflate does
/// (Nim: 195 KB against 395 KB) for about 2 ms more the first time.
fn unpack(packed: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut raw = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(packed)
        .expect("a grammar's tables are corrupt")
        .read_to_end(&mut raw)
        .expect("a grammar's tables are corrupt");
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_filled_in_order() {
        let (mut first, mut second) = ([0u8; 2], [0u8; 3]);
        let tables = [
            Table {
                data: first.as_mut_ptr(),
                len: 2,
            },
            Table {
                data: second.as_mut_ptr(),
                len: 3,
            },
        ];
        unsafe { fill(&[1, 2, 3, 4, 5], &tables) };
        assert_eq!((first, second), ([1, 2], [3, 4, 5]));
    }

    #[test]
    #[should_panic(expected = "do not fit")]
    fn packed_tables_of_the_wrong_size_are_refused() {
        let mut table = [0u8; 4];
        let tables = [Table {
            data: table.as_mut_ptr(),
            len: 4,
        }];
        unsafe { fill(&[1, 2, 3], &tables) };
    }

    #[test]
    #[cfg(feature = "lang-nim")]
    fn nim_parses_once_its_tables_are_filled() {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&nim()).unwrap();
        let source = "import std/strutils\n\nproc greet(name: string): string =\n  if name.len > 0:\n    result = \"hi \" & name\n  else:\n    for i in 0..2:\n      echo i\n";
        let tree = parser.parse(source, None).unwrap();
        let root = tree.root_node();
        assert!(!root.has_error(), "{}", root.to_sexp());
        assert_eq!(root.kind(), "source_file");
    }
}
