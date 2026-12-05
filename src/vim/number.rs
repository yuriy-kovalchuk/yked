//! `Ctrl+A` / `Ctrl+X`: the numbers they find on a line and change, as Neovim's default
//! 'nrformats' (`bin,hex`) reads them: decimal (a `-` before it makes it negative), `0x` hex
//! and `0b` binary.

/// A number in a line: its chars `start..end`, prefix and sign included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Number {
    pub start: usize,
    pub end: usize,
    radix: u32,
}

/// The first number in `line` that ends after column `from` (the one under the cursor, or
/// the next).
pub fn find(line: &[char], from: usize) -> Option<Number> {
    let mut i = 0;
    while i < line.len() {
        let number = at(line, i);
        match number {
            Some(number) if number.end > from => return Some(number),
            Some(number) => i = number.end,
            None => i += 1,
        }
    }
    None
}

/// The number starting at `i`, if one does.
fn at(line: &[char], i: usize) -> Option<Number> {
    let digits_from = |start: usize, radix: u32| {
        (start..line.len())
            .find(|&j| !line[j].is_digit(radix))
            .unwrap_or(line.len())
    };
    let prefix = line
        .get(i + 1)
        .map(|c| c.to_ascii_lowercase())
        .filter(|_| line[i] == '0');
    for (letter, radix) in [('x', 16), ('b', 2)] {
        if prefix == Some(letter) && line.get(i + 2).is_some_and(|c| c.is_digit(radix)) {
            let end = digits_from(i + 2, radix);
            return Some(Number {
                start: i,
                end,
                radix,
            });
        }
    }
    if line[i].is_ascii_digit() {
        let start = if i > 0 && line[i - 1] == '-' {
            i - 1
        } else {
            i
        };
        return Some(Number {
            start,
            end: digits_from(i, 10),
            radix: 10,
        });
    }
    None
}

impl Number {
    /// The number's text after adding `delta`. Hex and binary wrap around as unsigned 64-bit
    /// numbers and keep their width and letter case; a decimal with leading zeros keeps its
    /// width.
    pub fn added(&self, line: &[char], delta: i64) -> String {
        let text: String = line[self.start..self.end].iter().collect();
        if self.radix == 10 {
            let negative = text.starts_with('-');
            let digits = text.trim_start_matches('-');
            let value = digits.parse::<i128>().unwrap_or(i128::MAX);
            let value = if negative { -value } else { value };
            let new = value.saturating_add(i128::from(delta));
            let width = if digits.len() > 1 && digits.starts_with('0') {
                digits.len()
            } else {
                0
            };
            let sign = if new < 0 { "-" } else { "" };
            return format!("{sign}{:0width$}", new.unsigned_abs());
        }
        let (prefix, digits) = text.split_at(2);
        let value = u64::from_str_radix(digits, self.radix).unwrap_or(u64::MAX);
        let new = value.wrapping_add_signed(delta);
        let width = digits.len();
        let body = match self.radix {
            16 if digits.chars().any(|c| c.is_ascii_uppercase()) => format!("{new:0width$X}"),
            16 => format!("{new:0width$x}"),
            _ => format!("{new:0width$b}"),
        };
        format!("{prefix}{body}")
    }
}
