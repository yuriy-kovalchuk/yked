//! The kitty graphics protocol's escape sequences — the only place they are written, so a
//! wrong detail is fixed here and nowhere else.
//!
//! An image is sent once as one or more APC blocks: `ESC _G` key=value pairs, a `;`, then part
//! of the base64 payload, ended by `ESC \`. Each place it shows is then a placement of it: `p=`
//! names the placement within the image, `c=` and `r=` give its size in cells, `y=` and `h=`
//! the pixel rows it shows. The protocol places at the cursor, so [`place_at`] moves the cursor
//! first; `C=1` keeps the cursor there, and `q=2` keeps the terminal from answering.

/// Moves the cursor to a cell, so the image placed next lands on it.
pub fn place_at(x: u16, y: u16) -> String {
    format!("\x1b[{};{}H", y + 1, x + 1)
}

/// Sends the image's bytes under `id`, without showing it. A payload longer than one block
/// is split, as the protocol allows; the first block carries the parameters and every later
/// one only `m=`.
pub fn transmit(id: u32, base64: &str) -> String {
    const CHUNK: usize = 4096;
    // the protocol's only compressed format is PNG (f=100); others are refused earlier
    let head = format!("a=t,f=100,q=2,i={id}");
    if base64.len() <= CHUNK {
        return format!("\x1b_G{head};{base64}\x1b\\");
    }
    let mut out = format!("\x1b_G{head},m=1;{}\x1b\\", &base64[..CHUNK]);
    let mut at = CHUNK;
    while at < base64.len() {
        let end = (at + CHUNK).min(base64.len());
        let more = if end == base64.len() { '0' } else { '1' };
        out += &format!("\x1b_Gm={more};{}\x1b\\", &base64[at..end]);
        at = end;
    }
    out
}

/// Where one placement of an image goes: the cells it is stretched over (`None`: its own
/// size in pixels, unstretched), the image's pixel rows it shows when only a slice of it
/// fits, and how far down its first cell it starts, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Put {
    pub placement: u32,
    pub cells: Option<(u16, u16)>,
    /// The first pixel row and how many, when not the whole image.
    pub source_rows: Option<(u32, u32)>,
    pub offset_y: u32,
}

/// Shows the image `id`, already sent, at the cursor. A placement with the same id is
/// replaced: that is how one moves.
pub fn place(id: u32, put: Put) -> String {
    let Put {
        placement,
        cells,
        source_rows,
        offset_y,
    } = put;
    let cells = cells.map_or_else(String::new, |(c, r)| format!(",c={c},r={r}"));
    let crop = source_rows.map_or_else(String::new, |(y, h)| format!(",y={y},h={h}"));
    let offset = if offset_y > 0 {
        format!(",Y={offset_y}")
    } else {
        String::new()
    };
    format!("\x1b_Ga=p,i={id},p={placement},q=2,C=1{cells}{crop}{offset}\x1b\\")
}

/// Takes one placement of the image `id` off the screen, keeping its bytes for others.
/// `d=i` must be said: without it `d` means `a`, every placement on the screen.
pub fn delete_placement(id: u32, placement: u32) -> String {
    format!("\x1b_Ga=d,d=i,i={id},p={placement},q=2\x1b\\")
}

/// Takes the image `id` off the screen and frees its bytes.
pub fn delete(id: u32) -> String {
    format!("\x1b_Ga=d,d=I,i={id},q=2\x1b\\")
}

/// Takes every image off the screen and frees their bytes.
pub fn delete_all() -> String {
    "\x1b_Ga=d,d=A,q=2\x1b\\".to_string()
}

/// Keeps the cursor where drawing left it while the images move it to place themselves.
pub const SAVE_CURSOR: &str = "\x1b7";
pub const RESTORE_CURSOR: &str = "\x1b8";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_sent_once_and_placed_in_cells() {
        assert_eq!(transmit(1, "Zm9v"), "\x1b_Ga=t,f=100,q=2,i=1;Zm9v\x1b\\");
        let put = Put {
            placement: 2,
            cells: Some((40, 10)),
            source_rows: None,
            offset_y: 0,
        };
        assert_eq!(place(1, put), "\x1b_Ga=p,i=1,p=2,q=2,C=1,c=40,r=10\x1b\\");
        // at its own size, nothing stretches it; it can start down its first cell
        let natural = Put {
            cells: None,
            offset_y: 7,
            ..put
        };
        assert_eq!(place(1, natural), "\x1b_Ga=p,i=1,p=2,q=2,C=1,Y=7\x1b\\");
    }

    #[test]
    fn a_slice_of_an_image_names_its_pixel_rows() {
        let put = Put {
            placement: 1,
            cells: Some((8, 3)),
            source_rows: Some((120, 90)),
            offset_y: 0,
        };
        assert_eq!(
            place(7, put),
            "\x1b_Ga=p,i=7,p=1,q=2,C=1,c=8,r=3,y=120,h=90\x1b\\"
        );
    }

    #[test]
    fn a_long_payload_is_split_into_blocks() {
        let payload = "x".repeat(9000);
        let out = transmit(2, &payload);
        let blocks: Vec<&str> = out
            .split("\x1b\\")
            .filter(|block| !block.is_empty())
            .collect();
        assert_eq!(blocks.len(), 3);
        assert!(blocks[0].starts_with("\x1b_Ga=t,f=100,q=2,i=2,m=1;"));
        assert!(blocks[1].starts_with("\x1b_Gm=1;"));
        assert!(blocks[2].starts_with("\x1b_Gm=0;"));
        // every byte of the payload went out
        let sent: usize = blocks
            .iter()
            .map(|block| block.split_once(';').unwrap().1.len())
            .sum();
        assert_eq!(sent, 9000);
    }

    #[test]
    fn deleting_names_one_placement_one_image_or_all_of_them() {
        // d=i: only this placement; a bare a=d would take every placement on screen
        assert_eq!(delete_placement(7, 2), "\x1b_Ga=d,d=i,i=7,p=2,q=2\x1b\\");
        assert_eq!(delete(7), "\x1b_Ga=d,d=I,i=7,q=2\x1b\\");
        assert_eq!(delete_all(), "\x1b_Ga=d,d=A,q=2\x1b\\");
    }

    #[test]
    fn the_cursor_moves_to_the_cell_below_and_right_of_zero() {
        assert_eq!(place_at(0, 0), "\x1b[1;1H");
        assert_eq!(place_at(9, 29), "\x1b[30;10H");
    }
}
