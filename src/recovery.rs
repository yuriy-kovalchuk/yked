//! Recovery files: the text of buffers with unsaved changes, kept per file under yked's
//! home so a crash does not lose it. The editor keeps one while a buffer is dirty (at most
//! once a second) and drops it when the buffer is saved or undone back to clean.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often a changed buffer's text is written to its recovery file: a crash loses at
/// most this much typing.
const EVERY: Duration = Duration::from_secs(1);

/// The recovery files of one folder.
#[derive(Debug)]
pub struct Recovery {
    folder: PathBuf,
    last_write: Option<Instant>,
}

impl Recovery {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            last_write: None,
        }
    }

    /// Keeps `text` for `path`, at most once every `EVERY`; the first call, and any after
    /// a `clear`, always writes.
    pub fn store(&mut self, path: &Path, text: &str) {
        if self.last_write.is_some_and(|last| last.elapsed() < EVERY) {
            return;
        }
        let file = self.file_for(path);
        if std::fs::create_dir_all(&self.folder).is_ok() && std::fs::write(&file, text).is_ok() {
            self.last_write = Some(Instant::now());
        }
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
        self.last_write = None;
        let _ = std::fs::remove_file(self.file_for(path));
    }

    /// The file `path`'s text is kept in: its whole path made of file-name-safe characters,
    /// with a hash of the path so two paths never share one file.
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
        self.folder.join(format!("{name}-{:016x}", hash(path)))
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
}
