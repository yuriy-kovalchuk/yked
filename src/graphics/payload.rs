//! One image file: what format it is, its size in pixels for laying it out ([`info`]), and the
//! PNG bytes to send ([`load`]). What the terminal cannot decode itself is turned into PNG by
//! a worker ([`super::decode`]), because decoding takes long enough that drawing must not wait
//! for it; both are cached while neither the file nor the size it is shown at changes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use super::decode;
use super::picture::Picture;

/// The pixels an image is decoded and encoded at: the cells it is shown in, times the
/// terminal's cell size.
pub type Target = (u32, u32);

/// What a file's first bytes say it is. The extension only decides how a tab opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    /// The terminal decodes it, so it is sent as it is.
    Png,
    /// A decoder has to turn it into pixels: the kitty protocol carries PNG alone.
    #[cfg(feature = "images")]
    Raster,
    /// Vector, so it is drawn at the size it is shown.
    #[cfg(feature = "svg")]
    Svg,
}

/// The formats whose files open as an image tab instead of as text. SVG is not one of them: it
/// is text, and stays editable.
pub fn opens_as_an_image_tab(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
            )
        })
}

/// An image ready to send: its frames, and the file's stamp, which changes when the file does.
#[derive(Clone, Debug)]
pub struct Payload {
    /// One for a still image; every frame of an animated GIF or WebP, in order.
    pub frames: Rc<[Frame]>,
    pub stamp: Stamp,
    /// The PNG's height in pixels, which a slice's rows are counted in: the file's own for a
    /// PNG sent as it is, the size it was made at for one decoded and scaled.
    pub height: u32,
}

impl Payload {
    /// A still image's one frame.
    fn still(png: &[u8], stamp: Stamp, height: u32) -> Self {
        Self {
            frames: Rc::new([Frame {
                base64: encode(png).into(),
                delay: Duration::ZERO,
            }]),
            stamp,
            height,
        }
    }

    /// How much of the cache it takes: its frames' base64.
    fn len(&self) -> usize {
        self.frames.iter().map(|frame| frame.base64.len()).sum()
    }
}

/// One picture of an image: its PNG as base64 (shared, so a copy is cheap), and how long it
/// shows before the next, for a frame of an animation.
#[derive(Clone, Debug)]
pub struct Frame {
    pub base64: Rc<str>,
    pub delay: Duration,
}

/// When the file was last changed and its length.
pub type Stamp = (SystemTime, u64);

/// What [`load`] has for an image now.
#[derive(Debug)]
pub enum Load {
    /// The PNG bytes to send.
    Ready(Payload),
    /// The worker is decoding it; the text placeholder stays until the next frame.
    Pending,
    /// It cannot be shown.
    Failed,
}

/// A cached image's key: the picture, when it changed, and the size it was made at.
type Key = (Picture, Stamp, Target);

/// How much encoded image data stays cached: the least recently used goes first. Images
/// on screen are used every frame, so they stay; one larger than this is kept alone.
const CACHE_BYTES: usize = 64 * 1024 * 1024;

/// More pictures that cannot be shown than this are not remembered.
const MAX_REFUSED: usize = 1024;

/// The encoded images, oldest use first, and the keys already refused.
#[derive(Default)]
struct Cache {
    entries: Vec<(Key, Payload)>,
    bytes: usize,
    /// Files that could not be shown, so they are not decoded again every frame.
    refused: Vec<Key>,
}

impl Cache {
    /// The cached image at `key` if the file has not changed since, marked as just used.
    fn get(&mut self, key: &Key) -> Option<Payload> {
        let at = self.entries.iter().position(|(cached, _)| cached == key)?;
        let entry = self.entries.remove(at);
        let payload = entry.1.clone();
        self.entries.push(entry);
        Some(payload)
    }

    /// Keeps `payload`, replacing an older one for the same file, then drops the least recently
    /// used until the rest fit in `budget`.
    fn insert(&mut self, key: Key, payload: Payload, budget: usize) {
        if let Some(at) = self
            .entries
            .iter()
            .position(|(cached, _)| cached.0 == key.0)
        {
            self.drop_entry(at);
        }
        self.bytes += key.0.weight() + payload.len();
        self.entries.push((key, payload));
        while self.bytes > budget && self.entries.len() > 1 {
            self.drop_entry(0);
        }
    }

    fn drop_entry(&mut self, at: usize) {
        let (key, payload) = self.entries.remove(at);
        self.bytes -= key.0.weight() + payload.len();
    }

    /// Remembers that `key` cannot be shown.
    fn refuse(&mut self, key: &Key) {
        if !self.refused.contains(key) {
            if self.refused.len() == MAX_REFUSED {
                self.refused.remove(0);
            }
            self.refused.push(key.clone());
        }
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

/// What laying an image out or keeping it on screen needs: its size in pixels, and the
/// file's stamp, which tells whether the bytes the terminal holds are still the file's.
pub struct Info {
    pub width: u32,
    pub height: u32,
    /// Whether the file names its own size. An SVG with only a `viewBox` (or a width in
    /// percent) has none, only a shape, and fills the width it is given, as in a browser.
    pub sized: bool,
    pub stamp: Stamp,
}

/// The size of `picture`, from its header only, without decoding it; `None` for
/// what [`load`] would refuse. Drawing asks every frame, so the sizes are kept: an SVG's is
/// read by parsing its markup.
pub fn info(picture: impl Into<Picture>) -> Option<Info> {
    let picture = picture.into();
    let stamp = picture.stamp()?;
    if let Picture::Drawing(drawing) = &picture {
        return Some(Info {
            width: drawing.width,
            height: drawing.height,
            sized: true,
            stamp,
        });
    }
    let key = (picture, stamp);
    if let Some((width, height, sized)) = SIZES.with_borrow(|sizes| sizes.get(&key).copied()) {
        return Some(Info {
            width,
            height,
            sized,
            stamp,
        });
    }
    let (width, height, sized) = size(&key.0)?;
    SIZES.with_borrow_mut(|sizes| {
        if sizes.len() >= CACHED_SIZES {
            sizes.clear();
        }
        sizes.insert(key, (width, height, sized));
    });
    Some(Info {
        width,
        height,
        sized,
        stamp,
    })
}

/// More sizes than this are not kept: drawing reads them again every frame, and an image
/// that changes leaves its size behind anyway.
const CACHED_SIZES: usize = 1024;

thread_local! {
    static SIZES: RefCell<HashMap<(Picture, Stamp), Size>> = RefCell::default();
}

/// An image's width and height in pixels, and whether the file names them ([`Info::sized`]).
type Size = (u32, u32, bool);

/// The image's size in pixels, and whether the file names it ([`Info::sized`]). Only a PNG's
/// comes from bytes already read; the others need their header, which is all a decoder reads
/// to say how big they are.
fn size(picture: &Picture) -> Option<Size> {
    if let Picture::Drawing(drawing) = picture {
        return Some((drawing.width, drawing.height, true));
    }
    let first = picture.head()?;
    let sized = |(width, height)| (width, height, true);
    match format(&first)? {
        Format::Png => png_size(&first).map(sized),
        #[cfg(feature = "images")]
        Format::Raster => decode::size(picture).map(sized),
        #[cfg(feature = "svg")]
        Format::Svg => decode::svg_size(picture),
    }
}

/// What the file's first bytes say it is; `None` for a file that is no image yked shows. The
/// extension is not looked at: a `.png` that holds a JPEG is still shown.
pub(super) fn format(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some(Format::Png);
    }
    #[cfg(feature = "images")]
    // only the formats the build has a decoder for are named
    if image::guess_format(bytes).is_ok() {
        return Some(Format::Raster);
    }
    #[cfg(feature = "svg")]
    if is_svg(bytes) {
        return Some(Format::Svg);
    }
    None
}

/// An SVG is text: an optional byte order mark and whitespace, then the XML declaration or
/// the root element.
#[cfg(feature = "svg")]
fn is_svg(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<?xml") || text.starts_with("<svg")
}

/// `picture` as PNG for `target` pixels, or what the worker owes for it.
pub fn load(picture: impl Into<Picture>, target: Target) -> Load {
    let picture = picture.into();
    let Some(stamp) = picture.stamp() else {
        return Load::Failed;
    };
    let key = (picture, stamp, target);
    take_finished();
    let cached = CACHE.with_borrow_mut(|cache| {
        cache
            .get(&key)
            .map(Load::Ready)
            .or_else(|| cache.refused.contains(&key).then_some(Load::Failed))
    });
    if let Some(load) = cached {
        return load;
    }
    // a PNG needs no decoding: the terminal decodes it, so there is nothing to wait for
    if let Some(payload) = png_as_it_is(&key) {
        return Load::Ready(payload);
    }
    if !decode::queue(decode::Job {
        picture: key.0.clone(),
        stamp,
        target,
    }) {
        CACHE.with_borrow_mut(|cache| cache.refuse(&key));
        return Load::Failed;
    }
    Load::Pending
}

/// Takes in what the worker has answered since the last call, so it is ready to send; true
/// when something arrived, which is a reason to draw again.
pub fn take_finished() -> bool {
    let finished = decode::finished();
    let arrived = !finished.is_empty();
    for (job, frames) in finished {
        let made = (job.picture.clone(), job.stamp, job.target);
        let payload = frames
            .filter(|frames| !frames.is_empty())
            .map(|frames| Payload {
                height: png_size(&frames[0].0).map_or(job.target.1, |(_, height)| height),
                frames: frames
                    .iter()
                    .map(|(png, delay)| Frame {
                        base64: encode(png).into(),
                        delay: *delay,
                    })
                    .collect(),
                stamp: job.stamp,
            });
        CACHE.with_borrow_mut(|cache| match payload {
            Some(payload) => cache.insert(made, payload, CACHE_BYTES),
            None => cache.refuse(&made),
        });
    }
    arrived
}

/// Whether the worker still owes images, so the screen waits for them.
pub fn is_decoding() -> bool {
    decode::is_working()
}

/// The file as it is when it is a PNG: the terminal decodes that one itself. Only its first
/// bytes are read to find that out, so a file that is no PNG is not read whole every frame.
fn png_as_it_is(key: &Key) -> Option<Payload> {
    let first = key.0.head()?;
    if format(&first)? != Format::Png {
        return None;
    }
    let bytes = key.0.bytes()?;
    let (_, height) = png_size(&bytes)?;
    let payload = Payload::still(&bytes, key.1, height);
    CACHE.with_borrow_mut(|cache| cache.insert(key.clone(), payload.clone(), CACHE_BYTES));
    Some(payload)
}

/// Drops `picture` from the cache, as the budget would, for tests.
#[cfg(test)]
pub(crate) fn forget(picture: impl Into<Picture>) {
    let picture = picture.into();
    CACHE.with_borrow_mut(|cache| {
        if let Some(at) = cache.entries.iter().position(|(key, _)| key.0 == picture) {
            cache.bytes -= cache.entries.remove(at).1.len();
        }
        cache.refused.retain(|key| key.0 != picture);
    });
}

/// Whether `picture` is encoded and cached, for tests.
#[cfg(test)]
pub(crate) fn is_encoded(picture: impl Into<Picture>) -> bool {
    let picture = picture.into();
    CACHE.with_borrow(|cache| cache.entries.iter().any(|(key, _)| key.0 == picture))
}

/// A PNG's size in pixels; `None` for anything else, or a file claiming a zero side.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return None;
    }
    // the IHDR chunk's width and height, big endian, at bytes 16 to 24
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A PNG header the parser accepts, with its size where IHDR keeps it, for tests.
#[cfg(test)]
pub(crate) fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    bytes.extend_from_slice(&[0, 0, 0, 13]);
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// The bytes as standard base64, padding included, as the protocol wants them.
fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = u32::from(chunk[0]) << 16
            | u32::from(chunk.get(1).copied().unwrap_or(b'\0')) << 8
            | u32::from(chunk.get(2).copied().unwrap_or(b'\0'));
        out.push(ALPHABET[(group >> 18) as usize & 63] as char);
        out.push(ALPHABET[(group >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(group >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[group as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
impl Load {
    /// The payload, or a panic: a test that asks for an image it cannot have has a bug.
    fn payload(&self) -> Payload {
        match self {
            Load::Ready(payload) => payload.clone(),
            other => panic!("expected a payload, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::picture;
    use super::*;

    #[test]
    fn the_extension_names_an_image() {
        assert!(opens_as_an_image_tab(Path::new("a.PNG")));
        assert!(opens_as_an_image_tab(Path::new("b.jpeg")));
        assert!(opens_as_an_image_tab(Path::new("c.jpg")));
        for name in ["d.rs", "e", "f.svg"] {
            assert!(!opens_as_an_image_tab(Path::new(name)));
        }
        // an SVG is text and stays editable, so it is not one of these
        for name in ["g.gif", "h.webp", "i.bmp"] {
            assert!(opens_as_an_image_tab(Path::new(name)));
        }
    }

    #[test]
    fn png_sizes_are_read_and_nothing_else() {
        assert_eq!(png_size(&png_bytes(80, 40)), Some((80, 40)));
        // a file claiming a zero side is not an image
        assert_eq!(png_size(&png_bytes(0, 40)), None);
        assert_eq!(png_size(b"GIF89a no more"), None);
    }

    #[test]
    fn the_format_is_sniffed_from_the_bytes_not_the_name() {
        assert_eq!(format(&png_bytes(8, 8)), Some(Format::Png));
        assert_eq!(format(b"not an image"), None);
        // a text file is no image, however it is named
        assert_eq!(format(b"plain text"), None);
        #[cfg(feature = "svg")]
        {
            assert_eq!(format(b"<?xml version=\"1.0\"?><svg/>"), Some(Format::Svg));
            assert_eq!(format("\u{feff}  <svg/>".as_bytes()), Some(Format::Svg));
        }
    }

    #[test]
    fn the_base64_matches_the_standard() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_size_is_read_from_the_header_without_decoding_the_image() {
        let dir = crate::testing::TempDir::new("image-info");
        let path = dir.join("a.png");
        let mut bytes = png_bytes(16, 8);
        bytes.extend(std::iter::repeat_n(7, 4096));
        std::fs::write(&path, bytes).unwrap();
        let found = info(&path).unwrap();
        assert_eq!((found.width, found.height), (16, 8));
        assert!(!is_encoded(&path), "nothing was encoded for its size");
        assert_eq!(load(&path, (16, 8)).payload().stamp, found.stamp);
        assert!(is_encoded(&path));
        // too large to send is too large to lay out: the two agree
        let large = dir.join("large.png");
        let mut bytes = png_bytes(16, 8);
        bytes.resize(picture::MAX_BYTES as usize + 1, 0);
        std::fs::write(&large, bytes).unwrap();
        assert!(info(&large).is_none());
        // not an image at all
        std::fs::write(dir.join("text.png"), "not an image").unwrap();
        assert!(info(dir.join("text.png")).is_none());
    }

    #[test]
    fn the_encoded_images_kept_stay_within_their_budget() {
        let frame = |length: usize| Frame {
            base64: "x".repeat(length).into(),
            delay: Duration::ZERO,
        };
        let payload = |stamp: u64| Payload {
            frames: Rc::new([frame(10)]),
            stamp: (SystemTime::UNIX_EPOCH, stamp),
            height: 1,
        };
        let key = |name: &str, stamp: u64| {
            (
                Picture::from(PathBuf::from(name)),
                (SystemTime::UNIX_EPOCH, stamp),
                (1, 1),
            )
        };
        let mut cache = Cache::default();
        let (a, b, c) = (key("a", 1), key("b", 2), key("c", 3));
        cache.insert(a.clone(), payload(1), 25);
        cache.insert(b.clone(), payload(2), 25);
        // a is used again, so b is the least recent when c needs room
        assert!(cache.get(&a).is_some());
        cache.insert(c.clone(), payload(3), 25);
        assert!(cache.get(&b).is_none(), "b made room");
        assert!(cache.get(&a).is_some());
        assert!(cache.get(&c).is_some());
        assert_eq!(cache.bytes, 20);
        // a changed file is a miss, and putting it again replaces it
        assert!(cache.get(&key("a", 9)).is_none());
        cache.insert(key("a", 9), payload(9), 25);
        assert_eq!(cache.bytes, 20);
        // one image larger than the budget is still kept, alone
        let big = Payload {
            frames: Rc::new([frame(40)]),
            ..payload(4)
        };
        cache.insert(key("b", 4), big, 25);
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes, 40);
    }

    #[test]
    fn an_image_is_read_again_when_it_changes() {
        let dir = crate::testing::TempDir::new("image-payload");
        let path = dir.join("a.png");
        std::fs::write(&path, png_bytes(16, 8)).unwrap();
        let first = load(&path, (16, 8)).payload().frames[0].base64.clone();
        // a different length changes the stamp, so the next load reads the new image
        let mut changed = png_bytes(16, 12);
        changed.extend_from_slice(b"tail");
        std::fs::write(&path, changed).unwrap();
        assert_ne!(load(&path, (16, 8)).payload().frames[0].base64, first);
    }

    #[test]
    fn a_drawing_counts_for_what_is_cached() {
        let key = |svg: &str| -> Key {
            let drawing = crate::graphics::picture::Drawing {
                svg: svg.repeat(1000),
                width: 8,
                height: 8,
            };
            let picture = Picture::Drawing(drawing.into());
            let stamp = picture.stamp().unwrap();
            (picture, stamp, (8, 8))
        };
        let payload = || Payload::still(b"png", (SystemTime::UNIX_EPOCH, 0), 8);
        let mut cache = Cache::default();
        for svg in ["a", "b", "c", "d"] {
            cache.insert(key(svg), payload(), 2500);
        }
        assert_eq!(cache.entries.len(), 2);
        assert!(cache.bytes <= 2500);
    }
}
