//! Numbers written in a format, in the part of D3's language for them that charts use.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Format {
    has_dollar: bool,
    has_commas: bool,
    is_percent: bool,
    decimals: Option<usize>,
}

impl Format {
    /// Reads `$,.2f`, `.1%` or `$0,0`.
    pub fn read(text: &str) -> Self {
        let after = text.split_once('.').map(|(_, rest)| rest);
        let digits = after.map(|rest| {
            let end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            rest[..end].parse::<usize>().unwrap_or(0).min(20)
        });
        let is_percent = text.ends_with('%');
        // a number is cut to whole ones only when the text says so
        let is_fixed = is_percent || text.ends_with('f');
        Self {
            has_dollar: text.contains('$'),
            has_commas: text.contains(','),
            is_percent,
            decimals: digits.or(is_fixed.then_some(if is_percent { 0 } else { 6 })),
        }
    }

    pub fn written(&self, value: f64) -> String {
        let value = if self.is_percent {
            value * 100.0
        } else {
            value
        };
        let text = match self.decimals {
            Some(decimals) => format!("{value:.decimals$}"),
            None => value.to_string(),
        };
        let (whole, rest) = text.split_at(text.find('.').unwrap_or(text.len()));
        let whole = if self.has_commas {
            in_threes(whole)
        } else {
            whole.to_string()
        };
        let dollar = if self.has_dollar { "$" } else { "" };
        let percent = if self.is_percent { "%" } else { "" };
        format!("{dollar}{whole}{rest}{percent}")
    }
}

/// `1234567` as `1,234,567`.
fn in_threes(digits: &str) -> String {
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_the_format_says() {
        for (format, value, expected) in [
            (",", 1_234_567.5, "1,234,567.5"),
            (",", 100.0, "100"),
            ("$0,0", 700_000.0, "$700,000"),
            (".1%", 0.35, "35.0%"),
            ("$.2f", 1200.0, "$1200.00"),
            ("$,.2f", 1200.0, "$1,200.00"),
            (".1f", 0.25, "0.2"),
            ("", 1200.0, "1200"),
        ] {
            assert_eq!(Format::read(format).written(value), expected, "{format}");
        }
    }
}
