//! What a picture comes from: a file, or a drawing yked made. The rest of `graphics` lays out,
//! decodes, caches and sends both alike.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::payload::Stamp;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Picture {
    File(PathBuf),
    #[cfg_attr(not(feature = "mermaid"), allow(dead_code))]
    Drawing(Arc<Drawing>),
}

/// An SVG that is in no file, and the pixels it is shown at.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Drawing {
    pub svg: String,
    pub width: u32,
    pub height: u32,
}

/// More than this is not shown: encoding and sending it would cost more than it is worth.
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;

impl Picture {
    /// What changes when the picture does, or `None` when it is no file or too large to show. A
    /// drawing never changes: another one is another picture.
    pub fn stamp(&self) -> Option<Stamp> {
        match self {
            Self::File(path) => {
                let meta = std::fs::metadata(path).ok()?;
                if !meta.is_file() || meta.len() > MAX_BYTES {
                    return None;
                }
                Some((meta.modified().ok()?, meta.len()))
            }
            Self::Drawing(drawing) => Some((SystemTime::UNIX_EPOCH, drawing.svg.len() as u64)),
        }
    }

    /// How much memory keeping it takes.
    pub fn weight(&self) -> usize {
        match self {
            Self::File(_) => 0,
            Self::Drawing(drawing) => drawing.svg.len(),
        }
    }

    /// Its first bytes, which is all a format is read from.
    pub fn head(&self) -> Option<Vec<u8>> {
        const LENGTH: usize = 64;
        let bytes = match self {
            Self::File(path) => {
                let mut bytes = vec![0; LENGTH];
                let read = std::fs::File::open(path)
                    .ok()?
                    .read(&mut bytes)
                    .unwrap_or(0);
                bytes.truncate(read);
                bytes
            }
            Self::Drawing(drawing) => drawing.svg.bytes().take(LENGTH).collect(),
        };
        (!bytes.is_empty()).then_some(bytes)
    }

    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self {
            Self::File(path) => std::fs::read(path).ok(),
            Self::Drawing(drawing) => Some(drawing.svg.clone().into_bytes()),
        }
    }

    /// The folder what it names is read from.
    #[cfg(feature = "svg")]
    pub fn folder(&self) -> &Path {
        match self {
            Self::File(path) => super::folder_of(path),
            Self::Drawing(_) => Path::new("."),
        }
    }
}

impl From<PathBuf> for Picture {
    fn from(path: PathBuf) -> Self {
        Self::File(path)
    }
}

impl From<&PathBuf> for Picture {
    fn from(path: &PathBuf) -> Self {
        Self::File(path.clone())
    }
}

impl From<&Path> for Picture {
    fn from(path: &Path) -> Self {
        Self::File(path.to_path_buf())
    }
}

impl From<&Picture> for Picture {
    fn from(picture: &Picture) -> Self {
        picture.clone()
    }
}
