//! Dates for Gantt charts: reading and writing them in the formats Mermaid has, and counting on
//! from one. A [`Moment`] is milliseconds since 1970, in whatever zone the chart is meant.

pub type Moment = i64;

pub const SECOND: Moment = 1000;
pub const MINUTE: Moment = 60 * SECOND;
pub const HOUR: Moment = 60 * MINUTE;
pub const DAY: Moment = 24 * HOUR;
pub const WEEK: Moment = 7 * DAY;

/// Dates and durations stay within this many milliseconds of 1970, some 9,000 years.
const FURTHEST: Moment = 9_000 * 365 * DAY;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The days from 1970 to a date. Years are counted from March, so a leap day ends one.
pub fn days_from(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The year, month and day some days after 1970.
fn date_of(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The day of the week, from Sunday, which is 0.
pub fn weekday(at: Moment) -> usize {
    (at.div_euclid(DAY) + 4).rem_euclid(7) as usize
}

/// The start of the month that is `months` after the year 0.
pub fn month_start(months: i64) -> Moment {
    days_from(months.div_euclid(12), months.rem_euclid(12) + 1, 1) * DAY
}

/// The month `at` is in, counted from the year 0.
pub fn month_of(at: Moment) -> i64 {
    let (year, month, _) = date_of(at.div_euclid(DAY));
    year * 12 + month - 1
}

/// The same day and time some months later, or the last day of a month too short for it.
fn months_later(at: Moment, months: i64) -> Moment {
    let (_, _, day) = date_of(at.div_euclid(DAY));
    let month = month_of(at) + months;
    let length = (month_start(month + 1) - month_start(month)) / DAY;
    month_start(month) + (day.min(length) - 1) * DAY + at.rem_euclid(DAY)
}

/// A length of time: `3d`, `1.5h`, `2M`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Duration {
    Fixed(Moment),
    /// Whole months, and what is left over.
    Months(i64, Moment),
}

impl Duration {
    pub fn read(text: &str) -> Option<Self> {
        let unit = text.find(|c: char| c.is_ascii_alphabetic())?;
        let (number, unit) = text.split_at(unit);
        let number: f64 = number.trim().parse().ok().filter(|n| *n >= 0.0)?;
        let fixed = |unit: Moment| {
            let length = (number * unit as f64).min(FURTHEST as f64);
            Some(Self::Fixed(length as Moment))
        };
        // a part of a month is that part of 30 days
        let months = |count: f64| {
            let count = count.min(1e5);
            let left_over = count.fract() * (30 * DAY) as f64;
            Some(Self::Months(count as i64, left_over as Moment))
        };
        match unit {
            "ms" => fixed(1),
            "s" => fixed(SECOND),
            "m" => fixed(MINUTE),
            "h" => fixed(HOUR),
            "d" => fixed(DAY),
            "w" => fixed(WEEK),
            "M" => months(number),
            "y" => months(number * 12.0),
            _ => None,
        }
    }

    pub fn after(self, at: Moment) -> Moment {
        let end = match self {
            Self::Fixed(length) => at.saturating_add(length),
            Self::Months(months, left_over) => months_later(at, months) + left_over,
        };
        end.min(FURTHEST)
    }
}

/// Reads `text` as a date in day.js's `format`, where parts the format leaves out are those of
/// `today`. Dates in ISO's format are understood in any other one.
pub fn read(text: &str, format: &str, today: Moment) -> Option<Moment> {
    const ISO: [&str; 4] = [
        "YYYY-MM-DD",
        "YYYY-MM-DD HH:mm",
        "YYYY-MM-DD HH:mm:ss",
        "YYYY-MM-DDTHH:mm:ss",
    ];
    let mut formats = std::iter::once(format).chain(ISO);
    formats.find_map(|format| Fields::read(text, format)?.moment(today))
}

#[derive(Debug, Default)]
struct Fields {
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    day_of_year: Option<i64>,
    hour: i64,
    is_afternoon: Option<bool>,
    minute: i64,
    second: i64,
    milli: i64,
    /// Minutes ahead of UTC.
    zone: i64,
    /// Milliseconds since 1970, which is all of it.
    stamp: Option<Moment>,
}

impl Fields {
    fn read(text: &str, format: &str) -> Option<Self> {
        /// What a part starts with comes after the part.
        const PARTS: [&str; 30] = [
            "YYYY", "YY", "MMMM", "MMM", "MM", "M", "DDDD", "DDD", "DD", "Do", "D", "HH", "H",
            "hh", "h", "mm", "m", "ss", "s", "SSS", "SS", "S", "ZZ", "Z", "A", "a", "X", "x", "Q",
            "[",
        ];
        let mut fields = Self::default();
        let (mut text, mut format) = (text, format);
        while !format.is_empty() {
            let Some(part) = PARTS.iter().find(|part| format.starts_with(**part)) else {
                let c = format.chars().next()?;
                text = text.strip_prefix(c)?;
                format = &format[c.len_utf8()..];
                continue;
            };
            format = &format[part.len()..];
            if *part == "[" {
                let (literal, rest) = format.split_once(']')?;
                text = text.strip_prefix(literal)?;
                format = rest;
                continue;
            }
            text = fields.take(part, text)?;
        }
        text.is_empty().then_some(fields)
    }

    /// Reads one part at the start of `text`, and gives what follows it.
    fn take<'a>(&mut self, part: &str, text: &'a str) -> Option<&'a str> {
        let (slot, most) = match part {
            "YYYY" => {
                let (year, rest) = number(text, 4)?;
                self.year = Some(year);
                return (text.len() - rest.len() == 4).then_some(rest);
            }
            "YY" => {
                let (year, rest) = number(text, 2)?;
                self.year = Some(year + if year > 68 { 1900 } else { 2000 });
                return Some(rest);
            }
            "MMMM" | "MMM" => {
                let index = MONTHS.iter().position(|month| {
                    let name = if part == "MMM" { &month[..3] } else { month };
                    starts_with_word(text, name)
                })?;
                self.month = Some(index as i64 + 1);
                let length = if part == "MMM" {
                    3
                } else {
                    MONTHS[index].len()
                };
                return Some(&text[length..]);
            }
            "Q" => {
                let (quarter, rest) = number(text, 1)?;
                self.month = Some(quarter * 3 - 2);
                return Some(rest);
            }
            "MM" | "M" => (self.month.insert(0), 2),
            "DDDD" | "DDD" => (self.day_of_year.insert(0), 3),
            "Do" => {
                let (day, rest) = number(text, 2)?;
                self.day = Some(day);
                let mut endings = ["st", "nd", "rd", "th"].iter();
                return endings.find_map(|ending| rest.strip_prefix(ending));
            }
            "DD" | "D" => (self.day.insert(0), 2),
            "A" | "a" => {
                self.is_afternoon = Some(starts_with_word(text, "pm"));
                let is_half = self.is_afternoon? || starts_with_word(text, "am");
                return is_half.then(|| &text[2..]);
            }
            "HH" | "H" | "hh" | "h" => (&mut self.hour, 2),
            "mm" | "m" => (&mut self.minute, 2),
            "ss" | "s" => (&mut self.second, 2),
            "SSS" | "SS" | "S" => {
                let (fraction, rest) = number(text, part.len())?;
                let digits = (text.len() - rest.len()) as u32;
                self.milli = fraction * 10_i64.pow(3 - digits);
                return Some(rest);
            }
            "ZZ" | "Z" if text.starts_with('Z') => return Some(&text[1..]),
            "ZZ" | "Z" => {
                let sign = match text.chars().next()? {
                    '+' => 1,
                    '-' => -1,
                    _ => return None,
                };
                let (hours, rest) = number(&text[1..], 2)?;
                let rest = rest.strip_prefix(':').unwrap_or(rest);
                let (minutes, rest) = number(rest, 2)?;
                self.zone = sign * (hours * 60 + minutes);
                return Some(rest);
            }
            _ => {
                let (stamp, rest) = number(text, 15)?;
                let unit = if part == "X" { SECOND } else { 1 };
                self.stamp = Some(stamp.saturating_mul(unit).min(FURTHEST));
                let Some(fraction) = rest.strip_prefix('.').filter(|_| part == "X") else {
                    return Some(rest);
                };
                let after = fraction.trim_start_matches(|c: char| c.is_ascii_digit());
                let digits = &fraction[..fraction.len() - after.len()];
                for (digit, unit) in digits.bytes().zip([100, 10, 1]) {
                    self.milli += i64::from(digit - b'0') * unit;
                }
                return Some(after);
            }
        };
        let (value, rest) = number(text, most)?;
        *slot = value;
        Some(rest)
    }

    /// The moment the parts make; `None` when there is no such date.
    fn moment(&self, today: Moment) -> Option<Moment> {
        if let Some(stamp) = self.stamp {
            return Some(stamp + self.milli);
        }
        let (this_year, this_month, this_day) = date_of(today.div_euclid(DAY));
        let has_date = self.year.or(self.month).or(self.day).or(self.day_of_year);
        // what is smaller than the smallest part that is given starts at its first
        let day = self
            .day
            .unwrap_or(if has_date.is_some() { 1 } else { this_day });
        let month = self
            .month
            .unwrap_or(if self.year.is_some() { 1 } else { this_month });
        let year = self.year.unwrap_or(this_year);
        let days = days_from(year, month, day);
        let hour = match self.is_afternoon {
            Some(is_afternoon) => self.hour % 12 + if is_afternoon { 12 } else { 0 },
            None => self.hour,
        };
        let is_real = (1..=12).contains(&month)
            && date_of(days) == (year, month, day)
            && hour <= 24
            && self.minute < 60
            && self.second < 60;
        let days = match self.day_of_year {
            Some(day) => days_from(year, 1, 1) + day - 1,
            None => days,
        };
        let time = hour * HOUR + (self.minute - self.zone) * MINUTE + self.second * SECOND;
        is_real.then_some(days * DAY + time + self.milli)
    }
}

/// The number of at most `most` digits that `text` starts with.
fn number(text: &str, most: usize) -> Option<(i64, &str)> {
    let digits = text
        .bytes()
        .take(most)
        .take_while(u8::is_ascii_digit)
        .count();
    let (number, rest) = text.split_at(digits);
    Some((number.parse().ok()?, rest))
}

fn starts_with_word(text: &str, word: &str) -> bool {
    text.get(..word.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(word))
}

/// Writes `at` in d3's `format`: `%Y-%m-%d`.
pub fn written(at: Moment, format: &str) -> String {
    let days = at.div_euclid(DAY);
    let (year, month, day) = date_of(days);
    let time = at.rem_euclid(DAY);
    let (hour, minute) = (time / HOUR, time / MINUTE % 60);
    let (second, milli) = (time / SECOND % 60, time % SECOND);
    let (month_name, day_name) = (MONTHS[month as usize - 1], WEEKDAYS[weekday(at)]);
    let of_year = days - days_from(year, 1, 1);
    let half = if hour < 12 { "AM" } else { "PM" };
    let twelfth = (hour + 11) % 12 + 1;
    // the week of the year, when weeks start on the weekday `first`
    let week = |first: i64| (of_year + 7 - (weekday(at) as i64 - first).rem_euclid(7)) / 7;
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut letter = chars.next();
        // how a number is filled up to its length
        let padding = letter.filter(|c| matches!(c, '-' | '_' | '0'));
        if padding.is_some() {
            letter = chars.next();
        }
        let filled = |number: i64, width: usize| match padding {
            Some('-') => number.to_string(),
            Some('_') => format!("{number:width$}"),
            _ => format!("{number:0width$}"),
        };
        out += &match letter {
            Some('a') => day_name[..3].to_string(),
            Some('A') => day_name.to_string(),
            Some('b') => month_name[..3].to_string(),
            Some('B') => month_name.to_string(),
            Some('c') => written(at, "%x, %X"),
            Some('d') => filled(day, 2),
            Some('e') => format!("{day:2}"),
            Some('H') => filled(hour, 2),
            Some('I') => filled(twelfth, 2),
            Some('j') => filled(of_year + 1, 3),
            Some('m') => filled(month, 2),
            Some('M') => filled(minute, 2),
            Some('L') => filled(milli, 3),
            Some('p') => half.to_string(),
            Some('S') => filled(second, 2),
            Some('s') => at.div_euclid(SECOND).to_string(),
            Some('Q') => at.to_string(),
            Some('q') => ((month + 2) / 3).to_string(),
            Some('U') => filled(week(0), 2),
            Some('W') => filled(week(1), 2),
            Some('w') => weekday(at).to_string(),
            Some('x') => format!("{month}/{day}/{year}"),
            Some('X') => format!("{twelfth}:{minute:02}:{second:02} {half}"),
            Some('y') => filled(year.rem_euclid(100), 2),
            Some('Y') => filled(year, 4),
            Some('Z') => "+0000".to_string(),
            Some('%') => "%".to_string(),
            Some(other) => format!("%{other}"),
            None => "%".to_string(),
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Friday.
    const TODAY: Moment = 20_454 * DAY;

    #[test]
    fn dates_are_read_in_their_format() {
        let day = |y, m, d| days_from(y, m, d) * DAY;
        let cases = [
            ("2024-02-29", "YYYY-MM-DD", Some(day(2024, 2, 29))),
            ("2023-02-29", "YYYY-MM-DD", None),
            ("2014-1-6", "YYYY-MM-DD", Some(day(2014, 1, 6))),
            ("17:49", "HH:mm", Some(TODAY + 17 * HOUR + 49 * MINUTE)),
            ("1930", "YYYY", Some(day(1930, 1, 1))),
            ("71", "X", Some(71 * SECOND)),
            ("3rd March 99", "Do MMMM YY", Some(day(1999, 3, 3))),
            (
                "Feb 7, 2020 1:05 pm",
                "MMM D, YYYY h:mm a",
                Some(day(2020, 2, 7) + 13 * HOUR + 5 * MINUTE),
            ),
            ("2020-060", "YYYY-DDDD", Some(day(2020, 2, 29))),
            ("2020 Q3", "YYYY [Q]Q", Some(day(2020, 7, 1))),
            (
                "2020-01-01T02:00+02:00",
                "YYYY-MM-DDTHH:mmZ",
                Some(day(2020, 1, 1)),
            ),
            ("12:00Z", "HH:mmZ", Some(TODAY + 12 * HOUR)),
            ("71.25", "X", Some(71 * SECOND + 250)),
            ("71.0009", "X", Some(71 * SECOND)),
            ("10:00.5", "HH:mm.S", Some(TODAY + 10 * HOUR + 500)),
            ("2014-01-06", "DD/MM/YYYY", Some(day(2014, 1, 6))),
            ("24d", "YYYY-MM-DD", None),
            ("", "YYYY-MM-DD", None),
            ("é", "MMM", None),
        ];
        for (text, format, expected) in cases {
            assert_eq!(read(text, format, TODAY), expected, "{text} as {format}");
        }
    }

    #[test]
    fn dates_are_written_in_their_format() {
        let at = days_from(2014, 1, 6) * DAY + 15 * HOUR + 4 * MINUTE + 5 * SECOND + 7;
        let cases = [
            ("%Y-%m-%d", "2014-01-06"),
            ("%a %A %b %B", "Mon Monday Jan January"),
            ("%H:%M:%S.%L %I %p", "15:04:05.007 03 PM"),
            ("%j %w %y %%", "006 1 14 %"),
            ("%U %W", "01 01"),
            ("%-d %_d %e", "6  6  6"),
            ("%x %X", "1/6/2014 3:04:05 PM"),
            ("week %k%", "week %k%"),
        ];
        for (format, expected) in cases {
            assert_eq!(written(at, format), expected, "{format}");
        }
    }

    #[test]
    fn every_day_has_one_date() {
        for days in (-800_000..800_000).step_by(97) {
            let (year, month, day) = date_of(days);
            assert_eq!(days_from(year, month, day), days);
        }
    }

    #[test]
    fn durations_count_on_in_days_and_in_months() {
        let start = days_from(2024, 1, 31) * DAY;
        let after = |text: &str| {
            let end = Duration::read(text)?.after(start);
            Some(written(end, "%Y-%m-%d %H:%M"))
        };
        assert_eq!(after("1M").as_deref(), Some("2024-02-29 00:00"));
        assert_eq!(after("1y").as_deref(), Some("2025-01-31 00:00"));
        assert_eq!(after("1.5d").as_deref(), Some("2024-02-01 12:00"));
        assert_eq!(after("2w").as_deref(), Some("2024-02-14 00:00"));
        assert_eq!(after("1.5M").as_deref(), Some("2024-03-15 00:00"));
        for text in ["d", "3", "3 parsecs", "-1d", ""] {
            assert_eq!(after(text), None, "{text}");
        }
        assert!(after("999999999999y").is_some());
    }
}
