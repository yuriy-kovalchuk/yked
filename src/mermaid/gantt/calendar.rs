//! The days without work, which make a task that goes over them longer.

use std::collections::HashSet;

use super::date::{self, DAY, Moment, WEEKDAYS, weekday};

#[derive(Debug, Default)]
pub struct Calendar {
    excluded: Days,
    included: Days,
    /// Whether weekends are Friday and Saturday.
    has_early_weekends: bool,
}

/// Days by their weekday, or one by one.
#[derive(Debug, Default)]
struct Days {
    weekends: bool,
    weekdays: [bool; 7],
    dates: HashSet<i64>,
}

impl Days {
    /// Reads `weekends, monday 2024-01-01`. What is none of these is left out.
    fn read(&mut self, text: &str, format: &str, today: Moment) {
        for word in text.split([' ', '\t', ',']).filter(|word| !word.is_empty()) {
            let named = WEEKDAYS.iter().position(|d| d.eq_ignore_ascii_case(word));
            if word.eq_ignore_ascii_case("weekends") {
                self.weekends = true;
            } else if let Some(day) = named {
                self.weekdays[day] = true;
            } else if let Some(date) = date::read(word, format, today) {
                self.dates.insert(date.div_euclid(DAY));
            }
        }
    }

    fn has(&self, day: Moment, is_weekend: bool) -> bool {
        (self.weekends && is_weekend)
            || self.weekdays[weekday(day)]
            || self.dates.contains(&day.div_euclid(DAY))
    }
}

/// How many days all tasks of a chart may be looked at, for the work of it.
pub struct Budget(pub usize);

impl Calendar {
    pub fn exclude(&mut self, text: &str, format: &str, today: Moment) {
        self.excluded.read(text, format, today);
    }

    pub fn include(&mut self, text: &str, format: &str, today: Moment) {
        self.included.read(text, format, today);
    }

    pub fn start_weekends_on(&mut self, name: &str) {
        self.has_early_weekends = name.eq_ignore_ascii_case("friday");
    }

    pub fn is_free(&self, day: Moment) -> bool {
        let first = if self.has_early_weekends { 5 } else { 6 };
        let is_weekend = [first, (first + 1) % 7].contains(&weekday(day));
        self.excluded.has(day, is_weekend) && !self.included.has(day, is_weekend)
    }

    /// Whether there are days without work at all.
    pub fn has_free_days(&self) -> bool {
        self.excluded.weekends
            || self.excluded.weekdays.contains(&true)
            || !self.excluded.dates.is_empty()
    }

    /// When a task that would take until `end` is done, with a day more for each free day, and
    /// when the next can start, which is after the free days that follow. `None` when that is
    /// more days than are worth looking at.
    pub fn finish(
        &self,
        start: Moment,
        end: Moment,
        budget: &mut Budget,
    ) -> Option<(Moment, Moment)> {
        if !self.has_free_days() {
            return Some((end, end));
        }
        let (mut end, mut done) = (end, end);
        let mut day = start + DAY;
        let mut is_free = false;
        while day <= end {
            budget.0 = budget.0.checked_sub(1)?;
            // free days after the last one of work are not the task's
            if !is_free {
                done = end;
            }
            is_free = self.is_free(day);
            if is_free {
                end += DAY;
            }
            day += DAY;
        }
        Some((done, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::gantt::date::days_from;

    #[test]
    fn a_task_over_a_weekend_takes_longer() {
        let mut calendar = Calendar::default();
        let at = |day| days_from(2024, 1, day) * DAY;
        let finish = |calendar: &Calendar, from, to| {
            calendar
                .finish(at(from), at(to), &mut Budget(1000))
                .unwrap()
        };
        // from a Thursday
        assert_eq!(finish(&calendar, 4, 7), (at(7), at(7)));
        calendar.exclude("weekends", "YYYY-MM-DD", 0);
        assert_eq!(finish(&calendar, 4, 7), (at(9), at(9)));
        // one that ends before the weekend, and the next after it
        assert_eq!(finish(&calendar, 5, 6), (at(6), at(8)));
        calendar.include("2024-01-06", "YYYY-MM-DD", 0);
        assert_eq!(finish(&calendar, 4, 7), (at(7), at(8)));
        calendar.start_weekends_on("friday");
        assert!(calendar.is_free(at(5)) && !calendar.is_free(at(7)));
    }

    #[test]
    fn a_year_without_work_days_has_an_end() {
        let mut calendar = Calendar::default();
        calendar.exclude(&WEEKDAYS.join(" "), "YYYY", 0);
        assert_eq!(calendar.finish(0, 5 * DAY, &mut Budget(1000)), None);
    }
}
