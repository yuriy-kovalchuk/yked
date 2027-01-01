//! Recovery files: the text of buffers with unsaved changes, kept per file under yked's
//! home so a crash does not lose it. The editor keeps one while a buffer is dirty (at most
//! once a second) and drops it when the buffer is saved or undone back to clean.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often a changed buffer's text is written to its recovery file: a crash loses at
/// most this much typing.
const EVERY: Duration = Duration::from_secs(1);

/// The most of a path that goes into its recovery file's name.
const MAX_NAME: usize = 200;

/// The recovery files of one folder.
#[derive(Debug)]
pub struct Recovery {
    folder: PathBuf,
    /// When each file's text was last written.
    written: HashMap<PathBuf, Instant>,
}

impl Recovery {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            written: HashMap::new(),
        }
    }

    /// Whether `path`'s text may be written again: the first time, after a `clear`, and once
    /// every `EVERY`.
    pub fn is_due(&self, path: &Path) -> bool {
        self.written
            .get(path)
            .is_none_or(|last| last.elapsed() >= EVERY)
    }

    /// Keeps `text` for `path`, when that is due; only its owner can read it. Whether it is kept
    /// now.
    pub fn store(&mut self, path: &Path, text: &str) -> bool {
        if !self.is_due(path) {
            return false;
        }
        // one that can't be written is not tried again at every key either
        self.written.insert(path.to_path_buf(), Instant::now());
        self.write(&self.file_for(path), text).is_ok()
    }

    fn write(&self, file: &Path, text: &str) -> std::io::Result<()> {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder)?;
        // the last text stays until the new one is all written
        let new = file.with_extension("new");
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&new)
            .and_then(|mut out| out.write_all(text.as_bytes()))
            .and_then(|()| std::fs::rename(&new, file));
        if written.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        written
    }

    /// Whether text is kept for `path`.
    pub fn has(&self, path: &Path) -> bool {
        self.file_for(path).is_file()
    }

    /// The kept text for `path`, when one is kept.
    pub fn load(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(self.file_for(path)).ok()
    }

    /// Drops the kept text for `path`, so the next `store` writes at once again.
    pub fn clear(&mut self, path: &Path) {
        self.written.remove(path);
        let _ = std::fs::remove_file(self.file_for(path));
    }

    /// The file `path`'s text is kept in: its whole path made of file-name-safe characters,
    /// with a hash of the path so two paths never share one file. Of a long one only the end:
    /// a file's name can't be longer than 255 bytes.
    fn file_for(&self, path: &Path) -> PathBuf {
        // `README.md` is another file in every folder yked is started in
        let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let name: String = path
            .to_string_lossy()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let end = &name[name.len().saturating_sub(MAX_NAME)..];
        self.folder.join(format!("{end}-{:016x}", hash(path)))
    }
}

/// FNV-1a of the path's text, so different paths never share a recovery file.
fn hash(path: &Path) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in path.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn kept_text_comes_back_and_is_dropped() {
        let dir = TempDir::new("recovery");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        let file = dir.path().join("a.txt");
        assert!(!recovery.has(&file));
        assert_eq!(recovery.load(&file), None);
        recovery.store(&file, "kept\n");
        assert!(recovery.has(&file));
        assert_eq!(recovery.load(&file).as_deref(), Some("kept\n"));
        recovery.clear(&file);
        assert!(!recovery.has(&file));
        assert_eq!(recovery.load(&file), None);
    }

    #[test]
    fn two_paths_do_not_share_one_file() {
        // "/a/b.txt" and "/a_b.txt" sanitize to the same name; the hash tells them apart
        let dir = TempDir::new("recovery-names");
        let mut one = Recovery::new(dir.path().join("kept"));
        let mut two = Recovery::new(dir.path().join("kept"));
        one.store(Path::new("/a/b.txt"), "one");
        two.store(Path::new("/a_b.txt"), "two");
        let kept = Recovery::new(dir.path().join("kept"));
        assert_eq!(kept.load(Path::new("/a/b.txt")).as_deref(), Some("one"));
        assert_eq!(kept.load(Path::new("/a_b.txt")).as_deref(), Some("two"));
    }

    #[test]
    fn a_buffer_is_written_at_most_once_a_second() {
        let dir = TempDir::new("recovery-throttle");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        let file = dir.path().join("a.txt");
        recovery.store(&file, "first");
        recovery.store(&file, "second");
        assert_eq!(recovery.load(&file).as_deref(), Some("first"));
        std::thread::sleep(Duration::from_millis(1100));
        recovery.store(&file, "third");
        assert_eq!(recovery.load(&file).as_deref(), Some("third"));
        // after a clear the next store writes at once, not after the second
        recovery.clear(&file);
        recovery.store(&file, "fourth");
        assert_eq!(recovery.load(&file).as_deref(), Some("fourth"));
    }

    #[test]
    fn a_relative_path_is_kept_as_the_file_it_names() {
        let dir = TempDir::new("recovery-relative");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        recovery.store(Path::new("a.txt"), "kept");
        assert!(recovery.has(&std::env::current_dir().unwrap().join("a.txt")));
    }

    #[test]
    fn kept_text_is_only_for_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("recovery-private");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        recovery.store(Path::new("/a.txt"), "secret");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir.path().join("kept")), 0o700);
        assert_eq!(mode(&recovery.file_for(Path::new("/a.txt"))), 0o600);
    }

    #[test]
    fn a_long_path_is_kept_too() {
        let dir = TempDir::new("recovery-long");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        let path = PathBuf::from(format!("/{}a.txt", "folder/".repeat(60)));
        recovery.store(&path, "kept");
        assert!(recovery.has(&path));
    }

    #[test]
    fn two_files_are_kept_within_the_same_second() {
        let dir = TempDir::new("recovery-both");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        recovery.store(Path::new("/a"), "a");
        recovery.store(Path::new("/b"), "b");
        assert!(recovery.has(Path::new("/b")));
    }

    #[test]
    fn a_failed_write_is_told_and_leaves_the_last_text() {
        let dir = TempDir::new("recovery-fails");
        let mut recovery = Recovery::new(dir.path().join("kept"));
        let file = Path::new("/a.txt");
        recovery.store(file, "good");
        // where the new text would go is taken, as on a full disk
        let new = recovery.file_for(file).with_extension("new");
        std::fs::create_dir(&new).unwrap();
        recovery.written.clear();
        assert!(!recovery.store(file, "lost"));
        assert_eq!(recovery.load(file).as_deref(), Some("good"));
        std::fs::remove_dir(&new).unwrap();
        recovery.written.clear();
        assert!(recovery.store(file, "better"));
        assert_eq!(recovery.load(file).as_deref(), Some("better"));
    }
}
