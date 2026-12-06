//! The terminal's cell size in pixels: read at start-up and on every resize, because images
//! are sized in cells and a wrong cell size makes the preview reserve the wrong room.

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static CELL_SIZE: Cell<(u32, u32)> = const { Cell::new(DEFAULT) };
}

/// The common cell size, until (or unless) the terminal answers.
const DEFAULT: (u32, u32) = (9, 18);

/// The cell size in pixels, width first.
pub fn get() -> (u32, u32) {
    CELL_SIZE.get()
}

/// Reads the cell size from the window's size in pixels, which the terminal reports beside
/// its size in cells (`TIOCGWINSZ`) and keeps up to date as its font changes size: no
/// question to ask, so it is read again on every resize. Whether the terminal gave one.
pub fn refresh() -> bool {
    // SAFETY: TIOCGWINSZ only fills in the `winsize` it is given
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) } != 0 {
        return false;
    }
    match from_window(size.ws_col, size.ws_row, size.ws_xpixel, size.ws_ypixel) {
        Some(cell) => {
            CELL_SIZE.set(cell);
            true
        }
        None => false,
    }
}

/// The cell size in a window of `columns` x `rows` cells and `width` x `height` pixels;
/// `None` when the terminal leaves the pixels at zero.
fn from_window(columns: u16, rows: u16, width: u16, height: u16) -> Option<(u32, u32)> {
    (columns > 0 && rows > 0 && width >= columns && height >= rows)
        .then(|| (u32::from(width / columns), u32::from(height / rows)))
}

/// Asks the terminal for its cell size (`CSI 16 t`) and reads the answer
/// (`ESC [ 6 ; height ; width t`) straight from stdin, before anything else reads it.
/// Needs raw mode already on: in canonical mode the answer would sit in the line buffer
/// until a newline. Keeps the default when the terminal does not answer.
pub fn query(timeout: Duration) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if out.write_all(b"\x1b[16t").is_err() || out.flush().is_err() {
        return;
    }
    let deadline = Instant::now() + timeout;
    let mut answer = Vec::new();
    while Instant::now() < deadline {
        let millis = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        let mut poll = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut poll, 1, millis) } <= 0 {
            return;
        }
        let mut bytes = [0u8; 64];
        let read = unsafe { libc::read(0, bytes.as_mut_ptr().cast(), bytes.len()) };
        if read <= 0 {
            return;
        }
        answer.extend_from_slice(&bytes[..read as usize]);
        if let Some(size) = parse(&answer) {
            CELL_SIZE.set(size);
            return;
        }
    }
}

/// The answer `ESC [ 6 ; height ; width t` inside `answer`, as (width, height).
fn parse(answer: &[u8]) -> Option<(u32, u32)> {
    let mut at = answer.windows(3).position(|window| window == b"\x1b[6")? + 3;
    if *answer.get(at)? != b';' {
        return None;
    }
    at += 1;
    let height = number(answer, &mut at)?;
    if *answer.get(at)? != b';' {
        return None;
    }
    at += 1;
    let width = number(answer, &mut at)?;
    if *answer.get(at)? != b't' {
        return None;
    }
    Some((width, height))
}

/// The digits at `at`, moved past them.
fn number(answer: &[u8], at: &mut usize) -> Option<u32> {
    let start = *at;
    while answer.get(*at).is_some_and(u8::is_ascii_digit) {
        *at += 1;
    }
    if *at == start {
        return None;
    }
    std::str::from_utf8(&answer[start..*at]).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_gives_the_cell_size() {
        assert_eq!(parse(b"\x1b[6;18;9t"), Some((9, 18)));
        assert_eq!(parse(b"noise\x1b[6;20;10tmore"), Some((10, 20)));
        // a wrong shape or a missing answer keeps the default
        assert_eq!(parse(b"\x1b[6;18t"), None);
        assert_eq!(parse(b"\x1b[6;a;b t"), None);
        assert_eq!(parse(b""), None);
        assert_eq!(DEFAULT, (9, 18));
    }

    #[test]
    fn the_window_in_pixels_gives_the_cell_size() {
        assert_eq!(from_window(80, 24, 800, 480), Some((10, 20)));
        // a terminal that does not fill in the pixels says nothing
        assert_eq!(from_window(80, 24, 0, 0), None);
        assert_eq!(from_window(0, 0, 800, 480), None);
    }
}
