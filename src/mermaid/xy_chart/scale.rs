//! Numbers along an axis: where each is, and which are written beside it.

/// A range of numbers, which is never empty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
}

impl Scale {
    pub fn new(a: f64, b: f64) -> Self {
        let (min, max) = (a.min(b), a.max(b));
        // a number that is its own next one would be a range of nothing
        let room = (min.abs() * 1e-6).max(1e-9);
        if max - min > room {
            Self { min, max }
        } else {
            Self {
                min: min - room.max(0.5),
                max: max + room.max(0.5),
            }
        }
    }

    /// Where `value` is, from 0 at the start to 1 at the end.
    pub fn part(self, value: f64) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
    }

    /// About `most` round numbers in the range, as they are written.
    pub fn ticks(self, most: usize) -> Vec<(f64, String)> {
        let rough = (self.max - self.min) / most.max(1) as f64;
        let power = rough.log10().floor();
        let ten = 10_f64.powf(power);
        let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * ten);
        let step = steps.into_iter().find(|&step| step >= rough);
        let step = step.unwrap_or(10.0 * ten);
        let first = (self.min / step).ceil();
        let count = ((self.max - first * step) / step + 1e-6).floor().max(0.0) as usize;
        let decimals = (-step.log10().floor()).clamp(0.0, 12.0) as usize;
        (0..=count.min(2 * most))
            .map(|index| {
                let value = (first + index as f64) * step;
                (value, written(value, decimals))
            })
            .collect()
    }
}

/// A number with so many decimals; one with very many digits in short.
fn written(value: f64, decimals: usize) -> String {
    if value.abs() >= 1e15 {
        return format!("{value:e}");
    }
    let text = format!("{value:.decimals$}");
    // what rounds to nothing has no sign
    if text
        .trim_start_matches('-')
        .bytes()
        .all(|b| matches!(b, b'0' | b'.'))
    {
        return text.trim_start_matches('-').to_string();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_numbers_in_the_range() {
        let ticks = |a, b| {
            let ticks = Scale::new(a, b).ticks(5);
            ticks
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(ticks(0.0, 50.0), "0 10 20 30 40 50");
        assert_eq!(ticks(4000.0, 11_000.0), "4000 6000 8000 10000");
        assert_eq!(ticks(0.0, 0.3), "0.0 0.1 0.2 0.3");
        assert_eq!(ticks(-1.0, 1.0), "-1.0 -0.5 0.0 0.5 1.0");
        for (a, b) in [
            (7.0, 7.0),
            (0.0, 0.0),
            (1e99, 1e99),
            (-1e99, 1e99),
            (0.0, 1e-30),
        ] {
            let count = Scale::new(a, b).ticks(5).len();
            assert!((1..=11).contains(&count), "{count} from {a} to {b}");
        }
    }
}
