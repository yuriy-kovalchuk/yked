//! The file dialogs: the Project tool window's, as LazyVim's explorer has them (a name typed
//! for a new file or folder (`a`), a new name (`r`), a question before deleting (`d`)), and the
//! Commit dialog's question before rolling a file back (`d`). They only ask: the session
//! carries out the request handed back and updates the tree, the dialog and the tabs.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::git::{self, Change};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialog {
    /// A name typed, inside `folder`: a new file, or a folder when it ends in `/`; `a/b.rs`
    /// makes the folder `a` too.
    New {
        folder: PathBuf,
        /// `folder` as shown, from the project's root.
        shown: String,
        text: String,
    },
    /// A new name for `path`, inside its folder; it starts as the name it has.
    Rename { path: PathBuf, text: String },
    /// Delete `path`? Enter says yes.
    Delete { path: PathBuf, shown: String },
    /// Roll `change` back to the last commit, in the repository at `root`? Enter says yes.
    RollBack {
        root: PathBuf,
        change: Change,
        shown: String,
    },
}

/// What the dialog asks the session to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Create { path: PathBuf, is_folder: bool },
    Rename { from: PathBuf, to: PathBuf },
    Delete(PathBuf),
    RollBack { root: PathBuf, change: Change },
}

impl FileDialog {
    /// `a`: a new file or folder in `folder`, under the project's `root`.
    pub fn new_file(folder: &Path, root: &Path) -> Self {
        FileDialog::New {
            folder: folder.to_path_buf(),
            shown: shown(folder, root),
            text: String::new(),
        }
    }

    /// `r`: a new name for `path`.
    pub fn rename(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        FileDialog::Rename {
            path: path.to_path_buf(),
            text: name.into_owned(),
        }
    }

    /// `d`: asks before deleting `path`, under the project's `root`.
    pub fn delete(path: &Path, root: &Path) -> Self {
        FileDialog::Delete {
            path: path.to_path_buf(),
            shown: shown(path, root),
        }
    }

    /// `d` in the Commit dialog: asks before rolling `change` back, in the repository at
    /// `root`.
    pub fn roll_back(change: &Change, root: &Path) -> Self {
        FileDialog::RollBack {
            root: root.to_path_buf(),
            change: change.clone(),
            shown: shown(&change.path, root),
        }
    }

    /// What is typed, when the dialog takes a name.
    #[cfg(test)]
    pub fn text(&self) -> Option<&str> {
        match self {
            FileDialog::New { text, .. } | FileDialog::Rename { text, .. } => Some(text),
            FileDialog::Delete { .. } | FileDialog::RollBack { .. } => None,
        }
    }

    fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            FileDialog::New { text, .. } | FileDialog::Rename { text, .. } => Some(text),
            FileDialog::Delete { .. } | FileDialog::RollBack { .. } => None,
        }
    }

    pub fn type_char(&mut self, c: char) {
        if let Some(text) = self.text_mut() {
            text.push(c);
        }
    }

    pub fn backspace(&mut self) {
        if let Some(text) = self.text_mut() {
            text.pop();
        }
    }

    /// `<C-w>`: the last part of the path typed, back to the `/` before it.
    pub fn delete_word(&mut self) {
        if let Some(text) = self.text_mut() {
            let kept = text
                .trim_end_matches('/')
                .rfind('/')
                .map_or(0, |slash| slash + 1);
            text.truncate(kept);
        }
    }

    pub fn clear(&mut self) {
        if let Some(text) = self.text_mut() {
            text.clear();
        }
    }

    /// Enter: what to do; None while no name is typed.
    pub fn open(&self) -> Option<Request> {
        match self {
            FileDialog::New { folder, text, .. } => {
                let name = text.trim().trim_end_matches('/');
                (!name.is_empty()).then(|| Request::Create {
                    path: folder.join(name),
                    is_folder: text.trim().ends_with('/'),
                })
            }
            FileDialog::Rename { path, text } => {
                let name = text.trim().trim_end_matches('/');
                let folder = path.parent()?;
                (!name.is_empty()).then(|| Request::Rename {
                    from: path.clone(),
                    to: folder.join(name),
                })
            }
            FileDialog::Delete { path, .. } => Some(Request::Delete(path.clone())),
            FileDialog::RollBack { root, change, .. } => Some(Request::RollBack {
                root: root.clone(),
                change: change.clone(),
            }),
        }
    }
}

impl Request {
    /// Carries it out on disk. Nothing is ever replaced: a name already taken is an error.
    pub fn run(&self) -> io::Result<()> {
        match self {
            Request::Create { path, is_folder } => {
                taken(path)?;
                if *is_folder {
                    return fs::create_dir_all(path);
                }
                if let Some(folder) = path.parent() {
                    fs::create_dir_all(folder)?;
                }
                fs::File::create_new(path).map(drop)
            }
            Request::Rename { from, to } if from == to => Ok(()),
            Request::Rename { from, to } => {
                taken(to)?;
                if let Some(folder) = to.parent() {
                    fs::create_dir_all(folder)?;
                }
                fs::rename(from, to)
            }
            Request::Delete(path) => {
                // a link goes, not what it points to
                if fs::symlink_metadata(path)?.is_dir() {
                    fs::remove_dir_all(path)
                } else {
                    fs::remove_file(path)
                }
            }
            Request::RollBack { root, change } => {
                git::roll_back(root, std::slice::from_ref(change))
            }
        }
    }
}

/// An error when something is at `path` already.
fn taken(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("'{name}' already exists"),
        ));
    }
    Ok(())
}

/// `path` from the project's `root`, as the dialog shows it; the root itself is `.`.
fn shown(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => relative.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yked-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn typed(mut dialog: FileDialog, text: &str) -> FileDialog {
        dialog.clear();
        text.chars().for_each(|c| dialog.type_char(c));
        dialog
    }

    #[test]
    fn new_files_and_folders_are_made_with_the_folders_they_need() {
        let dir = temp("new");
        let dialog = FileDialog::new_file(&dir, &dir);
        assert_eq!(dialog.open(), None, "nothing typed yet");

        let request = typed(dialog.clone(), "src/main.rs").open().unwrap();
        assert_eq!(
            request,
            Request::Create {
                path: dir.join("src/main.rs"),
                is_folder: false
            }
        );
        request.run().unwrap();
        assert!(dir.join("src/main.rs").is_file());
        let error = request.run().unwrap_err();
        assert_eq!(error.to_string(), "'main.rs' already exists");

        typed(dialog, "docs/").open().unwrap().run().unwrap();
        assert!(dir.join("docs").is_dir());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_starts_from_the_name_and_never_replaces_a_file() {
        let dir = temp("rename");
        fs::write(dir.join("a.txt"), "a").unwrap();
        fs::write(dir.join("b.txt"), "b").unwrap();
        let dialog = FileDialog::rename(&dir.join("a.txt"));
        assert_eq!(dialog.text(), Some("a.txt"));

        let error = typed(dialog.clone(), "b.txt").open().unwrap().run();
        assert!(error.is_err());
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "b");
        // unchanged: nothing to do
        dialog.open().unwrap().run().unwrap();

        typed(dialog, "notes/c.md").open().unwrap().run().unwrap();
        assert_eq!(fs::read_to_string(dir.join("notes/c.md")).unwrap(), "a");
        assert!(!dir.join("a.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deleting_takes_a_folder_with_everything_in_it() {
        let dir = temp("delete");
        fs::create_dir_all(dir.join("old/deep")).unwrap();
        fs::write(dir.join("old/deep/x.txt"), "").unwrap();
        let dialog = FileDialog::delete(&dir.join("old"), &dir);
        assert!(matches!(&dialog, FileDialog::Delete { shown, .. } if shown == "old"));
        dialog.open().unwrap().run().unwrap();
        assert!(!dir.join("old").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ctrl_w_takes_back_the_last_part_of_the_path() {
        let mut dialog = typed(
            FileDialog::new_file(Path::new("/p"), Path::new("/p")),
            "a/bc/",
        );
        dialog.delete_word();
        assert_eq!(dialog.text(), Some("a/"));
        dialog.delete_word();
        assert_eq!(dialog.text(), Some(""));
    }
}
