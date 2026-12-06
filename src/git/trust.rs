//! What a repository's own config can run when git works on it: the programs behind
//! `core.sshCommand`, its hooks and the filters its `.gitattributes` names. yked warns when
//! it opens a repository that sets any, because a repository found online can carry them.

use std::path::Path;

use crate::git::run;

/// What `root`'s local config can run, each in a few words; empty when it sets nothing.
pub fn untrusted(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if config(root, "core.sshCommand").is_some() {
        found.push("core.sshCommand runs on fetch, push and pull".to_string());
    }
    match config(root, "core.hooksPath") {
        Some(path) => found.push(format!("hooks in {path} run on commit and merge")),
        None => {
            if has_hooks(root) {
                found.push("hooks in .git/hooks run on commit and merge".to_string());
            }
        }
    }
    for name in filters(root) {
        found.push(format!("the {name} filter runs on add and checkout"));
    }
    found
}

/// The warning shown when yked opens a repository whose config can run programs; None when
/// it sets nothing.
pub fn warning(root: &Path) -> Option<String> {
    let found = untrusted(root);
    (!found.is_empty()).then(|| {
        format!(
            "This repository can run programs ({}): open it only if you trust it",
            found.join(", ")
        )
    })
}

/// A local config value, when it is set and not empty.
fn config(root: &Path, key: &str) -> Option<String> {
    let value = run(root, &["config", "--local", "--get", key]).ok()?;
    let value = String::from_utf8_lossy(&value).trim().to_string();
    (!value.is_empty()).then_some(value)
}

/// Whether `.git/hooks` holds a runnable hook; the samples git ships do not run.
fn has_hooks(root: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Ok(entries) = std::fs::read_dir(root.join(".git/hooks")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        let is_sample = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".sample"));
        path.is_file()
            && !is_sample
            && entry
                .metadata()
                .is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    })
}

/// The names of the filters the local config gives a command to (`.clean`, `.smear`,
/// `.process` or `.required` each run a program).
fn filters(root: &Path) -> Vec<String> {
    let Ok(output) = run(
        root,
        &[
            "config",
            "--local",
            "--name-only",
            "--get-regexp",
            "^filter\\.",
        ],
    ) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for key in String::from_utf8_lossy(&output).lines() {
        let Some(rest) = key.strip_prefix("filter.") else {
            continue;
        };
        let Some((name, action)) = rest.rsplit_once('.') else {
            continue;
        };
        if ["clean", "smear", "process", "required"].contains(&action)
            && !names.iter().any(|seen| seen == name)
        {
            names.push(name.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::git_repository;

    #[test]
    fn a_plain_repository_runs_nothing() {
        let dir = git_repository("trust-plain", &[("a.txt", "a\n")]);
        assert!(untrusted(dir.path()).is_empty());
        assert!(warning(dir.path()).is_none());
    }

    #[test]
    fn an_ssh_command_is_reported() {
        let dir = git_repository("trust-ssh", &[("a.txt", "a\n")]);
        run(dir.path(), &["config", "core.sshCommand", "ssh -F /evil"]).unwrap();
        let found = untrusted(dir.path());
        assert!(
            found.iter().any(|line| line.contains("core.sshCommand")),
            "{found:?}"
        );
    }

    #[test]
    fn a_runnable_hook_is_reported_and_a_sample_is_not() {
        use std::os::unix::fs::PermissionsExt;
        let dir = git_repository("trust-hook", &[("a.txt", "a\n")]);
        // git init ships the samples; they do not run
        assert!(untrusted(dir.path()).is_empty());
        let hook = dir.join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        let found = untrusted(dir.path());
        assert!(found.iter().any(|line| line.contains("hooks")), "{found:?}");
    }

    #[test]
    fn a_hooks_path_is_reported() {
        let dir = git_repository("trust-hookspath", &[("a.txt", "a\n")]);
        run(dir.path(), &["config", "core.hooksPath", ".githooks"]).unwrap();
        let found = untrusted(dir.path());
        assert!(
            found.iter().any(|line| line.contains(".githooks")),
            "{found:?}"
        );
    }

    #[test]
    fn a_filter_with_a_command_is_reported() {
        let dir = git_repository("trust-filter", &[("a.txt", "a\n")]);
        run(
            dir.path(),
            &["config", "filter.lfs.clean", "git-lfs clean -- %f"],
        )
        .unwrap();
        run(
            dir.path(),
            &["config", "filter.lfs.smear", "git-lfs smooch -- %f"],
        )
        .unwrap();
        let found = untrusted(dir.path());
        assert_eq!(found, ["the lfs filter runs on add and checkout"]);
    }

    #[test]
    fn a_filter_setting_that_runs_nothing_is_not_reported() {
        let dir = git_repository("trust-filter-none", &[("a.txt", "a\n")]);
        run(dir.path(), &["config", "filter.lfs.foo", "x"]).unwrap();
        assert!(untrusted(dir.path()).is_empty());
    }
}
