//! Showing images in the terminal (the Markdown preview's pictures): which terminals can,
//! how big an image is in cells, and a diff so each image is sent once and only when it
//! moves. Terminals without the kitty graphics protocol show the text placeholder instead.

pub mod cell_size;
mod decode;
pub mod payload;
mod picture;
mod protocol;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Write};
use std::ops::Range;
use std::path::Path;
use std::time::{Duration, Instant};

#[cfg(feature = "mermaid")]
pub use decode::has_fonts;
#[cfg(feature = "mermaid")]
pub use picture::Drawing;
pub use picture::Picture;

/// An image to show: which picture, and the screen cells it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub picture: Picture,
    /// The cell its first shown row starts at.
    pub x: u16,
    pub y: u16,
    /// The whole image's size in cells.
    pub width: u16,
    pub height: u16,
    /// Its rows that show: all of `0..height`, or the slice a window's edge leaves.
    pub rows: Range<u16>,
    /// Shown at its own size in pixels, standing on its cells' last row, instead of
    /// stretched over them.
    pub natural: bool,
}

impl Placement {
    /// All of the image, at `x`, `y`.
    pub fn whole(picture: impl Into<Picture>, x: u16, y: u16, width: u16, height: u16) -> Self {
        Self {
            picture: picture.into(),
            x,
            y,
            width,
            height,
            rows: 0..height,
            natural: false,
        }
    }
}

/// The folder a file's relative images are read from: its parent, and the current folder for
/// a file opened by its bare name (`yked README.md`), whose parent is empty.
pub fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

/// Whether the terminal can show images. Kitty, Ghostty and WezTerm speak the kitty
/// graphics protocol; iTerm2 has a different one that yked does not speak, and the rest
/// fall back to text.
pub fn enabled() -> bool {
    detect(|name| std::env::var(name).ok())
}

/// The variables those terminals set, and `TERM`, which Ghostty and kitty name for
/// themselves (`xterm-ghostty`, `xterm-kitty`) — the reliable signal, as the others are
/// not always in the environment. Inside tmux or screen they leak from the terminal
/// outside, but neither passes the images on.
fn detect(get: impl Fn(&str) -> Option<String>) -> bool {
    let term = get("TERM").unwrap_or_default();
    if get("TMUX").is_some() || term.starts_with("tmux") || term.starts_with("screen") {
        return false;
    }
    [
        "KITTY_WINDOW_ID",
        "GHOSTTY_RESOURCES_DIR",
        "GHOSTTY_BIN_DIR",
        "WEZTERM_EXECUTABLE",
        "WEZTERM_PANE",
    ]
    .iter()
    .any(|&name| get(name).is_some())
        || term.contains("ghostty")
        || term.contains("kitty")
}

/// An image's size in cells at `columns` columns, keeping its proportions: the terminal's
/// own cell size turns pixels into cells. With `rows`, a tall image shrinks to fit them too.
/// Whole cells rarely have the image's shape, and the terminal stretches the image to fill
/// them, so of the sizes a cell around the widest that fits, the one closest to its shape wins.
pub fn cells(width_px: u32, height_px: u32, columns: usize, rows: Option<usize>) -> (usize, usize) {
    let (cell_width, cell_height) = cell_size::get();
    let (cell_width, cell_height) = (f64::from(cell_width), f64::from(cell_height));
    let (width_px, height_px) = (f64::from(width_px.max(1)), f64::from(height_px.max(1)));
    let columns = columns.max(1);
    // how far the cells' shape is from the image's, 1 when it is the same
    let distortion = |(wide, tall): (usize, usize)| {
        let shown = wide as f64 * cell_width / (tall as f64 * cell_height);
        let real = width_px / height_px;
        (shown / real).max(real / shown)
    };
    // rows per column that keep the shape
    let ratio = cell_width * height_px / (width_px * cell_height);
    let widest = ((width_px / cell_width).ceil() as usize).clamp(1, columns);
    let mut sizes: Vec<(usize, usize)> = [widest, widest - 1]
        .into_iter()
        .filter(|&wide| wide > 0)
        .flat_map(|wide| {
            let tall = wide as f64 * ratio;
            [tall.floor(), tall.ceil()].map(|tall| (wide, (tall as usize).max(1)))
        })
        .filter(|&(_, tall)| rows.is_none_or(|rows| tall <= rows.max(1)))
        .collect();
    if sizes.is_empty() {
        // too tall at that width: as tall as the rows allow, and as wide as that keeps it
        let tall = rows.unwrap_or(1).max(1);
        let wide = tall as f64 / ratio;
        sizes = [wide.floor(), wide.ceil()]
            .map(|wide| ((wide as usize).clamp(1, columns), tall))
            .to_vec();
    }
    // the first of equals: the widest, rounded down
    sizes
        .into_iter()
        .min_by(|a, b| distortion(*a).total_cmp(&distortion(*b)))
        .expect("there is a size")
}

/// An image's cells, and whether it shows at its own size. As in a browser, an image that
/// fits in `columns` (and `rows`) is not scaled: it takes the cells that hold it, and the
/// terminal draws it pixel for pixel. One that does not fit shrinks to [`cells`].
pub fn fit(
    width_px: u32,
    height_px: u32,
    columns: usize,
    rows: Option<usize>,
) -> (usize, usize, bool) {
    let (cell_width, cell_height) = cell_size::get();
    let wide = width_px.div_ceil(cell_width).max(1) as usize;
    let tall = height_px.div_ceil(cell_height).max(1) as usize;
    if wide <= columns && rows.is_none_or(|rows| tall <= rows) {
        return (wide, tall, true);
    }
    let (wide, tall) = cells(width_px, height_px, columns, rows);
    (wide, tall, false)
}

/// A vector drawing's cells when it fills `columns` by `rows`: as large as fits, keeping its
/// shape, smaller or larger than its own size. It is drawn at those cells' pixels, so a 24
/// pixel icon fills a window as sharply as a page-sized diagram.
pub fn fill(width_px: u32, height_px: u32, columns: usize, rows: usize) -> (usize, usize) {
    let (cell_width, cell_height) = cell_size::get();
    let (width_px, height_px) = (width_px.max(1), height_px.max(1));
    // grown until it is at least as wide or as tall as the room; `cells` shrinks it to fit both
    let room_width = u32::try_from(columns)
        .unwrap_or(u32::MAX)
        .saturating_mul(cell_width);
    let room_height = u32::try_from(rows)
        .unwrap_or(u32::MAX)
        .saturating_mul(cell_height);
    let scale = room_width
        .div_ceil(width_px)
        .max(room_height.div_ceil(height_px))
        .max(1);
    cells(
        width_px.saturating_mul(scale),
        height_px.saturating_mul(scale),
        columns,
        Some(rows),
    )
}

thread_local! {
    /// What is on screen now, so `sync` sends only what changed.
    static SENT: RefCell<Sent> = RefCell::default();
}

#[derive(Default)]
struct Sent {
    /// What is placed now.
    shown: Vec<Shown>,
    /// The terminal's ids for each image, one per frame, kept for as long as yked runs.
    ids: HashMap<Held, Vec<u32>>,
    /// The images whose bytes the terminal holds.
    held: HashMap<Held, Holding>,
    next_id: u32,
}

impl Sent {
    /// Drops the ids of drawings the terminal holds no more: a file may come back, but a
    /// drawing that was edited never does.
    fn forget_drawings(&mut self) {
        let held = &self.held;
        self.ids
            .retain(|image, _| matches!(image.0, Picture::File(_)) || held.contains_key(image));
    }
}

/// One placement on screen: where, the image as the terminal got it (the file may have
/// changed or gone since), its number among the image's placements, and the frame it shows.
#[derive(Clone, PartialEq, Eq)]
struct Shown {
    placement: Placement,
    held: Held,
    number: u32,
    frame: usize,
}

/// What the terminal holds of one image: the stamp of what it got, that PNG's height in
/// pixels, how long each frame shows, and when the first frame first showed.
struct Holding {
    stamp: payload::Stamp,
    height: u32,
    delays: Vec<Duration>,
    since: Instant,
}

impl Holding {
    /// The frame that shows at `now`: an animation goes round and round from its start.
    fn frame_at(&self, now: Instant) -> usize {
        let Some(round) = self.round() else {
            return 0;
        };
        let mut into = now.saturating_duration_since(self.since).as_nanos() % round.as_nanos();
        for (frame, delay) in self.delays.iter().enumerate() {
            if into < delay.as_nanos() {
                return frame;
            }
            into -= delay.as_nanos();
        }
        0
    }

    /// How long from `now` until the next frame shows; `None` for a still image.
    fn next_frame_in(&self, now: Instant) -> Option<Duration> {
        let round = self.round()?;
        let into = now.saturating_duration_since(self.since).as_nanos() % round.as_nanos();
        let mut ends = 0;
        for delay in &self.delays {
            ends += delay.as_nanos();
            if into < ends {
                return Some(Duration::from_nanos((ends - into) as u64));
            }
        }
        Some(Duration::ZERO)
    }

    /// The time an animation takes to go round once; `None` for a still image.
    fn round(&self) -> Option<Duration> {
        let round: Duration = self.delays.iter().sum();
        (self.delays.len() > 1 && !round.is_zero()).then_some(round)
    }
}

/// What the terminal holds for one image: the picture and the pixels it was sent at, because
/// the bytes depend on both — one file shown at two sizes is two images.
type Held = (Picture, payload::Target);

/// The pixels an image is made at: its own when it is shown at its own size, and its cells
/// times the terminal's cell size when it is scaled to them. A vector drawn at the second
/// would be stretched to the cells' shape, which is not its own.
fn pixels(placement: &Placement, info: &payload::Info) -> payload::Target {
    if placement.natural {
        return (info.width, info.height);
    }
    let (cell_width, cell_height) = cell_size::get();
    (
        u32::from(placement.width) * cell_width,
        u32::from(placement.height) * cell_height,
    )
}

/// Shows exactly `desired`: a placement that did not move is left alone, one that moved or
/// resized keeps its bytes and only its placement moves, one that is gone is deleted, and a
/// file that changed is sent again. An animation's frames are all sent once, and the one due
/// now is placed. Best effort — a terminal that stops answering must not break the editor.
pub fn sync(desired: &[Placement]) {
    let mut out = io::stdout().lock();
    sync_to(desired, Instant::now(), &mut out);
    let _ = out.flush();
}

/// How long until an animation on screen shows its next frame, so the screen is drawn again
/// then; `None` while no animation shows.
pub fn next_frame_in() -> Option<Duration> {
    let now = Instant::now();
    SENT.with_borrow(|sent| {
        sent.shown
            .iter()
            .filter_map(|shown| sent.held.get(&shown.held)?.next_frame_in(now))
            .min()
    })
}

fn sync_to(desired: &[Placement], now: Instant, out: &mut impl Write) {
    let mut commands = String::new();
    SENT.with_borrow_mut(|sent| {
        let mut shown: Vec<Shown> = Vec::with_capacity(desired.len());
        for placement in desired {
            // the file's size and stamp only: its bytes are made when they must go out
            let Some(info) = payload::info(&placement.picture) else {
                continue;
            };
            let held: Held = (placement.picture.clone(), pixels(placement, &info));
            // the same image shown twice is one image with two placements
            let number = 1 + shown.iter().filter(|old| old.held == held).count() as u32;
            if sent
                .held
                .get(&held)
                .is_none_or(|holding| holding.stamp != info.stamp)
            {
                // changed on disk: the old bytes and their placements go first
                if sent.held.remove(&held).is_some() {
                    for &id in &sent.ids[&held] {
                        commands += &protocol::delete(id);
                    }
                    sent.shown.retain(|old| old.held != held);
                }
                let payload = match payload::load(&placement.picture, held.1) {
                    payload::Load::Ready(payload) => payload,
                    // the worker owes it, or it cannot be shown: the text stays
                    payload::Load::Pending | payload::Load::Failed => continue,
                };
                let ids = sent.ids.entry(held.clone()).or_default();
                while ids.len() < payload.frames.len() {
                    sent.next_id += 1;
                    ids.push(sent.next_id);
                }
                for (frame, &id) in payload.frames.iter().zip(ids.iter()) {
                    commands += &protocol::transmit(id, &frame.base64);
                }
                let holding = Holding {
                    stamp: payload.stamp,
                    height: payload.height,
                    delays: payload.frames.iter().map(|frame| frame.delay).collect(),
                    since: now,
                };
                sent.held.insert(held.clone(), holding);
            }
            let holding = &sent.held[&held];
            let frame = holding.frame_at(now);
            let here = Shown {
                placement: placement.clone(),
                held: held.clone(),
                number,
                frame,
            };
            if sent.shown.contains(&here) {
                shown.push(here);
                continue;
            }
            let ids = &sent.ids[&held];
            // the same number showing another frame is another image's placement: it goes
            for old in &sent.shown {
                if old.held == held && old.number == number && old.frame != frame {
                    commands += &protocol::delete_placement(ids[old.frame], number);
                }
            }
            // the protocol places at the cursor: move it to the cell first
            commands += &protocol::place_at(placement.x, placement.y);
            // a slice counts the rows of the pixels the terminal holds, not the file's own
            commands += &protocol::place(ids[frame], put(placement, number, holding.height));
            shown.push(here);
        }
        for gone in &sent.shown {
            let held = &gone.held;
            if shown
                .iter()
                .any(|new| new.held == *held && new.number == gone.number)
            {
                continue;
            }
            let ids = &sent.ids[held];
            if shown.iter().any(|new| new.held == *held) {
                commands += &protocol::delete_placement(ids[gone.frame], gone.number);
            }
        }
        // one that was hidden is not among those that were shown
        let gone = sent
            .held
            .extract_if(|held, _| !shown.iter().any(|new| new.held == *held));
        for (held, _) in gone {
            for &id in &sent.ids[&held] {
                commands += &protocol::delete(id);
            }
        }
        sent.shown = shown;
        sent.forget_drawings();
    });
    if !commands.is_empty() {
        // placing moves the cursor: put it back where drawing left it
        let _ = out.write_all(protocol::SAVE_CURSOR.as_bytes());
        let _ = out.write_all(commands.as_bytes());
        let _ = out.write_all(protocol::RESTORE_CURSOR.as_bytes());
    }
}

/// Takes the images off the screen but leaves their bytes with the terminal, for while
/// something is drawn over them: the next `sync` only places them again.
pub fn hide() {
    let mut out = io::stdout().lock();
    hide_to(&mut out);
    let _ = out.flush();
}

fn hide_to(out: &mut impl Write) {
    SENT.with_borrow_mut(|sent| {
        for gone in std::mem::take(&mut sent.shown) {
            let id = sent.ids[&gone.held][gone.frame];
            let _ = out.write_all(protocol::delete_placement(id, gone.number).as_bytes());
        }
    });
}

/// The placement command's parameters: its cells, and the pixel rows of a slice.
fn put(placement: &Placement, number: u32, height_px: u32) -> protocol::Put {
    let Placement {
        width,
        height,
        rows,
        natural,
        ..
    } = placement;
    if *natural {
        // pixel for pixel, its bottom on its cells' last row: the cells' rows above it are
        // a gap, and a slice is the pixels behind the rows that show
        let cell_height = cell_size::get().1;
        let gap = (u32::from(*height) * cell_height).saturating_sub(height_px);
        let from = (u32::from(rows.start) * cell_height).saturating_sub(gap);
        let to = (u32::from(rows.end) * cell_height)
            .saturating_sub(gap)
            .min(height_px);
        let source_rows =
            (from > 0 || to < height_px).then(|| (from, to.saturating_sub(from).max(1)));
        let offset_y = gap
            .saturating_sub(u32::from(rows.start) * cell_height)
            .min(cell_height.saturating_sub(1));
        return protocol::Put {
            placement: number,
            cells: None,
            source_rows,
            offset_y,
        };
    }
    let source_rows = (rows.start > 0 || rows.end < *height).then(|| {
        let (full, px) = (u64::from((*height).max(1)), u64::from(height_px));
        let from = px * u64::from(rows.start) / full;
        let to = (px * u64::from(rows.end)).div_ceil(full).min(px);
        (from as u32, (to - from).max(1) as u32)
    });
    protocol::Put {
        placement: number,
        cells: Some((*width, rows.len() as u16)),
        source_rows,
        offset_y: 0,
    }
}

/// Takes every image off the screen and forgets it, for when the preview goes away, the
/// terminal is handed back, or a resize cleared the screen (which takes the images with it).
pub fn clear() {
    let empty = SENT.with_borrow_mut(|sent| {
        let empty = sent.shown.is_empty() && sent.held.is_empty();
        sent.shown.clear();
        sent.held.clear();
        sent.forget_drawings();
        empty
    });
    if empty {
        return;
    }
    let mut out = io::stdout().lock();
    let _ = out.write_all(protocol::delete_all().as_bytes());
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn only_kitty_protocol_terminals_are_detected() {
        for name in [
            "KITTY_WINDOW_ID",
            "GHOSTTY_RESOURCES_DIR",
            "GHOSTTY_BIN_DIR",
            "WEZTERM_EXECUTABLE",
            "WEZTERM_PANE",
        ] {
            assert!(
                detect(|asked| (asked == name).then(|| "1".to_string())),
                "{name}"
            );
        }
        // TERM names the terminal for Ghostty and kitty, and is what they leave behind
        assert!(detect(
            |asked| (asked == "TERM").then(|| "xterm-ghostty".to_string())
        ));
        assert!(detect(
            |asked| (asked == "TERM").then(|| "xterm-kitty".to_string())
        ));
        // iTerm2 speaks a different protocol; a plain xterm shows text
        assert!(!detect(
            |asked| (asked == "TERM_PROGRAM").then(|| "iTerm.app".to_string())
        ));
        assert!(!detect(
            |asked| (asked == "TERM").then(|| "xterm-256color".to_string())
        ));
        assert!(!detect(|_| None));
    }

    #[test]
    fn inside_tmux_or_screen_images_are_text() {
        // the outer terminal's variables leak in, but neither passes images on
        let inside = |multiplexer: (&'static str, &'static str)| {
            move |asked: &str| match asked {
                "KITTY_WINDOW_ID" => Some("1".to_string()),
                name if name == multiplexer.0 => Some(multiplexer.1.to_string()),
                _ => None,
            }
        };
        assert!(!detect(inside(("TMUX", "/tmp/tmux-1000/default,1,0"))));
        assert!(!detect(inside(("TERM", "tmux-256color"))));
        assert!(!detect(inside(("TERM", "screen-256color"))));
    }

    #[test]
    fn images_keep_their_proportions_in_cells() {
        // 80×40 px at the default 9×18 cells: 8×2 cells, 72×36 px
        assert_eq!(cells(80, 40, 40, None), (8, 2));
        // wider than the room: clamped, and still proportional (9×2 is 81×36, 10×2 90×36)
        assert_eq!(cells(800, 400, 10, None), (9, 2));
    }

    #[test]
    fn a_drawing_fills_its_room_however_small_or_large_it_is() {
        // a 24×24 px icon in 40×10 cells of 9×18 px: 180 px tall, so 20 columns of 9 px
        assert_eq!(fill(24, 24, 40, 10), (20, 10));
        // a wide one reaches the sides first: 40 columns are 360 px, so 36 px or 2 rows tall
        assert_eq!(fill(3000, 300, 40, 10), (40, 2));
    }

    #[test]
    fn a_file_opened_by_its_bare_name_reads_images_from_the_current_folder() {
        assert_eq!(folder_of(Path::new("README.md")), Path::new("."));
        assert_eq!(folder_of(Path::new("docs/a.md")), Path::new("docs"));
        assert_eq!(folder_of(Path::new("/a.md")), Path::new("/"));
    }

    #[test]
    fn whole_cells_keep_the_images_proportions() {
        // 200×200 px at 9×18 cells: 23 columns would be 207 px for 11 rows' 198; 22 is square
        assert_eq!(cells(200, 200, 40, None), (22, 11));
        // 90×40 px: 10 columns would be 90 px for 2 rows' 36; 9×2 is 81×36, 2.25:1 exactly
        assert_eq!(cells(90, 40, 40, None), (9, 2));
        // a tiny image still takes a cell
        assert_eq!(cells(1, 1, 40, None), (1, 1));
    }

    #[test]
    fn an_image_that_fits_shows_at_its_own_size() {
        // 80×40 px at 9×18 cells: held by 9×3 cells, not stretched over them
        assert_eq!(fit(80, 40, 40, None), (9, 3, true));
        // too wide for the room, or too tall for the rows: it shrinks to whole cells
        assert_eq!(fit(800, 400, 10, None), (9, 2, false));
        assert_eq!(fit(90, 360, 40, Some(10)), (5, 10, false));
    }

    #[test]
    fn an_image_at_its_own_size_stands_on_its_last_row() {
        fresh();
        let dir = crate::testing::TempDir::new("image-natural");
        let path = png(&dir, "a.png");
        // 40 px tall in 3 rows of 18: 14 px of gap above it
        let whole = Placement {
            natural: true,
            ..Placement::whole(path.clone(), 0, 2, 9, 3)
        };
        let out = synced(std::slice::from_ref(&whole));
        assert!(out.contains("a=p,i=1,p=1,q=2,C=1,Y=14\x1b"), "{out:?}");
        // its first row scrolled out: the pixels behind the other two, 4..40
        let slice = Placement {
            rows: 1..3,
            ..whole
        };
        let out = synced(&[slice]);
        assert!(out.contains("a=p,i=1,p=1,q=2,C=1,y=4,h=36\x1b"), "{out:?}");
    }

    #[test]
    fn an_image_shown_at_its_own_size_is_made_at_its_own_pixels() {
        let dir = crate::testing::TempDir::new("image-own-size");
        let path = png(&dir, "a.png");
        let info = payload::info(&path).unwrap();
        // 80×40 px in 9×3 cells of 9×18: stretched over them that is 81×54, and a vector
        // drawn at that size would be squashed, so its own size is used instead
        let natural = Placement {
            natural: true,
            ..Placement::whole(path.clone(), 0, 0, 9, 3)
        };
        assert_eq!(pixels(&natural, &info), (80, 40));
        let scaled = Placement::whole(path, 0, 0, 9, 3);
        assert_eq!(pixels(&scaled, &info), (81, 54));
    }

    #[test]
    fn a_tall_image_shrinks_to_fit_the_rows_too() {
        // 90×360 px: 10 cells wide would be 20 tall; in 10 rows it is 5 wide, not squashed
        assert_eq!(cells(90, 360, 40, Some(10)), (5, 10));
        // one that fits is left alone
        assert_eq!(cells(80, 40, 40, Some(10)), (8, 2));
    }

    /// Runs `sync_to` from a clean slate for each test, as the state is per thread.
    fn fresh() {
        SENT.with_borrow_mut(|sent| *sent = Sent::default());
    }

    fn png(dir: &crate::testing::TempDir, name: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, payload::png_bytes(80, 40)).unwrap();
        path
    }

    /// The PNG the terminal is sent for `placement`, as the tests compare it.
    fn sent_for(placement: &Placement) -> String {
        let target = pixels(placement, &payload::info(&placement.picture).unwrap());
        match payload::load(&placement.picture, target) {
            payload::Load::Ready(payload) => payload.frames[0].base64.to_string(),
            load => panic!("the image was not ready: {load:?}"),
        }
    }

    fn synced(desired: &[Placement]) -> String {
        let mut out = Vec::new();
        sync_to(desired, Instant::now(), &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn an_unchanged_image_is_not_sent_again() {
        fresh();
        let dir = crate::testing::TempDir::new("image-sync");
        let path = png(&dir, "a.png");
        let at = |y: u16| Placement::whole(path.clone(), 0, y, 4, 2);
        let base64 = sent_for(&at(1));

        let first = synced(&[at(1)]);
        assert!(first.contains(&*base64), "the image went out");

        // the same placement: nothing new
        assert_eq!(synced(&[at(1)]), "");

        // moved: the placement is replaced, the bytes stay in the terminal
        let moved = synced(&[at(5)]);
        assert!(moved.contains(&protocol::place_at(0, 5)));
        assert!(moved.contains("a=p,i=1,p=1,"));
        assert!(!moved.contains(&*base64), "the payload went out only once");

        // gone: deleted
        assert!(synced(&[]).contains(&protocol::delete(1)));
    }

    #[test]
    fn placing_an_image_puts_the_cursor_back() {
        fresh();
        let dir = crate::testing::TempDir::new("image-cursor");
        let path = png(&dir, "a.png");
        let out = synced(&[Placement::whole(path, 3, 4, 4, 2)]);
        assert!(out.starts_with(protocol::SAVE_CURSOR), "{out:?}");
        assert!(out.ends_with(protocol::RESTORE_CURSOR), "{out:?}");
    }

    #[test]
    fn moving_one_image_leaves_the_others_on_screen() {
        fresh();
        let dir = crate::testing::TempDir::new("image-two");
        let (a, b) = (png(&dir, "a.png"), png(&dir, "b.png"));
        synced(&[
            Placement::whole(a.clone(), 0, 1, 4, 2),
            Placement::whole(b.clone(), 10, 1, 4, 2),
        ]);
        let moved = synced(&[
            Placement::whole(a, 0, 3, 4, 2),
            Placement::whole(b, 10, 1, 4, 2),
        ]);
        // no delete at all: a bare a=d would take b off the screen too
        assert!(!moved.contains("a=d"), "{moved:?}");
        assert!(moved.contains("a=p,i=1,p=1,"), "{moved:?}");
    }

    #[test]
    fn an_image_the_terminal_holds_is_not_encoded_again_to_stay_on_screen() {
        fresh();
        let dir = crate::testing::TempDir::new("image-held");
        let path = png(&dir, "a.png");
        let at = |y: u16| Placement::whole(path.clone(), 0, y, 4, 2);
        assert!(!synced(&[at(1)]).is_empty());
        // more on screen than the cache's budget pushes it out of the cache ...
        payload::forget(&path);
        // ... yet staying, or moving, needs only its placement, not its bytes again
        assert!(synced(&[at(1)]).is_empty());
        assert!(synced(&[at(3)]).contains("a=p,i=1,p=1"));
        assert!(!payload::is_encoded(&path), "nothing was encoded again");
    }

    #[test]
    fn the_same_image_twice_shows_twice() {
        fresh();
        let dir = crate::testing::TempDir::new("image-twice");
        let path = png(&dir, "a.png");
        let twice = [
            Placement::whole(path.clone(), 0, 1, 4, 2),
            Placement::whole(path.clone(), 0, 6, 4, 2),
        ];
        let out = synced(&twice);
        assert_eq!(out.matches("a=t,").count(), 1, "the bytes went once");
        assert!(out.contains("a=p,i=1,p=1,"), "{out:?}");
        assert!(out.contains("a=p,i=1,p=2,"), "{out:?}");

        // the second goes away: only its placement, the first and the bytes stay
        let out = synced(&twice[..1]);
        assert_eq!(
            out,
            format!("\x1b7{}\x1b8", protocol::delete_placement(1, 2))
        );
    }

    #[test]
    fn a_hidden_image_comes_back_without_its_bytes() {
        fresh();
        let dir = crate::testing::TempDir::new("image-hide");
        let path = png(&dir, "a.png");
        let at = [Placement::whole(path.clone(), 0, 1, 4, 2)];
        synced(&at);
        let mut out = Vec::new();
        hide_to(&mut out);
        assert_eq!(out, protocol::delete_placement(1, 1).as_bytes());
        let back = synced(&at);
        assert!(back.contains("a=p,i=1,p=1,"), "{back:?}");
        assert!(!back.contains(&*sent_for(&at[0])));
    }

    #[test]
    fn a_slice_of_an_image_shows_only_its_pixel_rows() {
        fresh();
        let dir = crate::testing::TempDir::new("image-slice");
        let path = png(&dir, "a.png");
        // 40 px over 4 rows: rows 1..3 are pixels 10..30
        let slice = Placement {
            rows: 1..3,
            ..Placement::whole(path, 0, 2, 9, 4)
        };
        let out = synced(&[slice]);
        assert!(out.contains("c=9,r=2,y=10,h=20"), "{out:?}");
    }

    #[cfg(feature = "svg")]
    #[test]
    fn a_slice_of_a_scaled_image_counts_the_rows_of_the_pixels_sent() {
        fresh();
        let dir = crate::testing::TempDir::new("image-scaled-slice");
        let path = dir.join("a.svg");
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"/>"#;
        std::fs::write(&path, svg).unwrap();
        // drawn at 9×4 cells of 9×18 px: 72 px tall, so rows 1..3 are pixels 18..54, whatever
        // the file's own 20 px
        let slice = Placement {
            rows: 1..3,
            ..Placement::whole(path, 0, 2, 9, 4)
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let out = loop {
            let out = synced(std::slice::from_ref(&slice));
            if out.contains("a=p") {
                break out;
            }
            assert!(std::time::Instant::now() < deadline, "it was never drawn");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(out.contains("c=9,r=2,y=18,h=36"), "{out:?}");
    }

    #[cfg(feature = "images")]
    #[test]
    fn an_animation_sends_its_frames_once_and_places_the_one_due() {
        fresh();
        let dir = crate::testing::TempDir::new("image-animated");
        let path = decode::tests::animated(&dir, &[([255, 0, 0], 50), ([0, 0, 255], 30)]);
        let at = [Placement::whole(path, 0, 1, 4, 2)];
        let start = Instant::now();
        let at_time = |ms: u64| {
            let mut out = Vec::new();
            sync_to(&at, start + Duration::from_millis(ms), &mut out);
            String::from_utf8(out).unwrap()
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        // the worker decodes it first; then both frames go out, and the first shows
        let first = loop {
            let out = at_time(0);
            if !out.is_empty() {
                break out;
            }
            assert!(Instant::now() < deadline, "it was never decoded");
            payload::take_finished();
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(first.matches("a=t,").count(), 2, "{first:?}");
        assert!(first.contains("a=p,i=1,p=1,"), "{first:?}");
        assert_eq!(at_time(49), "", "the first frame still shows");
        // at 50 ms the second frame takes its place, and nothing is sent again
        let second = at_time(50);
        assert!(
            second.contains(&protocol::delete_placement(1, 1)),
            "{second:?}"
        );
        assert!(second.contains("a=p,i=2,p=1,"), "{second:?}");
        assert!(!second.contains("a=t,"), "{second:?}");
        // and after the 30 ms it shows, round to the first again
        assert!(at_time(80).contains("a=p,i=1,p=1,"));
        // gone: every frame's bytes go
        let mut out = Vec::new();
        sync_to(&[], start, &mut out);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(&protocol::delete(1)) && out.contains(&protocol::delete(2)));
    }

    #[test]
    fn an_animation_asks_to_be_drawn_when_its_next_frame_is_due() {
        let holding = |delays: &[u64]| Holding {
            stamp: (std::time::SystemTime::UNIX_EPOCH, 0),
            height: 1,
            delays: delays.iter().map(|&ms| Duration::from_millis(ms)).collect(),
            since: Instant::now(),
        };
        let animation = holding(&[50, 30]);
        let ms = |ms| animation.since + Duration::from_millis(ms);
        assert_eq!(
            animation.next_frame_in(ms(10)),
            Some(Duration::from_millis(40))
        );
        assert_eq!(
            animation.next_frame_in(ms(60)),
            Some(Duration::from_millis(20))
        );
        assert_eq!(animation.frame_at(ms(60)), 1);
        assert_eq!(animation.frame_at(ms(140)), 1, "round and round");
        // a still image never asks
        assert_eq!(holding(&[0]).next_frame_in(ms(10)), None);
    }

    #[test]
    fn an_image_that_changed_its_size_or_went_leaves_the_screen() {
        let dir = crate::testing::TempDir::new("image-resized");
        let path = png(&dir, "a.png");
        let at = Placement {
            natural: true,
            ..Placement::whole(path.clone(), 0, 1, 10, 3)
        };
        let resize = || std::fs::write(&path, payload::png_bytes(60, 20)).unwrap();
        let reset = || std::fs::write(&path, payload::png_bytes(80, 40)).unwrap();

        fresh();
        synced(std::slice::from_ref(&at));
        resize();
        let sent = sent_for(&at);
        let out = synced(std::slice::from_ref(&at));
        assert!(out.contains(&protocol::delete(1)), "{out:?}");
        assert!(out.contains(&sent), "{out:?}");

        // the preview closes, or a popup opens, just after the change
        for change in [&resize as &dyn Fn(), &|| {
            std::fs::remove_file(&path).unwrap()
        }] {
            reset();
            fresh();
            synced(std::slice::from_ref(&at));
            change();
            assert!(synced(&[]).contains(&protocol::delete(1)));

            reset();
            fresh();
            synced(std::slice::from_ref(&at));
            change();
            let mut out = Vec::new();
            hide_to(&mut out);
            let out = String::from_utf8(out).unwrap();
            assert!(out.contains(&protocol::delete_placement(1, 1)), "{out:?}");
        }
    }

    #[test]
    fn an_image_that_changed_on_disk_is_sent_again() {
        fresh();
        let dir = crate::testing::TempDir::new("image-changed");
        let path = png(&dir, "a.png");
        let at = Placement::whole(path.clone(), 0, 1, 4, 2);
        synced(std::slice::from_ref(&at));
        // a different length changes the stamp
        let mut changed = payload::png_bytes(80, 40);
        changed.extend_from_slice(b"tail");
        std::fs::write(&path, changed).unwrap();
        let sent = sent_for(&at);
        let out = synced(&[at]);
        assert!(out.contains(&protocol::delete(1)), "{out:?}");
        assert!(out.contains(&sent), "{out:?}");
        assert!(out.contains("a=p,i=1,p=1,"), "{out:?}");
    }

    #[cfg(feature = "mermaid")]
    fn drawing(version: usize) -> Picture {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><!--{version}--></svg>"#
        );
        Picture::Drawing(
            Drawing {
                svg,
                width: 8,
                height: 8,
            }
            .into(),
        )
    }

    #[cfg(feature = "mermaid")]
    fn shown(placements: &[Placement]) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            sync_to(placements, Instant::now(), &mut Vec::new());
            if SENT.with_borrow(|sent| sent.shown.len() == placements.len()) {
                return;
            }
            assert!(Instant::now() < deadline, "the worker never answered");
            std::thread::sleep(Duration::from_millis(5));
            payload::take_finished();
        }
    }

    #[test]
    #[cfg(feature = "mermaid")]
    fn two_of_the_same_drawing_go_together_and_leave_nothing() {
        let at = |y: u16| Placement::whole(drawing(0), 0, y, 4, 2);
        shown(&[at(1), at(5)]);
        shown(&[]);
        assert!(SENT.with_borrow(|sent| sent.ids.is_empty()));
        // nor after everything was taken off the screen at once
        shown(&[at(1)]);
        clear();
        assert!(SENT.with_borrow(|sent| sent.ids.is_empty()));
    }

    #[test]
    fn an_image_hidden_and_then_not_wanted_is_deleted() {
        fresh();
        let dir = crate::testing::TempDir::new("image-hidden-gone");
        let at = |name: &str| [Placement::whole(png(&dir, name), 0, 1, 4, 2)];
        synced(&at("a.png"));
        hide_to(&mut Vec::new());
        let out = synced(&at("b.png"));
        assert!(out.contains(&protocol::delete(1)), "{out:?}");
        SENT.with_borrow(|sent| assert_eq!(sent.held.len(), 1));
    }
}
