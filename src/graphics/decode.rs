//! Turning the images the terminal cannot show as they are into PNG: decoded, scaled to the
//! pixels they are shown at, and encoded again. A 12-megapixel JPEG takes about 150 ms, so one
//! worker thread does it and [`super::payload`] only ever takes a finished result.

use std::cell::RefCell;
#[cfg(feature = "svg")]
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

#[cfg(feature = "images")]
use super::payload::Format;
use super::payload::{Stamp, Target};
use super::picture::Picture;

/// One image to make: the picture, and the pixels to make it at.
#[derive(Clone, PartialEq, Eq)]
pub struct Job {
    pub picture: Picture,
    pub stamp: Stamp,
    pub target: Target,
}

thread_local! {
    // The worker, started with the first image that needs it. Results wait in it until the
    // drawing path asks, which is every frame an image is on screen.
    static WORKER: RefCell<Worker> = RefCell::new(Worker::start());
}

/// What the worker answers with: the frames, or `None` for a file it cannot make one from.
struct Worker {
    /// The thread's end of the jobs, or `None` when no thread could be started.
    jobs: Option<mpsc::Sender<Job>>,
    done: mpsc::Receiver<(Job, Option<Vec<Made>>)>,
    queued: Vec<Job>,
}

/// One frame the worker made: its PNG, and how long it shows (zero for a still image).
pub type Made = (Vec<u8>, Duration);

impl Worker {
    fn start() -> Self {
        let (jobs, asked): (mpsc::Sender<Job>, mpsc::Receiver<Job>) = mpsc::channel();
        let (done, results) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("yked image".into())
            .spawn(move || {
                for job in asked {
                    // a job that cannot be made is answered too, so it is not asked for again
                    let frames = to_frames(&job.picture, job.target);
                    if done.send((job, frames)).is_err() {
                        break;
                    }
                }
            })
            .is_ok();
        Self {
            jobs: started.then_some(jobs),
            done: results,
            queued: Vec::new(),
        }
    }
}

/// Queues `job`, unless one for the same file and size is already there. `false` when there
/// is no worker, so the image can be given up on.
pub fn queue(job: Job) -> bool {
    WORKER.with(|worker| {
        let mut worker = worker.borrow_mut();
        let Some(jobs) = worker.jobs.clone() else {
            return false;
        };
        if worker.queued.contains(&job) {
            // one for the same file and size is already on its way
            return true;
        }
        worker.queued.push(job.clone());
        jobs.send(job).is_ok()
    })
}

/// Whether jobs are queued that the worker has not answered yet.
pub fn is_working() -> bool {
    WORKER.with(|worker| !worker.borrow().queued.is_empty())
}

/// The jobs the worker has answered since the last call, each with its frames.
pub fn finished() -> Vec<(Job, Option<Vec<Made>>)> {
    WORKER.with(|worker| {
        let mut worker = worker.borrow_mut();
        let mut done = Vec::new();
        while let Ok((job, frames)) = worker.done.try_recv() {
            worker.queued.retain(|queued| *queued != job);
            done.push((job, frames));
        }
        done
    })
}

/// The file's frames for `target` pixels: every frame of an animated GIF or WebP, or the one
/// PNG of anything else; `None` when it is no image yked shows.
fn to_frames(picture: &Picture, target: Target) -> Option<Vec<Made>> {
    #[cfg(feature = "images")]
    if let Some(frames) = picture.bytes().and_then(|bytes| animation(&bytes, target)) {
        return Some(frames);
    }
    Some(vec![(to_png(picture, target)?, Duration::ZERO)])
}

/// More frames than this, or more PNG bytes, and only the first frame shows: the terminal
/// keeps every frame, and a long film would take its memory and the time to send it.
#[cfg(feature = "images")]
const MAX_FRAMES: usize = 1000;
#[cfg(feature = "images")]
const MAX_ANIMATION_BYTES: usize = 32 * 1024 * 1024;

/// An animated GIF's or WebP's frames, each scaled to `target` as a still image is, with how
/// long each shows; `None` for a still image, or an animation too large to keep.
#[cfg(feature = "images")]
fn animation(bytes: &[u8], target: Target) -> Option<Vec<Made>> {
    use image::AnimationDecoder;
    let cursor = std::io::Cursor::new(bytes);
    let frames = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Gif => image::codecs::gif::GifDecoder::new(cursor)
            .ok()?
            .into_frames(),
        image::ImageFormat::WebP => {
            let decoder = image::codecs::webp::WebPDecoder::new(cursor).ok()?;
            if !decoder.has_animation() {
                return None;
            }
            decoder.into_frames()
        }
        _ => return None,
    };
    let mut made = Vec::new();
    let mut bytes_made = 0;
    for frame in frames {
        let frame = frame.ok()?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let delay = Duration::from_millis(u64::from(numerator / denominator.max(1)));
        let png = png(&scaled(frame.into_buffer().into(), target))?;
        bytes_made += png.len();
        if made.len() == MAX_FRAMES || bytes_made > MAX_ANIMATION_BYTES {
            return None;
        }
        made.push((png, shown_for(delay)));
    }
    (made.len() > 1).then_some(made)
}

/// How long a frame shows: what the file says, except that browsers show a frame asking for
/// 10 ms or less for 100 ms, and old GIFs count on it.
#[cfg(feature = "images")]
fn shown_for(delay: Duration) -> Duration {
    if delay <= Duration::from_millis(10) {
        Duration::from_millis(100)
    } else {
        delay
    }
}

/// The file as PNG for `target` pixels, or `None` when it is no image yked shows.
#[cfg(feature = "images")]
fn to_png(picture: &Picture, target: Target) -> Option<Vec<u8>> {
    let bytes = picture.bytes()?;
    match super::payload::format(&bytes)? {
        // a PNG is sent as it is and never queued
        Format::Png => None,
        Format::Raster => raster(&bytes, target),
        #[cfg(feature = "svg")]
        Format::Svg => svg(picture.folder(), &bytes, target),
    }
}

/// Without a decoder nothing can be made: every file the terminal cannot show is refused.
#[cfg(not(feature = "images"))]
fn to_png(_picture: &Picture, _target: Target) -> Option<Vec<u8>> {
    None
}

/// A raster image's size as it shows: a JPEG turned by its EXIF, which swaps its sides, so a
/// phone photo is laid out the way it is drawn.
#[cfg(feature = "images")]
pub fn size(picture: &Picture) -> Option<(u32, u32)> {
    use image::{ImageDecoder, ImageFormat};
    let bytes = picture.bytes()?;
    let is_jpeg = matches!(image::guess_format(&bytes), Ok(ImageFormat::Jpeg));
    let mut cursor = std::io::Cursor::new(bytes);
    let (width, height) = if is_jpeg {
        // a JPEG's sides as it shows: its EXIF turns it, and a turn of 90 or 270 degrees,
        // however it is combined with a flip, swaps them
        let mut decoder = image::codecs::jpeg::JpegDecoder::new(&mut cursor).ok()?;
        let swapped = matches!(
            decoder.orientation().ok()?,
            image::metadata::Orientation::Rotate90
                | image::metadata::Orientation::Rotate270
                | image::metadata::Orientation::Rotate90FlipH
                | image::metadata::Orientation::Rotate270FlipH
        );
        let (width, height) = decoder.dimensions();
        if swapped {
            (height, width)
        } else {
            (width, height)
        }
    } else {
        image::ImageReader::new(&mut cursor)
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?
    };
    (width > 0 && height > 0).then_some((width, height))
}

/// The file's pixels, a JPEG turned the way its EXIF says.
#[cfg(feature = "images")]
fn pixels(bytes: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    if matches!(image::guess_format(bytes), Ok(image::ImageFormat::Jpeg)) {
        let mut decoder =
            image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes)).ok()?;
        let orientation = decoder.orientation().ok()?;
        let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
        image.apply_orientation(orientation);
        return Some(image);
    }
    image::load_from_memory(bytes).ok()
}

/// A raster image scaled down to `target`, never up: the terminal scales the cells the image
/// takes, so more pixels than that would only cost memory.
#[cfg(feature = "images")]
fn raster(bytes: &[u8], target: Target) -> Option<Vec<u8>> {
    png(&scaled(pixels(bytes)?, target))
}

/// `image` scaled down to `target`, never up.
#[cfg(feature = "images")]
fn scaled(image: image::DynamicImage, target: Target) -> image::DynamicImage {
    use image::GenericImageView;
    let (width, height) = image.dimensions();
    if width > target.0 || height > target.1 {
        return image.resize_exact(
            target.0.max(1),
            target.1.max(1),
            image::imageops::FilterType::Lanczos3,
        );
    }
    image
}

/// An SVG's size in pixels, from its root's own size, and whether the root names one: with
/// only a `viewBox` (or a width in percent) the size is the `viewBox`'s, which gives the shape
/// and nothing more.
#[cfg(feature = "svg")]
pub fn svg_size(picture: &Picture) -> Option<(u32, u32, bool)> {
    let bytes = picture.bytes()?;
    let size = tree_of(picture.folder(), &bytes)?.size();
    let (width, height) = (size.width().round() as u32, size.height().round() as u32);
    let sized = names_its_size(std::str::from_utf8(&bytes).ok()?);
    (width > 0 && height > 0).then_some((width, height, sized))
}

/// Whether the SVG's root gives its width or height as a length, as a browser reads it: a
/// root with a `viewBox` and neither (or only percentages) has a shape but no size. Without a
/// `viewBox` it has no shape either, and keeps the size usvg gives it.
#[cfg(feature = "svg")]
fn names_its_size(text: &str) -> bool {
    let Ok(document) = resvg::usvg::roxmltree::Document::parse(text) else {
        return true;
    };
    let root = document.root_element();
    let is_length = |name| {
        root.attribute(name)
            .is_some_and(|value: &str| !value.trim().ends_with('%'))
    };
    root.attribute("viewBox").is_none() || is_length("width") || is_length("height")
}

/// Whether there is a font to write with: without one a drawing has no words.
#[cfg(feature = "mermaid")]
pub fn has_fonts() -> bool {
    FONTS.with(|fonts| !fonts.is_empty())
}

/// An SVG that is in `folder` as a tree, when it is one yked will draw. A drawing missing a part of the
/// file is no drawing of it, so one that loses an `<image>` or a word is refused, and the file's
/// own text stays: the layout asks this too, so a picture is never laid out that cannot come.
#[cfg(feature = "svg")]
fn tree_of(folder: &Path, bytes: &[u8]) -> Option<resvg::usvg::Tree> {
    let text = std::str::from_utf8(bytes).ok()?;
    let folder = folder.canonicalize().ok()?;
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // the fonts are found once for the whole run: it takes tens of milliseconds
    let options = resvg::usvg::Options {
        fontdb: FONTS.with(|fonts| fonts.clone()),
        resources_dir: Some(folder.clone()),
        image_href_resolver: href_resolver(&folder, std::sync::Arc::clone(&refused)),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(text, &options).ok()?;
    if refused.load(std::sync::atomic::Ordering::Relaxed) || lost_words(text, &tree) {
        return None;
    }
    Some(tree)
}

/// An SVG drawn at `target`: it is vector, so it is rendered at the size it is shown and stays
/// sharp at any zoom. Like a raster image it fills `target`, which whole cells make only nearly
/// its shape: kept to its shape, it would leave a strip of the background along one side.
#[cfg(feature = "svg")]
fn svg(folder: &Path, bytes: &[u8], target: Target) -> Option<Vec<u8>> {
    let tree = tree_of(folder, bytes)?;
    let size = tree.size();
    let (width, height) = (target.0.max(1), target.1.max(1));
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    // much SVG is black line art on transparency, which would vanish on a dark background
    pixmap.fill(resvg::tiny_skia::Color::from_rgba8(255, 255, 255, 255));
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(
            width as f32 / size.width().max(1.0),
            height as f32 / size.height().max(1.0),
        ),
        &mut pixmap.as_mut(),
    );
    let image = image::RgbaImage::from_raw(width, height, pixmap.take())?;
    png(&image.into())
}

// The system fonts, loaded once for the worker thread: finding them takes tens of ms.
// Text whose family is missing falls back to the database's generic families, which fontconfig
// aliases name; where those name a family the machine has not installed, every such word would
// be dropped, so a family it does have stands in.
#[cfg(feature = "svg")]
thread_local! {
    static FONTS: std::sync::Arc<resvg::usvg::fontdb::Database> = {
        use resvg::usvg::fontdb::{Database, Family, Query};
        let mut database = Database::new();
        database.load_system_fonts();
        let generic = || {
            Query {
                families: &[Family::Serif],
                ..Default::default()
            }
        };
        let stands_in = database
            .faces()
            .next()
            .and_then(|face| face.families.first())
            .map(|(name, _)| name.clone());
        if database.query(&generic()).is_none()
            && let Some(name) = stands_in
        {
            database.set_serif_family(name);
        }
        std::sync::Arc::new(database)
    };
}

/// Whether the drawing lost words the file has: usvg drops a `<text>` it cannot set with any
/// font, and a diagram without its labels is not the diagram.
#[cfg(feature = "svg")]
fn lost_words(text: &str, tree: &resvg::usvg::Tree) -> bool {
    text.contains("<text") && !has_words(tree.root())
}

/// Whether there is text in `group`, or in a group in it.
#[cfg(feature = "svg")]
fn has_words(group: &resvg::usvg::Group) -> bool {
    use resvg::usvg::Node;
    group.children().iter().any(|node| match node {
        Node::Text(_) => true,
        Node::Group(inner) => has_words(inner),
        _ => false,
    })
}

/// The file an `<image href>` names, when it is one next to the SVG. A path that leaves the
/// folder is refused, so an SVG opened from elsewhere cannot read the file system.
#[cfg(feature = "svg")]
fn next_to(folder: &Path, href: &str) -> Option<Vec<u8>> {
    let full = std::fs::canonicalize(folder.join(href)).ok()?;
    if !full.starts_with(folder) {
        return None;
    }
    // as for a picture by itself: a regular file, and not a huge one
    let picture = Picture::File(full);
    picture.stamp()?;
    picture.bytes()
}

/// An SVG's `<image href>`: the picture next to it, and nothing else. `refused` is set for a
/// reference that could not be read, so the caller can give up on a drawing with a hole in it
/// rather than show part of it.
#[cfg(feature = "svg")]
fn href_resolver(
    folder: &Path,
    refused: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> resvg::usvg::ImageHrefResolver<'static> {
    use std::sync::atomic::Ordering;
    let folder = folder.to_path_buf();
    resvg::usvg::ImageHrefResolver {
        resolve_data: resvg::usvg::ImageHrefResolver::default_data_resolver(),
        resolve_string: Box::new(move |href: &str, _: &resvg::usvg::Options| {
            let picture =
                next_to(&folder, href).and_then(|bytes| match image::guess_format(&bytes) {
                    Ok(image::ImageFormat::Jpeg) => {
                        Some(resvg::usvg::ImageKind::JPEG(bytes.into()))
                    }
                    Ok(image::ImageFormat::Png) => Some(resvg::usvg::ImageKind::PNG(bytes.into())),
                    Ok(image::ImageFormat::Gif) => Some(resvg::usvg::ImageKind::GIF(bytes.into())),
                    Ok(image::ImageFormat::WebP) => {
                        Some(resvg::usvg::ImageKind::WEBP(bytes.into()))
                    }
                    _ => None,
                });
            if picture.is_none() {
                refused.store(true, Ordering::Relaxed);
            }
            picture
        }),
    }
}

/// The image as PNG bytes, the one format the kitty protocol carries (`f=100`).
#[cfg(feature = "images")]
fn png(image: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(bytes)
}

#[cfg(all(test, feature = "images"))]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;
    /// A file holding a `width`\u00d7`height` image of `format`, for the tests to decode.
    fn written(
        dir: &crate::testing::TempDir,
        name: &str,
        format: image::ImageFormat,
        width: u32,
        height: u32,
    ) -> PathBuf {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut std::io::Cursor::new(&mut bytes), format)
            .unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[cfg(feature = "svg")]
    const RED: image::Rgba<u8> = image::Rgba([255, 0, 0, 255]);
    #[cfg(feature = "svg")]
    const GREEN: image::Rgba<u8> = image::Rgba([0, 128, 0, 255]);
    #[cfg(feature = "svg")]
    const WHITE: image::Rgba<u8> = image::Rgba([255, 255, 255, 255]);

    /// The PNG's pixels, as the tests look at them.
    fn pixels_of(png: &[u8]) -> image::RgbaImage {
        image::load_from_memory(png).unwrap().into_rgba8()
    }

    #[test]
    fn every_format_the_terminal_cannot_show_is_turned_into_a_png() {
        let dir = crate::testing::TempDir::new("decode-formats");
        for (name, format) in [
            ("a.jpg", image::ImageFormat::Jpeg),
            ("b.gif", image::ImageFormat::Gif),
            ("c.webp", image::ImageFormat::WebP),
            ("d.bmp", image::ImageFormat::Bmp),
        ] {
            let path = written(&dir, name, format, 4, 2);
            let png = to_png(&Picture::from(&path), (8, 4)).expect("decodable");
            let pixels = pixels_of(&png);
            assert_eq!((pixels.width(), pixels.height()), (4, 2), "{name}");
            assert_eq!(
                size(&Picture::from(&path)).unwrap(),
                (4, 2),
                "{name}'s size"
            );
        }
    }

    /// An animated GIF in `dir`: one 4×2 frame per colour, each shown for its delay in ms.
    pub(crate) fn animated(dir: &crate::testing::TempDir, frames: &[([u8; 3], u32)]) -> PathBuf {
        let mut bytes = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for &([r, g, b], delay) in frames {
                let buffer = image::RgbaImage::from_pixel(4, 2, image::Rgba([r, g, b, 255]));
                let delay = image::Delay::from_numer_denom_ms(delay, 1);
                encoder
                    .encode_frame(image::Frame::from_parts(buffer, 0, 0, delay))
                    .unwrap();
            }
        }
        let path = dir.join("animated.gif");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn an_animated_gif_gives_every_frame_and_how_long_it_shows() {
        let dir = crate::testing::TempDir::new("decode-animated");
        let path = animated(&dir, &[([255, 0, 0], 50), ([0, 0, 255], 0)]);
        let frames = to_frames(&Picture::from(&path), (8, 4)).unwrap();
        let delays: Vec<_> = frames.iter().map(|(_, delay)| delay.as_millis()).collect();
        // a frame asking for no time shows for 100 ms, as in a browser
        assert_eq!(delays, [50, 100]);
        assert_eq!(pixels_of(&frames[0].0).get_pixel(1, 1).0[..3], [255, 0, 0]);
        assert_eq!(pixels_of(&frames[1].0).get_pixel(1, 1).0[..3], [0, 0, 255]);
        // a GIF of one frame is a still image
        let still = written(&dir, "still.gif", image::ImageFormat::Gif, 4, 2);
        assert_eq!(
            to_frames(&Picture::from(&still), (8, 4)).unwrap()[0].1,
            Duration::ZERO
        );
    }

    #[test]
    fn an_image_is_scaled_down_to_the_pixels_it_is_shown_at() {
        let dir = crate::testing::TempDir::new("decode-scale");
        let path = written(&dir, "big.jpg", image::ImageFormat::Jpeg, 40, 20);
        let pixels = pixels_of(&to_png(&Picture::from(&path), (10, 5)).unwrap());
        assert_eq!((pixels.width(), pixels.height()), (10, 5));
        // never up: a smaller target leaves the image alone
        let pixels = pixels_of(&to_png(&Picture::from(&path), (80, 40)).unwrap());
        assert_eq!((pixels.width(), pixels.height()), (40, 20));
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_is_drawn_at_the_size_it_is_shown() {
        let dir = crate::testing::TempDir::new("decode-svg");
        let path = drawn(
            &dir,
            "a.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
                  <rect width="40" height="20" fill="#ff0000"/></svg>"##,
        );
        let pixels = pixels_of(&to_png(&Picture::from(&path), (10, 5)).unwrap());
        assert_eq!((pixels.width(), pixels.height()), (10, 5));
        assert_eq!(pixels.get_pixel(5, 2), &RED);
        // its own size is read from the markup, for laying it out
        assert_eq!(super::super::payload::info(&path).unwrap().width, 40);
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_fills_the_cells_it_is_drawn_in_without_a_strip_of_background() {
        // whole cells are only nearly its shape: 40×20 drawn into 10×6 pixels
        let dir = crate::testing::TempDir::new("decode-svg-fill");
        let path = drawn(
            &dir,
            "wide.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
                  <rect width="40" height="20" fill="#ff0000"/></svg>"##,
        );
        let pixels = pixels_of(&to_png(&Picture::from(&path), (10, 6)).unwrap());
        assert_eq!((pixels.width(), pixels.height()), (10, 6));
        assert_eq!(pixels.get_pixel(5, 5), &RED, "the last row is background");
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_with_only_a_view_box_has_a_shape_but_no_size() {
        let svg =
            |attributes: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}/>"#);
        assert!(!names_its_size(&svg(r#"viewBox="0 0 48 24""#)));
        assert!(!names_its_size(&svg(
            r#"viewBox="0 0 48 24" width="100%" height="100%""#
        )));
        assert!(names_its_size(&svg(r#"viewBox="0 0 48 24" width="48""#)));
        assert!(names_its_size(&svg(r#"viewBox="0 0 48 24" height="2em""#)));
        // without a viewBox there is no shape to fill with either
        assert!(names_its_size(&svg("")));
    }

    #[test]
    fn a_decoded_image_asks_for_a_redraw_when_it_is_ready() {
        use super::super::payload::{self, Load};
        let dir = crate::testing::TempDir::new("decode-redraw");
        let path = written(&dir, "a.gif", image::ImageFormat::Gif, 4, 2);
        assert!(matches!(payload::load(&path, (4, 2)), Load::Pending));
        // the screen waits for it, and draws again once it is there, without a key
        assert!(payload::is_decoding());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !payload::take_finished() {
            assert!(std::time::Instant::now() < deadline, "it never arrived");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!payload::is_decoding());
        assert!(matches!(payload::load(&path, (4, 2)), Load::Ready(_)));
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_is_drawn_on_a_light_background() {
        // much SVG is black line art on transparency, which would vanish on a dark editor
        let dir = crate::testing::TempDir::new("decode-svg-background");
        let path = drawn(
            &dir,
            "plain.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>"##,
        );
        let pixels = pixels_of(&to_png(&Picture::from(&path), (8, 8)).unwrap());
        assert_eq!(pixels.get_pixel(4, 4), &WHITE);
    }

    #[cfg(feature = "svg")]
    #[test]
    fn the_words_in_an_svg_are_drawn() {
        let dir = crate::testing::TempDir::new("decode-svg-text");
        let path = drawn(
            &dir,
            "words.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20">
                  <text x="2" y="16" font-size="14" fill="#000000">Hi</text></svg>"##,
        );
        let pixels = pixels_of(&to_png(&Picture::from(&path), (40, 10)).unwrap());
        assert!(
            (0..40).any(|x| (0..10).any(|y| pixels.get_pixel(x, y).0[0] < 128)),
            "the words are missing: the build has no font support"
        );
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_with_a_picture_it_may_not_read_is_not_drawn_at_all() {
        let dir = crate::testing::TempDir::new("decode-svg-images");
        let green: image::DynamicImage =
            image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 128, 0, 255])).into();
        let mut bytes = Vec::new();
        green
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let folder = dir.join("sub");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("near.png"), &bytes).unwrap();
        std::fs::write(dir.join("secret.png"), &bytes).unwrap();
        let markup = |href: &str| {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><image href="{href}" width="8" height="8"/></svg>"##
            )
        };
        // a picture next to the SVG is drawn
        let inside = drawn(&dir, "sub/inside.svg", &markup("near.png"));
        let pixels = pixels_of(&to_png(&Picture::from(&inside), (8, 8)).unwrap());
        assert_eq!(
            pixels.get_pixel(4, 4),
            &GREEN,
            "a file next to the SVG is drawn"
        );
        // one the SVG may not read leaves a hole in the drawing, so there is no drawing:
        // an SVG opened from elsewhere must not read its way out of its own folder, and a
        // diagram missing a part of itself is not shown as part of a diagram
        for (name, href) in [
            ("sub/outside.svg", "../secret.png"),
            ("sub/missing.svg", "gone.png"),
            ("sub/web.svg", "https://example.com/a.png"),
        ] {
            let path = drawn(&dir, name, &markup(href));
            assert!(
                to_png(&Picture::from(&path), (8, 8)).is_none(),
                "{name} was drawn without the picture it asks for"
            );
        }
    }

    #[cfg(feature = "svg")]
    #[test]
    #[cfg(feature = "svg")]
    fn words_in_a_group_are_not_lost() {
        // the library counts only those outside every group
        let markup = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><g transform="translate(2 2)"><g><text x="2" y="16">Hi</text></g></g></svg>"##;
        let options = resvg::usvg::Options {
            fontdb: FONTS.with(|fonts| fonts.clone()),
            ..Default::default()
        };
        let tree = resvg::usvg::Tree::from_str(markup, &options).unwrap();
        assert!(!lost_words(markup, &tree));
    }

    #[test]
    fn an_svg_whose_words_are_lost_is_recognised() {
        let markup = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><text x="2" y="16">Hi</text></svg>"##;
        // usvg drops a <text> it has no font for, and an empty database is a machine with none
        let without_fonts =
            resvg::usvg::Tree::from_str(markup, &resvg::usvg::Options::default()).unwrap();
        assert!(lost_words(markup, &without_fonts));
        // a drawing with no words in it loses none, whatever the fonts are
        let shapes = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>"##;
        assert!(!lost_words(shapes, &without_fonts));
    }

    /// An SVG file in `dir`, as the tests draw it.
    #[cfg(feature = "svg")]
    fn drawn(dir: &crate::testing::TempDir, name: &str, markup: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, markup).unwrap();
        path
    }

    #[test]
    fn a_jpeg_is_laid_out_and_drawn_the_way_its_exif_says() {
        let dir = crate::testing::TempDir::new("decode-exif");
        let plain = written(&dir, "plain.jpg", image::ImageFormat::Jpeg, 4, 2);
        // the same file with an APP1 segment saying "turn 90 degrees" (EXIF orientation 6),
        // as a phone writes it
        let mut exif = b"Exif\0\0II*\0".to_vec();
        exif.extend_from_slice(&8u32.to_le_bytes());
        exif.extend_from_slice(&[1, 0]);
        exif.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
        exif.extend_from_slice(&0u32.to_le_bytes());
        let length = (exif.len() + 2) as u16;
        let plain_bytes = std::fs::read(&plain).unwrap();
        let mut turned = vec![
            0xFF,
            0xD8,
            0xFF,
            0xE1,
            length.to_be_bytes()[0],
            length.to_be_bytes()[1],
        ];
        turned.extend_from_slice(&exif);
        turned.extend_from_slice(&plain_bytes[2..]);
        let path = dir.join("turned.jpg");
        std::fs::write(&path, turned).unwrap();

        // 4 wide and 2 tall in the file, so 2 wide and 4 tall as it shows
        assert_eq!(size(&Picture::from(&plain)).unwrap(), (4, 2));
        assert_eq!(size(&Picture::from(&path)).unwrap(), (2, 4));
        let pixels = pixels_of(&to_png(&Picture::from(&path), (8, 8)).unwrap());
        assert_eq!((pixels.width(), pixels.height()), (2, 4));
    }

    /// A GIF whose header still gives its size but whose pixels are gone.
    fn broken(dir: &crate::testing::TempDir) -> PathBuf {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(4, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Gif,
            )
            .unwrap();
        for byte in bytes.iter_mut().skip(40).take(8) {
            *byte = !*byte;
        }
        let path = dir.join("broken.gif");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn an_image_the_worker_cannot_make_is_refused_not_left_pending() {
        let dir = crate::testing::TempDir::new("decode-broken");
        let path = broken(&dir);
        // its size reads, so it is laid out and asked for; the worker's "no" must arrive and
        // be remembered, or every frame would ask again for ever
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match super::super::payload::load(&path, (8, 8)) {
                super::super::payload::Load::Failed => break,
                super::super::payload::Load::Ready(payload) => {
                    panic!("a broken image was sent: {:?}", payload.frames.len());
                }
                super::super::payload::Load::Pending => {
                    assert!(std::time::Instant::now() < deadline, "it stayed pending");
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    }

    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_reads_only_files_of_a_sensible_size() {
        let dir = crate::testing::TempDir::new("svg-next-to");
        let pipe = dir.join("waiting.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let (send, receive) = std::sync::mpsc::channel();
        let folder = dir.to_path_buf();
        std::thread::spawn(move || send.send(next_to(&folder, "waiting.png").is_none()));
        let wait = std::time::Duration::from_secs(2);
        assert_eq!(receive.recv_timeout(wait), Ok(true), "a pipe is no picture");
        let large = std::fs::File::create(dir.join("large.png")).unwrap();
        large.set_len(super::super::picture::MAX_BYTES + 1).unwrap();
        assert!(next_to(&dir, "large.png").is_none());
    }
}
