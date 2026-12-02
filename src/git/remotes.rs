//! The remotes a repository follows (`git remote`), as opposed to `remote.rs`, which talks to
//! one: listing them with their addresses, adding one, changing its address, and forgetting it.

use std::path::Path;

use super::{revision, run};

/// A remote: its short name and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub url: String,
}

type Done = Result<(), String>;

/// Every remote, by name; the address git fetches from.
pub fn remotes(root: &Path) -> Result<Vec<Remote>, String> {
    let listed = run(root, &["remote", "-v"]).map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| {
            // "origin<TAB>https://… (fetch)"; the (push) line is the same unless set apart
            let (name, rest) = line.split_once(['\t', ' '])?;
            let (url, kind) = rest.rsplit_once(" (")?;
            (kind == "fetch)" && !name.is_empty()).then(|| Remote {
                name: name.to_string(),
                url: url.to_string(),
            })
        })
        .collect())
}

/// Starts following `url` as `name`.
pub fn add(root: &Path, name: &str, url: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    let url = revision(url).map_err(|error| error.to_string())?;
    run(root, &["remote", "add", name, url])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// `origin`, or the only remote there is: where tags and branch deletions go.
pub fn default_remote(root: &Path) -> Option<String> {
    let names = remotes(root).ok()?;
    names
        .iter()
        .find(|remote| remote.name == "origin")
        .or_else(|| names.first())
        .map(|remote| remote.name.clone())
}

/// Where `name` is fetched from now on.
pub fn set_url(root: &Path, name: &str, url: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    let url = revision(url).map_err(|error| error.to_string())?;
    run(root, &["remote", "set-url", name, url])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Stops following `name`, along with its `name/…` branches.
pub fn remove(root: &Path, name: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    run(root, &["remote", "remove", name])
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Forgets the `name/…` branches that no longer exist there.
pub fn prune(root: &Path, name: &str) -> Done {
    let name = revision(name).map_err(|error| error.to_string())?;
    run(root, &["remote", "prune", name])
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{clean_up_remote as clean_up, git_repository_with_remote as with_remote};

    fn listed(root: &Path) -> Vec<(String, String)> {
        remotes(root)
            .unwrap()
            .into_iter()
            .map(|remote| (remote.name, remote.url))
            .collect()
    }

    #[test]
    fn remotes_are_listed_with_their_addresses() {
        let (mine, _) = with_remote("remote-list");
        let address = mine
            .with_extension("remote.git")
            .to_string_lossy()
            .into_owned();
        let (name, url) = listed(&mine).remove(0);
        assert_eq!(name, "origin");
        assert_eq!(url, address, "the address it is fetched from");
        assert_eq!(default_remote(&mine).as_deref(), Some("origin"));
        clean_up(&mine);
    }

    #[test]
    fn a_remote_is_added_its_address_changed_and_forgotten() {
        let (mine, theirs) = with_remote("remote-add");
        let other = theirs.to_string_lossy().into_owned();
        add(&mine, "second", &other).unwrap();
        assert!(
            listed(&mine)
                .iter()
                .any(|(name, url)| name == "second" && *url == other)
        );
        set_url(&mine, "second", "/nowhere/changed").unwrap();
        assert!(
            listed(&mine)
                .iter()
                .any(|(name, url)| name == "second" && url == "/nowhere/changed")
        );
        // an address already taken by that name is git's error to report
        assert!(add(&mine, "second", &other).is_err());
        remove(&mine, "second").unwrap();
        assert!(!listed(&mine).iter().any(|(name, _)| name == "second"));
        clean_up(&mine);
    }

    #[test]
    fn pruning_forgets_branches_that_no_longer_exist_there() {
        let (mine, theirs) = with_remote("remote-prune");
        let git = |dir: &Path, args: &[&str]| {
            let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
            let mut all = identity.to_vec();
            all.extend(args);
            crate::git::run(dir, &all).unwrap();
        };
        git(&theirs, &["checkout", "-q", "-b", "gone"]);
        git(&theirs, &["push", "-q", "-u", "origin", "gone"]);
        git(&mine, &["fetch", "-q"]);
        assert!(
            crate::git::run(&mine, &["rev-parse", "--verify", "-q", "origin/gone"]).is_ok(),
            "origin/gone was fetched"
        );
        git(&theirs, &["push", "-q", "origin", "--delete", "gone"]);
        prune(&mine, "origin").unwrap();
        assert!(
            crate::git::run(&mine, &["rev-parse", "--verify", "-q", "origin/gone"]).is_err(),
            "origin/gone is forgotten"
        );
        clean_up(&mine);
    }

    #[test]
    fn a_name_or_address_like_an_option_is_refused() {
        let (mine, _) = with_remote("remote-option");
        assert!(add(&mine, "--help", "https://example.org/x").is_err());
        assert!(add(&mine, "ok", "--help").is_err());
        assert!(remove(&mine, "-v").is_err());
        clean_up(&mine);
    }
}
