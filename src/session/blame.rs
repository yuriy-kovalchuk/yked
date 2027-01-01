//! Git blame: the column beside the lines and the card about one line, read in the background.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::{Session, canonical};
use crate::blame_card::{self, BlameCard};
use crate::editor::WindowId;
use crate::git::blame::Blame;
use crate::popup::Popup;

/// What a file's blame is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlameFor {
    /// To show the column.
    Column,
    /// The column shows already, but there is a new commit.
    Update,
    /// The card about one line.
    Card,
}

/// The git blame of the files that show it.
#[derive(Default)]
pub(super) struct Annotations {
    /// By path, as the buffers name them.
    pub(super) files: HashMap<PathBuf, Blame>,
    /// The commit they were read at; a new one reads them again.
    pub(super) commit: String,
    /// Files whose blame git is reading in the background.
    pub(super) reads: Vec<BlameRead>,
}

pub(super) struct BlameRead {
    /// The file, as its buffer names it.
    pub(super) path: PathBuf,
    pub(super) purpose: BlameFor,
    pub(super) receiver: Receiver<std::io::Result<Blame>>,
}

impl BlameRead {
    pub(super) fn start(root: &Path, path: &Path, purpose: BlameFor) -> Self {
        let (sender, receiver) = mpsc::channel();
        let (root, file) = (root.to_path_buf(), canonical(path));
        std::thread::spawn(move || drop(sender.send(Blame::read(&root, &file))));
        Self {
            path: path.to_path_buf(),
            purpose,
            receiver,
        }
    }
}

impl Session {
    /// The files annotated with git blame, by path.
    pub fn annotations(&self) -> &HashMap<PathBuf, Blame> {
        &self.annotations.files
    }

    /// `<Space>ga`: annotates the file with git blame, or stops; `<Space>ghb`: a card about the
    /// cursor's line. Git reads the file's history in the background.
    pub(super) fn blame(&mut self, is_whole_file: bool) {
        let Some(path) = self.editor.buffer().path().map(Path::to_path_buf) else {
            self.editor
                .show_message("Blame: the file isn't saved yet".to_string());
            return;
        };
        let is_shown = self.annotations.files.contains_key(&path);
        if is_whole_file {
            let reads = self.annotations.reads.len();
            self.annotations.reads.retain(|read| read.path != path);
            if self.annotations.files.remove(&path).is_some()
                || self.annotations.reads.len() < reads
            {
                return;
            }
        }
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            self.editor
                .show_message("Blame: not in a git repository".to_string());
            return;
        };
        let purpose = if is_whole_file {
            BlameFor::Column
        } else {
            let line = self.editor.cursor().pos.line;
            let card = BlameCard::new(path.clone(), line);
            self.open_popup(Popup::Blame(Box::new(card)));
            if is_shown {
                self.fill_blame_card(None);
                return;
            }
            BlameFor::Card
        };
        self.annotations
            .reads
            .push(BlameRead::start(&root, &path, purpose));
    }

    /// The card, from the blame just `read` or else the column's.
    fn fill_blame_card(&mut self, read: Option<Blame>) {
        let Some(root) = self.git_root().map(Path::to_path_buf) else {
            return;
        };
        let revision = self.editor.buffer().revision();
        let text = self.edited_text();
        let Some(Popup::Blame(card)) = &mut self.popup else {
            return;
        };
        let mut read = read;
        let blame = read.as_mut().or(self.annotations.files.get_mut(&card.path));
        if let Some(blame) = blame {
            blame.follow(revision, || text.clone());
            card.fill(&root, blame, &text);
        }
    }

    /// Takes in the blames git has read; true when there was one.
    pub(super) fn take_blames(&mut self) -> bool {
        let mut done = Vec::new();
        self.annotations
            .reads
            .retain(|read| match read.receiver.try_recv() {
                Ok(blame) => {
                    done.push((read.path.clone(), read.purpose, blame));
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });
        let is_news = !done.is_empty();
        for (path, purpose, blame) in done {
            let is_awaited = purpose != BlameFor::Card
                || matches!(&self.popup, Some(Popup::Blame(card)) if card.path == path);
            match blame {
                _ if !is_awaited => {}
                Ok(blame) if purpose == BlameFor::Card => self.fill_blame_card(Some(blame)),
                Ok(blame) => {
                    self.annotations.files.insert(path, blame);
                    if purpose == BlameFor::Column {
                        self.editor.show_message(
                            "Blame: click a label for its commit, <Space>ghb for the cursor's line"
                                .to_string(),
                        );
                    }
                }
                Err(error) => {
                    self.annotations.files.remove(&path);
                    if purpose == BlameFor::Card {
                        self.close_popup();
                    }
                    if purpose != BlameFor::Update {
                        self.editor.show_message(format!("Blame: {error}"));
                    }
                }
            }
        }
        is_news
    }

    /// `<CR>` on the blame card: its commit in the Git panel, or the diff for a line not
    /// committed yet.
    pub(super) fn open_blamed(&mut self) {
        let Some(Popup::Blame(card)) = &self.popup else {
            return;
        };
        match &card.content {
            blame_card::Content::Commit { commit, .. } => {
                let hash = commit.hash.clone();
                self.close_popup();
                self.show_commit(&hash);
            }
            blame_card::Content::Edited(Some(_)) => {
                self.close_popup();
                self.preview_hunk();
            }
            blame_card::Content::Edited(None) | blame_card::Content::Loading => {}
        }
    }

    /// A click on an annotation: its commit, selected in the Git panel.
    pub(super) fn show_annotated_commit(&mut self, window: WindowId, line: usize) {
        let buffer = self.editor.window(window).document.buffer();
        let commit = buffer
            .path()
            .and_then(|path| self.annotations.files.get(path)?.line(line));
        let Some(hash) = commit.map(|commit| commit.hash.clone()) else {
            return;
        };
        self.show_commit(&hash);
    }
}
