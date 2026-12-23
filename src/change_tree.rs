//! Changed files as a tree of folders, as the Commit window and the Git panel list them.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::git::Change;

/// One line of the file list: a folder's title or a file under its folders.
#[derive(Debug)]
pub enum DisplayRow {
    /// A folder holding changed files (or files below it); `path` is its full path (the
    /// deepest folder of a merged chain), `name` what its title shows.
    Folder {
        path: PathBuf,
        name: String,
        depth: usize,
        is_open: bool,
        /// The files in the folder and below it.
        count: usize,
    },
    /// The file at `changes[index]`, indented under the folders above it.
    File { index: usize, depth: usize },
}

/// A folder of the file list: the files directly in it and its subfolders.
#[derive(Default)]
struct FolderNode {
    /// Indices into the changes of the files directly in the folder.
    files: Vec<usize>,
    /// Subfolders by their path from the repository root.
    folders: HashMap<PathBuf, FolderNode>,
}

impl FolderNode {
    /// The files in this folder and below it.
    fn total(&self) -> usize {
        self.files.len() + self.folders.values().map(FolderNode::total).sum::<usize>()
    }
}

/// The rows of the files `range` of `changes`: folders first, then files, each by name; what is
/// in the folders `is_closed` says are closed is left out.
pub fn rows(
    root: &Path,
    changes: &[Change],
    range: Range<usize>,
    is_closed: &dyn Fn(&Path) -> bool,
) -> Vec<DisplayRow> {
    let mut rows = Vec::new();
    let tree = folder_tree(root, changes, range);
    push_rows(&mut rows, changes, root, &tree, Path::new(""), 0, is_closed);
    rows
}

/// The folder row the one at `at` stands under; none at the top level.
pub fn parent(rows: &[DisplayRow], at: usize) -> Option<usize> {
    let depth = match rows.get(at)? {
        DisplayRow::Folder { depth, .. } | DisplayRow::File { depth, .. } => *depth,
    };
    (0..at)
        .rev()
        .find(|&row| matches!(rows[row], DisplayRow::Folder { depth: at, .. } if at < depth))
}

/// The tree's rows: each open folder's title, then its subfolders and its files.
/// `prefix` is the folder the node stands in, to name a title from it.
fn push_rows(
    rows: &mut Vec<DisplayRow>,
    changes: &[Change],
    root: &Path,
    node: &FolderNode,
    prefix: &Path,
    depth: usize,
    is_closed: &dyn Fn(&Path) -> bool,
) {
    let mut folders: Vec<(&PathBuf, &FolderNode)> = node.folders.iter().collect();
    folders.sort_by(|a, b| {
        let (a, b) = (file_name(a.0), file_name(b.0));
        a.to_lowercase().cmp(&b.to_lowercase())
    });
    for (path, child) in folders {
        // a folder whose only content is one subfolder merges with it:
        // one title for the whole chain, at the deepest folder's path
        let mut deep = child;
        let mut last = path;
        while deep.files.is_empty() && deep.folders.len() == 1 {
            let (only, next) = deep.folders.iter().next().unwrap();
            last = only;
            deep = next;
        }
        let is_open = !is_closed(&root.join(last));
        rows.push(DisplayRow::Folder {
            path: root.join(last),
            name: last
                .strip_prefix(prefix)
                .unwrap_or(last)
                .to_string_lossy()
                .into_owned(),
            depth,
            is_open,
            count: deep.total(),
        });
        if is_open {
            push_rows(rows, changes, root, deep, last, depth + 1, is_closed);
        }
    }
    // files by name ignoring case, as folders are
    let mut files: Vec<(String, usize)> = node
        .files
        .iter()
        .map(|&index| (file_name(&changes[index].path).to_lowercase(), index))
        .collect();
    files.sort();
    for (_, index) in files {
        rows.push(DisplayRow::File { index, depth });
    }
}

/// A path's last part as text, for sorting and showing.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// The files `range` of `changes` as a folder tree.
fn folder_tree(root: &Path, changes: &[Change], range: Range<usize>) -> FolderNode {
    let mut tree = FolderNode::default();
    for index in range {
        let change = &changes[index];
        let folder = change
            .path
            .parent()
            .and_then(|parent| parent.strip_prefix(root).ok())
            .unwrap_or(Path::new(""));
        // the folder and every folder above it, so a deep file nests under its folders
        let mut node = &mut tree;
        let mut path = PathBuf::new();
        for part in folder.components() {
            path.push(part.as_os_str());
            node = node.folders.entry(path.clone()).or_default();
        }
        node.files.push(index);
    }
    tree
}
