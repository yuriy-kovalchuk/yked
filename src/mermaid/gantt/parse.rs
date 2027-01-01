//! Reading a Gantt chart's text. A task can start after one that comes later, so their dates
//! are found once all are known.

use std::collections::HashMap;

use super::calendar::{Budget, Calendar};
use super::date::{self, DAY, Duration, Moment, WEEKDAYS};
use super::ticks::Step;
use super::{Gantt, Kind, Look, Section, Task};
use crate::mermaid::Error;
use crate::mermaid::source::{Cursor, Source, first_word, unquoted};
use crate::mermaid::svg::Style;

/// The longest format of a date.
const MAX_FORMAT: usize = 200;

/// A task as it is written.
struct Draft<'a> {
    section: usize,
    name: String,
    look: Look,
    id: String,
    start: Start,
    end: End,
    /// Where it is, for what is wrong with it.
    here: Cursor<'a>,
}

enum Start {
    /// When the one before it ends.
    Next,
    At(Moment),
    After(Vec<String>),
}

enum End {
    At(Moment),
    Lasting(Duration),
    Until(Vec<String>),
}

pub fn read(source: &Source) -> Result<Gantt, Error> {
    let config = &source.config;
    let mode = config.get("gantt.displayMode");
    let axis_format = config.get("gantt.axisFormat").unwrap_or("%Y-%m-%d");
    if axis_format.len() > MAX_FORMAT {
        let message = "this format is too long".to_string();
        return Err(config.error("gantt.axisFormat", 0, message));
    }
    let mut reader = Reader {
        cursor: source.cursor(),
        now: source.now,
        chart: Gantt {
            title: None,
            sections: Vec::new(),
            axis_format: axis_format.to_string(),
            step: config.get("gantt.tickInterval").and_then(Step::read),
            week_start: config.get("gantt.weekday").map_or(0, weekday_named),
            has_top_axis: config.is("gantt.topAxis", false),
            is_compact: mode.or(config.get("displayMode")) == Some("compact"),
            free_days: Vec::new(),
            today: Some((source.now, Style::default())),
        },
        date_format: "YYYY-MM-DD".to_string(),
        calendar: Calendar::default(),
        ends_inclusive: false,
        drafts: Vec::new(),
    };
    loop {
        reader.cursor.skip_to_statement();
        if reader.cursor.is_done() {
            break;
        }
        reader.statement()?;
    }
    reader.finish()
}

fn weekday_named(name: &str) -> usize {
    let mut days = WEEKDAYS.iter();
    days.position(|day| day.eq_ignore_ascii_case(name))
        .unwrap_or(0)
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    now: Moment,
    chart: Gantt,
    date_format: String,
    calendar: Calendar,
    /// Whether a task lasts through the day it ends on.
    ends_inclusive: bool,
    drafts: Vec<Draft<'a>>,
}

const KEYWORDS: [&str; 12] = [
    "title",
    "dateFormat",
    "axisFormat",
    "tickInterval",
    "section",
    "excludes",
    "includes",
    "weekday",
    "weekend",
    "todayMarker",
    "click",
    "inclusiveEndDates",
];

impl<'a> Reader<'a> {
    fn statement(&mut self) -> Result<(), Error> {
        if self.cursor.skips_description() {
            return Ok(());
        }
        let here = self.cursor.clone();
        let line = self.cursor.line();
        match line {
            "inclusiveEndDates" => {
                self.ends_inclusive = true;
                return Ok(());
            }
            "topAxis" => {
                self.chart.has_top_axis = true;
                return Ok(());
            }
            _ => {}
        }
        let (word, rest) = first_word(line);
        if !KEYWORDS.contains(&word) {
            return self.task(line, &here);
        }
        match word {
            "title" => self.chart.title = Some(rest.to_string()),
            "dateFormat" | "axisFormat" if rest.len() > MAX_FORMAT => {
                return Err(here.error("this format is too long"));
            }
            "dateFormat" => self.date_format = rest.to_string(),
            "axisFormat" => self.chart.axis_format = rest.to_string(),
            "tickInterval" => self.chart.step = Step::read(rest).or(self.chart.step),
            "section" => self.chart.sections.push(Section {
                name: rest.to_string(),
                tasks: Vec::new(),
            }),
            "excludes" => self.calendar.exclude(rest, &self.date_format, self.now),
            "includes" => self.calendar.include(rest, &self.date_format, self.now),
            "weekday" => self.chart.week_start = weekday_named(rest),
            "weekend" => self.calendar.start_weekends_on(rest),
            "todayMarker" if rest == "off" => self.chart.today = None,
            "todayMarker" => self.chart.today = Some((self.now, Style::read(rest))),
            // a picture can't be clicked
            _ => {}
        }
        Ok(())
    }

    /// `A task : crit, done, id1, 2014-01-06, 3d`
    fn task(&mut self, line: &str, here: &Cursor<'a>) -> Result<(), Error> {
        let (name, data) = line.split_once(':').ok_or_else(|| here.unexpected())?;
        let parts: Vec<&str> = data.split(',').map(str::trim).collect();
        let mut parts = &parts[..];
        let mut look = Look::default();
        while let [word, rest @ ..] = parts {
            match *word {
                "done" => look.is_done = true,
                "active" => look.is_active = true,
                "crit" => look.is_critical = true,
                "milestone" => look.kind = Kind::Milestone,
                "vert" => look.kind = Kind::Line,
                _ => break,
            }
            parts = rest;
        }
        let (id, start, end) = match *parts {
            [] => ("", None, ""),
            [end] => ("", None, end),
            [start, end] => ("", Some(start), end),
            [id, start, end] => (id, Some(start), end),
            _ => return Err(here.error("a task has an id, a start and an end at most")),
        };
        let start = match start {
            Some(text) => self.start(text).ok_or_else(|| {
                here.error(format!("'{text}' is no date in '{}'", self.date_format))
            })?,
            None => Start::Next,
        };
        if self.chart.sections.is_empty() {
            self.chart.sections.push(Section {
                name: String::new(),
                tasks: Vec::new(),
            });
        }
        self.drafts.push(Draft {
            section: self.chart.sections.len() - 1,
            name: unquoted(name.trim()).to_string(),
            look,
            id: id.to_string(),
            start,
            end: self.end(end),
            here: here.clone(),
        });
        Ok(())
    }

    fn start(&self, text: &str) -> Option<Start> {
        if let Some(ids) = ids_after(text, "after") {
            return Some(Start::After(ids));
        }
        date::read(text, &self.date_format, self.now).map(Start::At)
    }

    /// The end of a task; what can't be read is no time at all, as in Mermaid.
    fn end(&self, text: &str) -> End {
        if let Some(ids) = ids_after(text, "until") {
            return End::Until(ids);
        }
        if let Some(date) = date::read(text, &self.date_format, self.now) {
            let more = if self.ends_inclusive { DAY } else { 0 };
            return End::At(date + more);
        }
        End::Lasting(Duration::read(text).unwrap_or(Duration::Fixed(0)))
    }

    /// The chart, with the dates of all tasks.
    fn finish(mut self) -> Result<Gantt, Error> {
        let times = self.times()?;
        for (draft, (start, end)) in self.drafts.into_iter().zip(times) {
            self.chart.sections[draft.section].tasks.push(Task {
                name: draft.name,
                look: draft.look,
                start,
                end,
            });
        }
        let tasks = || {
            self.chart
                .sections
                .iter()
                .flat_map(|section| &section.tasks)
        };
        let first = tasks().map(|task| task.start).min().unwrap_or(0);
        let last = tasks().map(|task| task.end).max().unwrap_or(0);
        // over years, single days are too thin to see
        if self.calendar.has_free_days() && last - first < 5 * 366 * DAY {
            let days = first.div_euclid(DAY)..=last.div_euclid(DAY);
            let days = days.map(|day| day * DAY);
            self.chart.free_days = days.filter(|&day| self.calendar.is_free(day)).collect();
        }
        Ok(self.chart)
    }

    /// When each task starts and ends. Goes over them until all that wait for others are done.
    fn times(&self) -> Result<Vec<(Moment, Moment)>, Error> {
        let mut budget = Budget(1_000_000);
        let mut named: HashMap<&str, usize> = HashMap::new();
        for (index, draft) in self.drafts.iter().enumerate() {
            if !draft.id.is_empty() {
                named.insert(&draft.id, index);
            }
        }
        for draft in &self.drafts {
            let after = match &draft.start {
                Start::After(ids) => ids.as_slice(),
                _ => &[],
            };
            let until = match &draft.end {
                End::Until(ids) => ids.as_slice(),
                _ => &[],
            };
            let mut others = after.iter().chain(until);
            if let Some(id) = others.find(|id| !named.contains_key(id.as_str())) {
                return Err(draft.here.error(format!("there is no task '{id}'")));
            }
        }
        let given = self.drafts.iter().filter_map(|draft| match draft.start {
            Start::At(at) => Some(at),
            _ => None,
        });
        let first = given.min().unwrap_or(self.now.div_euclid(DAY) * DAY);
        let mut starts: Vec<Option<Moment>> = vec![None; self.drafts.len()];
        let mut ends = starts.clone();
        // where the bars of those end that have free days after them
        let mut shown = starts.clone();
        loop {
            let mut has_changed = false;
            let mut is_waiting = false;
            for (index, draft) in self.drafts.iter().enumerate() {
                budget.0 = budget.0.checked_sub(1).ok_or(Error::TooLarge)?;
                if starts[index].is_none() {
                    starts[index] = match &draft.start {
                        Start::At(at) => Some(*at),
                        Start::Next if index == 0 => Some(first),
                        Start::Next => ends[index - 1],
                        Start::After(ids) => {
                            let others = ids.iter().map(|id| ends[named[id.as_str()]]);
                            others
                                .collect::<Option<Vec<_>>>()
                                .and_then(|ends| ends.into_iter().max())
                        }
                    };
                    has_changed |= starts[index].is_some();
                }
                if let (Some(start), None) = (starts[index], ends[index]) {
                    ends[index] = match &draft.end {
                        End::At(at) => Some(*at),
                        End::Lasting(length) => {
                            let end = length.after(start);
                            let end = self.calendar.finish(start, end, &mut budget);
                            let (done, end) = end.ok_or(Error::TooLarge)?;
                            shown[index] = Some(done.max(start));
                            Some(end)
                        }
                        End::Until(ids) => {
                            let others = ids.iter().map(|id| starts[named[id.as_str()]]);
                            others
                                .collect::<Option<Vec<_>>>()
                                .and_then(|starts| starts.into_iter().min())
                        }
                    }
                    .map(|end| end.max(start));
                    has_changed |= ends[index].is_some();
                }
                is_waiting |= ends[index].is_none();
            }
            if !is_waiting {
                break;
            }
            if !has_changed {
                let waiting = ends.iter().position(Option::is_none).unwrap_or(0);
                return Err(self.drafts[waiting]
                    .here
                    .error("this task waits for itself"));
            }
        }
        Ok(starts
            .into_iter()
            .flatten()
            .zip(shown.into_iter().zip(ends))
            .filter_map(|(start, (shown, end))| Some((start, shown.or(end)?)))
            .collect())
    }
}

/// The ids in `after a b`, when `text` starts with `word`.
fn ids_after(text: &str, word: &str) -> Option<Vec<String>> {
    let ids = text.strip_prefix(word)?;
    let ids: Vec<String> = ids
        .strip_prefix([' ', '\t'])?
        .split_whitespace()
        .map(str::to_string)
        .collect();
    (!ids.is_empty()).then_some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::gantt::date::written;

    fn tasks(text: &str) -> Vec<String> {
        let chart = read(&Source::read(text)).unwrap();
        let tasks = chart.sections.iter().flat_map(|section| &section.tasks);
        tasks
            .map(|task| {
                let at = |moment| written(moment, "%m-%dT%H");
                format!("{} {} {}", task.name, at(task.start), at(task.end))
            })
            .collect()
    }

    #[test]
    fn tasks_follow_each_other() {
        let read = tasks(
            "gantt\ndateFormat YYYY-MM-DD\na :x, 2014-01-06, 2d\nb : 12h\nc : after x, 3d\n\
             d : until m\nsection S\ne : crit, done, m, 2014-01-20, 0d\nf : after x m, 1d\n\
             g : after late, 1d\nh : late, 2014-02-01, 2014-02-03",
        );
        assert_eq!(
            read,
            [
                "a 01-06T00 01-08T00",
                "b 01-08T00 01-08T12",
                "c 01-08T00 01-11T00",
                "d 01-11T00 01-20T00",
                "e 01-20T00 01-20T00",
                "f 01-20T00 01-21T00",
                "g 02-03T00 02-04T00",
                "h 02-01T00 02-03T00",
            ]
        );
    }

    #[test]
    fn days_without_work_and_inclusive_ends_count() {
        let read = tasks(
            "gantt\nexcludes weekends\ninclusiveEndDates\na : 2024-01-04, 3d\nb : 2024-01-04, 2024-01-05",
        );
        assert_eq!(read, ["a 01-04T00 01-09T00", "b 01-04T00 01-06T00"]);
    }

    #[test]
    fn a_weekend_between_two_tasks_is_left_blank() {
        let read = tasks("gantt\nexcludes weekends\na : 2024-01-05, 1d\nb : 1d\nc : 2d");
        assert_eq!(
            read,
            [
                "a 01-05T00 01-06T00",
                "b 01-08T00 01-09T00",
                "c 01-09T00 01-11T00",
            ]
        );
    }

    #[test]
    fn what_is_wrong_is_said_on_its_line() {
        for (task, wrong) in [
            ("b : after nope, 1d", "there is no task 'nope'"),
            ("b : after a, until nope", "there is no task 'nope'"),
            ("b : x, after x, 1d", "this task waits for itself"),
            (
                "b : 2014-13-01, 1d",
                "'2014-13-01' is no date in 'YYYY-MM-DD'",
            ),
            ("nonsense", "can't read 'nonsense'"),
        ] {
            let text = format!("gantt\na : a, 2014-01-01, 1d\n{task}");
            let error = read(&Source::read(&text)).unwrap_err();
            let message = wrong.to_string();
            assert_eq!(error, Error::Invalid { line: 3, message });
        }
    }
}
