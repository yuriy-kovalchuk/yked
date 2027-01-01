//! Where the dates on a chart's axis are.

use super::date::{DAY, Duration, HOUR, MINUTE, Moment, SECOND, WEEK, month_of, month_start};

/// From one date on the axis to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Fixed(Moment),
    Months(i64),
}

impl Step {
    /// Reads `2week`; `None` for what Mermaid has no such unit for.
    pub fn read(text: &str) -> Option<Self> {
        let unit = text.find(|c: char| c.is_ascii_alphabetic())?;
        let (count, unit) = text.split_at(unit);
        let unit = match unit {
            "millisecond" => "ms",
            "second" => "s",
            "minute" => "m",
            "hour" => "h",
            "day" => "d",
            "week" => "w",
            "month" => "M",
            _ => return None,
        };
        let count: u32 = count.trim().parse().ok().filter(|&count| count > 0)?;
        Some(match Duration::read(&format!("{count}{unit}"))? {
            Duration::Fixed(length) => Self::Fixed(length),
            Duration::Months(months, _) => Self::Months(months),
        })
    }

    /// The smallest step that puts no more than `most` dates on `length`.
    pub fn for_length(length: Moment, most: Moment) -> Self {
        const STEPS: [Moment; 19] = [
            1,
            10,
            100,
            SECOND,
            5 * SECOND,
            15 * SECOND,
            30 * SECOND,
            MINUTE,
            5 * MINUTE,
            15 * MINUTE,
            30 * MINUTE,
            HOUR,
            3 * HOUR,
            6 * HOUR,
            12 * HOUR,
            DAY,
            2 * DAY,
            WEEK,
            2 * WEEK,
        ];
        const MONTHS: [i64; 15] = [
            1, 3, 6, 12, 24, 60, 120, 240, 600, 1200, 2400, 6000, 12_000, 24_000, 60_000,
        ];
        let fixed = STEPS.iter().find(|&&step| length / step < most);
        if let Some(&step) = fixed {
            return Self::Fixed(step);
        }
        let fits = |&&months: &&i64| length / (months * 30 * DAY) < most;
        Self::Months(*MONTHS.iter().find(fits).unwrap_or(&120_000))
    }

    /// The dates from `start` to `end`; weeks start on `week_start`. `None` when there are more
    /// than a chart has room for.
    pub fn ticks(self, start: Moment, end: Moment, week_start: usize) -> Option<Vec<Moment>> {
        const MOST: i64 = 1000;
        let (first, last, at): (i64, i64, Box<dyn Fn(i64) -> Moment>) = match self {
            Self::Fixed(step) => {
                // 1970 started on a Thursday
                let from = if step % WEEK == 0 {
                    (week_start as i64 - 4) * DAY
                } else {
                    0
                };
                let first = (start - from).div_euclid(step);
                let last = (end - from).div_euclid(step);
                (first, last, Box::new(move |n| from + n * step))
            }
            Self::Months(step) => {
                let first = month_of(start).div_euclid(step);
                let last = month_of(end).div_euclid(step);
                (first, last, Box::new(move |n| month_start(n * step)))
            }
        };
        if last - first > MOST {
            return None;
        }
        let all = (first..=last).map(at);
        Some(all.filter(|at| (start..=end).contains(at)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::gantt::date::{days_from, written};

    #[test]
    fn ticks_are_on_round_dates() {
        let (start, end) = (days_from(2022, 10, 5) * DAY, days_from(2022, 12, 3) * DAY);
        let shown = |step: Step, week_start| {
            let ticks = step.ticks(start, end, week_start).unwrap();
            let written = ticks.iter().map(|&at| written(at, "%a %m-%d"));
            written.take(2).collect::<Vec<_>>()
        };
        let week = Step::read("1week").unwrap();
        assert_eq!(shown(week, 1), ["Mon 10-10", "Mon 10-17"]);
        assert_eq!(shown(week, 0), ["Sun 10-09", "Sun 10-16"]);
        assert_eq!(
            shown(Step::read("1month").unwrap(), 0),
            ["Tue 11-01", "Thu 12-01"]
        );
        assert_eq!(Step::read("1decade"), None);
        assert_eq!(Step::read("0day"), None);
        assert_eq!(Step::Fixed(1).ticks(start, end, 0), None);
    }

    #[test]
    fn no_length_has_more_dates_than_asked_for() {
        for days in [0, 1, 3, 20, 100, 1000, 30_000, 3_000_000] {
            for extra in [0, 1, 50_000] {
                let length = days * DAY + extra;
                let ticks = Step::for_length(length, 9).ticks(0, length, 0).unwrap();
                assert!(ticks.len() <= 11, "{} in {days} days", ticks.len());
            }
        }
    }
}
