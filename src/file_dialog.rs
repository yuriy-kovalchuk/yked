//! The file dialogs: the Project tool window's, as LazyVim's explorer has them (a name typed
//! for a new file or folder (`a`), a new name (`r`), a question before deleting (`d`)), and the
//! Commit dialog's question before rolling a file back (`d`), and the question before a linked
//! folder takes a new file out of the project. They only ask: the session
//! carries out the request handed back and updates the tree, the dialog and the tabs.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::git::{self, Change};
use crate::popup::QueryInput;

/// Files counted in a folder about to go; one more says there are more.
pub const MOST_COUNTED: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialog {
    /// A name typed, inside `folder`: a new file, or a folder when it ends in `/`; `a/b.rs`
    /// makes the folder `a` too.
    New {
        folder: PathBuf,
        /// `folder` as shown, from the project's root.
        shown: String,
        text: String,
        cursor: usize,
    },
    /// A new name for `path`, inside its folder; it starts as the name it has.
    Rename {
        path: PathBuf,
        text: String,
        cursor: usize,
    },
    /// `p` where the name is taken: a new name for the item pasted into `folder`, starting
    /// as the name with `-new` before its extension; a cut moves it, a copy keeps both.
    Paste {
        path: PathBuf,
        is_cut: bool,
        folder: PathBuf,
        text: String,
        cursor: usize,
    },
    /// Delete `path`? Enter says yes.
    Delete {
        path: PathBuf,
        shown: String,
        /// How many files a folder holds, counted up to `MOST_COUNTED`; None for a file.
        files: Option<usize>,
    },
    /// Roll `change` back to the last commit, in the repository at `root`? Enter says yes.
    RollBack {
        root: PathBuf,
        change: Change,
        shown: String,
    },
    /// Carry out `request`, though a linked folder on its way takes what it makes to `real`,
    /// outside the project? Enter says yes.
    Outside { request: Request, real: PathBuf },
}

/// What the dialog asks the session to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Create {
        path: PathBuf,
        is_folder: bool,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    /// Copies `from` to `to`: a file, or a folder with everything inside it.
    Copy {
        from: PathBuf,
        to: PathBuf,
    },
    Delete(PathBuf),
    RollBack {
        root: PathBuf,
        change: Change,
    },
}

impl FileDialog {
    /// `a`: a new file or folder in `folder`, under the project's `root`.
    pub fn new_file(folder: &Path, root: &Path) -> Self {
        FileDialog::New {
            folder: folder.to_path_buf(),
            shown: shown(folder, root),
            text: String::new(),
            cursor: 0,
        }
    }

    /// `r`: a new name for `path`.
    pub fn rename(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let text = name.into_owned();
        let cursor = text.chars().count();
        FileDialog::Rename {
            path: path.to_path_buf(),
            text,
            cursor,
        }
    }

    /// `p` onto a name already taken: a new name for `path` pasted into `folder`, proposed
    /// as the name with `-new` before its extension.
    pub fn paste(path: &Path, is_cut: bool, folder: &Path) -> Self {
        let text = proposed_paste_name(path);
        let cursor = text.chars().count();
        FileDialog::Paste {
            path: path.to_path_buf(),
            is_cut,
            folder: folder.to_path_buf(),
            text,
            cursor,
        }
    }

    /// `d`: asks before deleting `path`, under the project's `root`.
    pub fn delete(path: &Path, root: &Path) -> Self {
        FileDialog::Delete {
            path: path.to_path_buf(),
            shown: shown(path, root),
            files: is_folder(path).then(|| {
                let mut count = 0;
                count_files(path, &mut count);
                count
            }),
        }
    }

    /// Why the name typed can't be taken.
    pub fn problem(&self) -> Option<String> {
        let target = match self.open()? {
            Request::Create { path, .. } => path,
            Request::Rename { from, to } if from == to => return None,
            Request::Rename { to, .. } | Request::Copy { to, .. } => to,
            Request::Delete(_) | Request::RollBack { .. } => return None,
        };
        taken(&target).err().map(|error| error.to_string())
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
            FileDialog::New { text, .. }
            | FileDialog::Rename { text, .. }
            | FileDialog::Paste { text, .. } => Some(text),
            FileDialog::Delete { .. }
            | FileDialog::RollBack { .. }
            | FileDialog::Outside { .. } => None,
        }
    }

    fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            FileDialog::New { text, .. }
            | FileDialog::Rename { text, .. }
            | FileDialog::Paste { text, .. } => Some(text),
            FileDialog::Delete { .. }
            | FileDialog::RollBack { .. }
            | FileDialog::Outside { .. } => None,
        }
    }

    /// Enter: what to do; None while no name is typed.
    pub fn open(&self) -> Option<Request> {
        match self {
            FileDialog::New { folder, text, .. } => {
                let name = text.trim().trim_end_matches('/');
                (!name.is_empty()).then(|| Request::Create {
                    path: named(folder, name),
                    is_folder: text.trim().ends_with('/'),
                })
            }
            FileDialog::Rename { path, text, .. } => {
                let name = text.trim().trim_end_matches('/');
                let folder = path.parent()?;
                (!name.is_empty()).then(|| Request::Rename {
                    from: path.clone(),
                    to: named(folder, name),
                })
            }
            FileDialog::Paste {
                path,
                is_cut,
                folder,
                text,
                ..
            } => {
                let name = text.trim();
                (!name.is_empty()).then(|| {
                    let to = named(folder, name);
                    if *is_cut {
                        Request::Rename {
                            from: path.clone(),
                            to,
                        }
                    } else {
                        Request::Copy {
                            from: path.clone(),
                            to,
                        }
                    }
                })
            }
            FileDialog::Delete { path, .. } => Some(Request::Delete(path.clone())),
            FileDialog::RollBack { root, change, .. } => Some(Request::RollBack {
                root: root.clone(),
                change: change.clone(),
            }),
            FileDialog::Outside { request, .. } => Some(request.clone()),
        }
    }
}

impl Request {
    /// Where what it makes would really be, when a link on the way there leads out of the
    /// project at `root`: the name typed is inside, the file or folder would not be.
    pub fn lands_outside(&self, root: &Path) -> Option<PathBuf> {
        let target = match self {
            Request::Create { path, .. }
            | Request::Rename { to: path, .. }
            | Request::Copy { to: path, .. } => path,
            Request::Delete(_) | Request::RollBack { .. } => return None,
        };
        let real = real_path(target);
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        (!real.starts_with(root)).then_some(real)
    }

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
            Request::Copy { from, to } => {
                refuse_copy_into_itself(from, to)?;
                copy_path(from, to)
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

/// An error when `to` is inside the folder `from`: the copy would find itself in there and
/// copy that too, without end.
fn refuse_copy_into_itself(from: &Path, to: &Path) -> io::Result<()> {
    let Some(into) = to.parent().filter(|_| is_folder(from)) else {
        return Ok(());
    };
    if into.canonicalize()?.starts_with(from.canonicalize()?) {
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        return Err(io::Error::other(format!("can't copy '{name}' into itself")));
    }
    Ok(())
}

/// Copies `from` to `to`, a folder with everything inside it; `to` must not exist, so a
/// copy half-made only happens when something fails midway.
fn copy_path(from: &Path, to: &Path) -> io::Result<()> {
    taken(to)?;
    if fs::symlink_metadata(from)?.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_path(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        fs::copy(from, to)?;
    }
    Ok(())
}

/// `path` with the links on the way to it followed; its last parts may not be there yet.
fn real_path(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut there = path;
    loop {
        if let Ok(real) = there.canonicalize() {
            return missing
                .iter()
                .rev()
                .fold(real, |real, part| real.join(part));
        }
        match (there.parent(), there.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name);
                there = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Whether `path` is a folder itself, not a link to one.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|data| data.is_dir())
}

/// Adds the files under `folder` to `count`, until it is past `MOST_COUNTED`.
fn count_files(folder: &Path, count: &mut usize) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if *count > MOST_COUNTED {
            return;
        }
        if is_folder(&entry.path()) {
            count_files(&entry.path(), count);
        } else {
            *count += 1;
        }
    }
}

/// The path of `name` in `folder`, with its `.` and `..` worked out: a folder on the way that
/// is not there yet must not hide what is at the end of it.
fn named(folder: &Path, name: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for part in folder.join(name).components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            part => path.push(part),
        }
    }
    path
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

/// The name proposed when pasting onto a taken one: `notes.txt` becomes `notes-new.txt`,
/// a folder `docs` becomes `docs-new`.
fn proposed_paste_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    match path.extension() {
        Some(ext) => format!("{stem}-new.{}", ext.to_string_lossy()),
        None => format!("{stem}-new"),
    }
}

/// `path` from the project's `root`, as the dialog shows it; the root itself is `.`.
fn shown(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => relative.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// Typing goes to the name, in the New and Rename dialogs.
impl QueryInput for FileDialog {
    fn typed(&self) -> &str {
        match self {
            FileDialog::New { text, .. }
            | FileDialog::Rename { text, .. }
            | FileDialog::Paste { text, .. } => text,
            FileDialog::Delete { .. }
            | FileDialog::RollBack { .. }
            | FileDialog::Outside { .. } => "",
        }
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        if let Some(text) = self.text_mut() {
            edit(text);
        }
    }

    fn cursor(&self) -> usize {
        match self {
            FileDialog::New { text, cursor, .. }
            | FileDialog::Rename { text, cursor, .. }
            | FileDialog::Paste { text, cursor, .. } => (*cursor).min(text.chars().count()),
            FileDialog::Delete { .. }
            | FileDialog::RollBack { .. }
            | FileDialog::Outside { .. } => 0,
        }
    }

    fn set_cursor(&mut self, at: usize) {
        if let Some(text) = self.text_mut() {
            let at = at.min(text.chars().count());
            match self {
                FileDialog::New { cursor, .. }
                | FileDialog::Rename { cursor, .. }
                | FileDialog::Paste { cursor, .. } => *cursor = at,
                FileDialog::Delete { .. }
                | FileDialog::RollBack { .. }
                | FileDialog::Outside { .. } => {}
            }
        }
    }

    /// `<C-w>`: the last part of the path typed, back to the `/` before the cursor.
    fn delete_word(&mut self) {
        let at = self.cursor();
        if let Some(text) = self.text_mut() {
            let head_end = crate::popup::byte_at(text, at);
            let head = &text[..head_end];
            let kept = head.trim_end_matches('/');
            let start = kept.rfind('/').map_or(0, |slash| slash + 1);
            let gone = kept[start..].chars().count();
            text.replace_range(start..head_end, "");
            self.set_cursor(at - gone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn temp(name: &str) -> TempDir {
        TempDir::new(&format!("files-{name}"))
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
    }

    #[test]
    fn copying_takes_a_folder_with_everything_in_it_and_never_replaces() {
        let dir = temp("copy");
        fs::create_dir_all(dir.join("old/deep")).unwrap();
        fs::write(dir.join("old/deep/x.txt"), "x").unwrap();
        fs::write(dir.join("a.txt"), "a").unwrap();

        Request::Copy {
            from: dir.join("old"),
            to: dir.join("new"),
        }
        .run()
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("new/deep/x.txt")).unwrap(), "x");
        assert!(dir.join("old/deep/x.txt").is_file(), "the copy is kept");

        Request::Copy {
            from: dir.join("a.txt"),
            to: dir.join("b.txt"),
        }
        .run()
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "a");
        let error = Request::Copy {
            from: dir.join("a.txt"),
            to: dir.join("b.txt"),
        }
        .run()
        .unwrap_err();
        assert_eq!(error.to_string(), "'b.txt' already exists");
    }

    #[test]
    fn pasting_onto_a_taken_name_proposes_one_with_new() {
        let dir = temp("paste");
        fs::write(dir.join("notes.txt"), "a").unwrap();

        let dialog = FileDialog::paste(&dir.join("notes.txt"), false, &dir);
        assert_eq!(dialog.text(), Some("notes-new.txt"));
        assert_eq!(
            dialog.open(),
            Some(Request::Copy {
                from: dir.join("notes.txt"),
                to: dir.join("notes-new.txt"),
            })
        );
        dialog.open().unwrap().run().unwrap();
        assert_eq!(fs::read_to_string(dir.join("notes-new.txt")).unwrap(), "a");
        assert!(dir.join("notes.txt").is_file(), "a copy keeps the original");

        // a cut moves it; a typed name wins over the proposal
        let dialog = FileDialog::paste(&dir.join("notes.txt"), true, &dir);
        typed(dialog, "kept.txt").open().unwrap().run().unwrap();
        assert!(!dir.join("notes.txt").exists());
        assert_eq!(fs::read_to_string(dir.join("kept.txt")).unwrap(), "a");

        // folders and dotfiles: the -new goes before the extension
        assert_eq!(
            FileDialog::paste(&dir.join("docs"), false, &dir).text(),
            Some("docs-new")
        );
        assert_eq!(
            FileDialog::paste(&dir.join(".env"), false, &dir).text(),
            Some(".env-new")
        );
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

    #[test]
    fn a_folder_is_not_copied_into_itself() {
        let dir = temp("copy-into-itself");
        fs::create_dir_all(dir.join("docs/deep")).unwrap();
        for to in ["docs/docs", "docs/deep/docs"] {
            let copy = Request::Copy {
                from: dir.join("docs"),
                to: dir.join(to),
            };
            assert!(copy.run().is_err(), "{to}");
            assert!(!dir.join(to).exists(), "{to}");
        }
        // a name that only starts the same is another folder
        let copy = Request::Copy {
            from: dir.join("docs"),
            to: dir.join("docs-new"),
        };
        copy.run().unwrap();
        assert!(dir.join("docs-new/deep").is_dir());
    }
}
