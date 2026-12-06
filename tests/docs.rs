//! `AGENTS.md` points at files, and a pointer to a file that is gone is how `COMPLETED.md` and
//! `RULES.md` went stale. Every path it names must exist.

use std::path::Path;

/// The paths `AGENTS.md` names: anything under `src/` or `tutorial/`, and any `.md` file at the
/// root. Read word by word, so code fences and a stray backtick cannot shift what is checked.
fn paths_named(markdown: &str) -> Vec<String> {
    markdown
        .split_whitespace()
        .map(|word| {
            word.trim_matches([
                '`', '(', ')', '[', ']', '*', '"', '\'', ',', ':', '.', ';', '?', '!',
            ])
        })
        .filter(|word| {
            word.starts_with("src/")
                || word.starts_with("tutorial/")
                || (word.ends_with(".md") && !word.contains('/'))
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn every_path_agents_md_names_exists() {
    let markdown = std::fs::read_to_string("AGENTS.md").expect("AGENTS.md is in the repository");
    let named = paths_named(&markdown);
    assert!(
        named.len() > 20,
        "only {} paths found: the text changed shape",
        named.len()
    );
    let missing: Vec<&str> = named
        .iter()
        .map(String::as_str)
        .filter(|path| !Path::new(path).exists())
        .collect();
    assert!(
        missing.is_empty(),
        "AGENTS.md names files that are not there: {missing:?}"
    );
}

#[test]
fn a_path_that_is_not_there_is_caught() {
    let found = paths_named("see `src/gone.rs`, `MISSING.md` and `PLAN.md`.");
    assert_eq!(found, ["src/gone.rs", "MISSING.md", "PLAN.md"]);
}
