//! The merge window: yours on the left, the result in the middle, theirs on
//! the right. Changes that don't conflict are applied at once; each conflict is resolved by
//! taking a side (or both, or neither); the result is saved as the file's resolution.

use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::diff_view::Sideways;
use crate::git::merge::{self, Region, RegionKind, Sides, Versions};
use crate::syntax::{self, LineHighlights};
use crate::text::moved_within;

/// Rows kept above a change jumped to, so its context shows.
const CONTEXT_ROWS: usize = 3;

/// What the result has for a changed region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// Not decided: the result still has the base text.
    Unresolved,
    Ours,
    Theirs,
    OursThenTheirs,
    TheirsThenOurs,
    /// Neither: the base text, decided.
    Ignored,
}

/// One row as drawn: a line of each pane (or a gap), and the region it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeRow {
    pub ours: Option<usize>,
    pub result: Option<usize>,
    pub theirs: Option<usize>,
    pub region: usize,
}

pub struct MergeView {
    pub path: PathBuf,
    /// The file, as shown in the title.
    pub title: String,
    /// What yours and theirs are.
    pub sides: Sides,
    base: Vec<String>,
    ours: Vec<String>,
    theirs: Vec<String>,
    /// Which conflict it is of.
    pub conflict: String,
    /// Whether the base, yours and theirs end in a line break.
    final_breaks: [bool; 3],
    line_break: &'static str,
    regions: Vec<Region>,
    resolutions: Vec<Resolution>,
    ours_highlights: Vec<LineHighlights>,
    theirs_highlights: Vec<LineHighlights>,
    result_highlights: Vec<LineHighlights>,
    /// The result's lines as they stand, kept in step with each decision.
    result: Vec<String>,
    /// The region the keys act on, after a jump.
    current: Option<usize>,
    /// Each choice made: its region, and what that was before.
    choices: Vec<(usize, Resolution)>,
    /// Leaving would lose the choices, which is asked about.
    pub is_leaving: bool,
    /// The first row shown; drawing keeps it within the rows.
    pub top: Cell<usize>,
    pub sideways: Sideways,
}

impl MergeView {
    /// The three versions lined up; what doesn't conflict is applied already.
    pub fn new(path: &Path, title: String, sides: Sides, versions: &Versions) -> Self {
        let regions = merge::regions(&versions.base, &versions.ours, &versions.theirs);
        let resolutions = regions
            .iter()
            .map(|region| match region.kind {
                RegionKind::Ours | RegionKind::Both => Resolution::Ours,
                RegionKind::Theirs => Resolution::Theirs,
                RegionKind::Conflict => Resolution::Unresolved,
                RegionKind::Same => Resolution::Ignored,
            })
            .collect();
        let lines = |text: &str| text.lines().map(str::to_string).collect::<Vec<_>>();
        let mut view = Self {
            path: path.to_path_buf(),
            title,
            sides,
            base: lines(&versions.base),
            ours: lines(&versions.ours),
            theirs: lines(&versions.theirs),
            conflict: versions.conflict.clone(),
            final_breaks: [&versions.base, &versions.ours, &versions.theirs]
                .map(|text| text.ends_with('\n')),
            line_break: line_break(versions),
            ours_highlights: syntax::highlight_text(path, &versions.ours),
            theirs_highlights: syntax::highlight_text(path, &versions.theirs),
            result_highlights: Vec::new(),
            result: Vec::new(),
            regions,
            resolutions,
            current: None,
            choices: Vec::new(),
            is_leaving: false,
            top: Cell::new(0),
            sideways: Sideways::default(),
        };
        view.refresh_result();
        view.current = view.next_unresolved(0);
        view
    }

    pub fn region(&self, index: usize) -> &Region {
        &self.regions[index]
    }

    pub fn resolution(&self, index: usize) -> Resolution {
        self.resolutions[index]
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    pub fn unresolved_count(&self) -> usize {
        self.resolutions
            .iter()
            .filter(|resolution| **resolution == Resolution::Unresolved)
            .count()
    }

    /// Which conflict is current, from 1, and how many there are; none on a change that
    /// doesn't conflict.
    pub fn conflict_number(&self) -> Option<(usize, usize)> {
        let is_conflict = |index: &usize| self.regions[*index].kind == RegionKind::Conflict;
        let conflicts: Vec<usize> = (0..self.regions.len()).filter(is_conflict).collect();
        let at = conflicts.iter().position(|&it| Some(it) == self.current)?;
        Some((at + 1, conflicts.len()))
    }

    pub fn has_choices(&self) -> bool {
        !self.choices.is_empty()
    }

    /// The result as it stands, as the file's text.
    pub fn result_text(&self) -> String {
        let lines: Vec<&str> = (0..self.regions.len())
            .flat_map(|index| self.result_of(index))
            .collect();
        let mut text = lines.join(self.line_break);
        if self.ends_with_line_break() && !lines.is_empty() {
            text.push_str(self.line_break);
        }
        text
    }

    /// Every row: each region as tall as its tallest pane, shorter panes padded with gaps.
    pub fn rows(&self) -> Vec<MergeRow> {
        let mut rows = Vec::new();
        let mut result_at = 0;
        for (index, region) in self.regions.iter().enumerate() {
            let result_len = self.result_of(index).len();
            let height = region.ours.len().max(region.theirs.len()).max(result_len);
            let line =
                |range: &Range<usize>, row: usize| (row < range.len()).then(|| range.start + row);
            for row in 0..height {
                rows.push(MergeRow {
                    ours: line(&region.ours, row),
                    theirs: line(&region.theirs, row),
                    result: (row < result_len).then(|| result_at + row),
                    region: index,
                });
            }
            result_at += result_len;
        }
        rows
    }

    pub fn ours_line(&self, line: usize) -> (&str, &[(Range<usize>, String)]) {
        (&self.ours[line], highlights(&self.ours_highlights, line))
    }

    pub fn theirs_line(&self, line: usize) -> (&str, &[(Range<usize>, String)]) {
        (
            &self.theirs[line],
            highlights(&self.theirs_highlights, line),
        )
    }

    pub fn result_line(&self, line: usize) -> (&str, &[(Range<usize>, String)]) {
        (
            &self.result[line],
            highlights(&self.result_highlights, line),
        )
    }

    /// `>>` / `<<`: the current change takes yours or theirs; taking the other side too keeps
    /// both. Then the next unresolved conflict becomes current.
    pub fn take(&mut self, yours: bool) {
        let Some(index) = self.current else {
            return;
        };
        use Resolution::*;
        self.choose(match (self.resolutions[index], yours) {
            (Theirs, true) => TheirsThenOurs,
            (Ours, false) => OursThenTheirs,
            (_, true) => Ours,
            (_, false) => Theirs,
        });
    }

    /// `y` / `t` / `b` / `x`: what the current change becomes, whatever it was. Then the next
    /// unresolved conflict becomes current.
    pub fn choose(&mut self, resolution: Resolution) {
        if let Some(index) = self.current {
            self.choices.push((index, self.resolutions[index]));
            self.resolutions[index] = resolution;
            self.resolved();
        }
    }

    /// `u`: the last choice is taken back, and its change is current again.
    pub fn undo(&mut self) {
        if let Some((index, before)) = self.choices.pop() {
            self.resolutions[index] = before;
            self.refresh_result();
            self.show(index);
        }
    }

    /// To a conflict that still needs a choice.
    pub fn show_unresolved(&mut self) {
        if let Some(index) = self.next_unresolved(0) {
            self.show(index);
        }
    }

    /// `]c` / `[c`: the next or previous change (of either side) becomes current and comes
    /// into view; it wraps around.
    pub fn jump(&mut self, forward: bool) -> bool {
        let changes: Vec<usize> = (0..self.regions.len())
            .filter(|&index| self.regions[index].kind != RegionKind::Same)
            .collect();
        if changes.is_empty() {
            return false;
        }
        let at = self
            .current
            .and_then(|current| changes.iter().position(|&index| index == current));
        let next = match at {
            Some(at) if forward => changes[(at + 1) % changes.len()],
            Some(at) => changes[(at + changes.len() - 1) % changes.len()],
            None if forward => changes[0],
            None => changes[changes.len() - 1],
        };
        self.show(next);
        true
    }

    pub fn scroll_by(&mut self, rows: isize) {
        self.top
            .set(moved_within(self.top.get(), rows, self.rows().len()));
    }

    pub fn scroll_to_end(&mut self, is_bottom: bool) {
        self.top.set(if is_bottom { usize::MAX } else { 0 });
    }

    /// Whether the result's last line ends in a line break: as it does in the side it is from.
    fn ends_with_line_break(&self) -> bool {
        let Some(last) = (0..self.regions.len()).rfind(|&it| !self.result_of(it).is_empty()) else {
            return false;
        };
        let region = &self.regions[last];
        let [base, ours, theirs] = self.final_breaks;
        // a line that is not its side's last one has a break
        let base = region.base.end < self.base.len() || base;
        let ours = region.ours.end < self.ours.len() || ours;
        let theirs = region.theirs.end < self.theirs.len() || theirs;
        match self.resolutions[last] {
            // the side that changed it
            _ if region.kind == RegionKind::Same && ours != base => ours,
            _ if region.kind == RegionKind::Same => theirs,
            Resolution::Unresolved | Resolution::Ignored => base,
            Resolution::Ours => ours,
            Resolution::Theirs => theirs,
            Resolution::OursThenTheirs if region.theirs.is_empty() => ours,
            Resolution::OursThenTheirs => theirs,
            Resolution::TheirsThenOurs if region.ours.is_empty() => theirs,
            Resolution::TheirsThenOurs => ours,
        }
    }

    /// The result's lines for region `index`.
    fn result_of(&self, index: usize) -> Vec<&str> {
        let region = &self.regions[index];
        let ours = || self.ours[region.ours.clone()].iter().map(String::as_str);
        let theirs = || {
            self.theirs[region.theirs.clone()]
                .iter()
                .map(String::as_str)
        };
        let base = || self.base[region.base.clone()].iter().map(String::as_str);
        match self.resolutions[index] {
            _ if region.kind == RegionKind::Same => base().collect(),
            Resolution::Unresolved | Resolution::Ignored => base().collect(),
            Resolution::Ours => ours().collect(),
            Resolution::Theirs => theirs().collect(),
            Resolution::OursThenTheirs => ours().chain(theirs()).collect(),
            Resolution::TheirsThenOurs => theirs().chain(ours()).collect(),
        }
    }

    /// After a decision: the result's colours again, and on to the next conflict.
    fn resolved(&mut self) {
        self.refresh_result();
        let after = self.current.map_or(0, |current| current + 1);
        if let Some(next) = self
            .next_unresolved(after)
            .or_else(|| self.next_unresolved(0))
        {
            self.show(next);
        }
    }

    fn refresh_result(&mut self) {
        let text = self.result_text();
        self.result = text.lines().map(str::to_string).collect();
        self.result_highlights = syntax::highlight_text(&self.path, &text);
    }

    fn next_unresolved(&self, from: usize) -> Option<usize> {
        (from..self.resolutions.len())
            .find(|&index| self.resolutions[index] == Resolution::Unresolved)
    }

    /// Makes region `index` current and scrolls it into view.
    fn show(&mut self, index: usize) {
        self.current = Some(index);
        let first_row = self
            .rows()
            .iter()
            .position(|row| row.region == index)
            .unwrap_or(0);
        self.top.set(first_row.saturating_sub(CONTEXT_ROWS));
    }
}

/// The line break of a merged text: of the side that changed it, or else what all have.
fn line_break(versions: &Versions) -> &'static str {
    let of = |text: &str| {
        let is_dos = text.contains("\r\n");
        text.contains('\n')
            .then_some(if is_dos { "\r\n" } else { "\n" })
    };
    let [base, ours, theirs] = [&versions.base, &versions.ours, &versions.theirs].map(|it| of(it));
    let changed = ours.filter(|_| ours != base);
    changed.or(theirs).or(ours).or(base).unwrap_or("\n")
}

fn highlights(all: &[LineHighlights], line: usize) -> &[(Range<usize>, String)] {
    all.get(line).map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(base: &str, ours: &str, theirs: &str) -> MergeView {
        let versions = Versions {
            base: base.into(),
            ours: ours.into(),
            theirs: theirs.into(),
            conflict: String::new(),
        };
        MergeView::new(
            Path::new("x.txt"),
            "x.txt".into(),
            Sides::default(),
            &versions,
        )
    }

    #[test]
    fn changes_without_conflict_are_applied_at_once() {
        let view = view("a\nb\nc\n", "A\nb\nc\n", "a\nb\nC\n");
        assert_eq!(view.unresolved_count(), 0);
        assert_eq!(view.result_text(), "A\nb\nC\n");
    }

    #[test]
    fn a_conflict_takes_a_side_both_or_neither() {
        let base = "a\nb\nc\n";
        let (ours, theirs) = ("a\nYOURS\nc\n", "a\nTHEIRS\nc\n");
        let mut view = view(base, ours, theirs);
        assert_eq!(view.unresolved_count(), 1);
        assert_eq!(view.current(), Some(1), "the conflict is current");
        assert_eq!(view.result_text(), base, "unresolved: the base stays");

        view.take(true);
        assert_eq!(view.result_text(), ours);
        view.take(false);
        assert_eq!(view.result_text(), "a\nYOURS\nTHEIRS\nc\n", "both");
        assert_eq!(view.unresolved_count(), 0);

        let mut view = self::view(base, ours, theirs);
        view.take(false);
        assert_eq!(view.result_text(), theirs);
        view.choose(Resolution::Ignored);
        assert_eq!(view.result_text(), base);
    }

    #[test]
    fn rows_line_up_the_three_panes() {
        let view = view("a\nb\n", "a\nb1\nb2\n", "a\nB\n");
        let rows = view.rows();
        assert_eq!(rows.len(), 3, "the conflict is as tall as yours");
        assert_eq!(
            (rows[2].ours, rows[2].result, rows[2].theirs),
            (Some(2), None, None),
            "gaps opposite yours' second line"
        );
        assert_eq!(view.ours_line(1).0, "b1");
        assert_eq!(view.result_line(1).0, "b");
    }

    #[test]
    fn a_choice_replaces_the_one_before_and_undo_takes_it_back() {
        let base = "a\nb\nc\nd\ne\n";
        let mut view = view(base, "a\nB1\nc\nD1\ne\n", "a\nB2\nc\nD2\ne\n");
        assert_eq!(view.conflict_number(), Some((1, 2)));
        assert!(!view.has_choices());
        view.choose(Resolution::Ours);
        assert_eq!(view.conflict_number(), Some((2, 2)), "on to the next");
        view.choose(Resolution::Theirs);
        assert_eq!(view.result_text(), "a\nB1\nc\nD2\ne\n");
        // the last one stays current: another choice replaces it
        view.choose(Resolution::OursThenTheirs);
        assert_eq!(view.result_text(), "a\nB1\nc\nD1\nD2\ne\n");
        view.undo();
        assert_eq!(view.result_text(), "a\nB1\nc\nD2\ne\n");
        view.undo();
        view.undo();
        assert_eq!(
            (view.result_text().as_str(), view.unresolved_count()),
            (base, 2)
        );
        assert_eq!(view.conflict_number(), Some((1, 2)));
        assert!(!view.has_choices());
    }

    #[test]
    fn the_result_keeps_windows_line_endings_and_a_blank_line() {
        let view = |base: &str, ours: &str, theirs: &str| {
            let versions = Versions {
                base: base.to_string(),
                ours: ours.to_string(),
                theirs: theirs.to_string(),
                conflict: String::new(),
            };
            let sides = Sides {
                yours: "a".to_string(),
                theirs: "b".to_string(),
                what: "merging".to_string(),
            };
            MergeView::new(Path::new("a.txt"), "a.txt".to_string(), sides, &versions)
        };
        let result = view("a\r\nb\r\n", "a\r\nB\r\n", "a\r\nb\r\n").result_text();
        assert_eq!(result, "a\r\nB\r\n");
        assert_eq!(view("x\n", "\n", "x\n").result_text(), "\n");
    }

    #[test]
    fn a_side_taken_whole_is_that_side_to_the_last_byte() {
        for (base, ours, theirs) in [
            ("base\n", "ours", "theirs\r\n"),
            ("base\r\n", "ours\r\n", "theirs"),
            ("a\nb\n", "a\nB", "a\nX\nY\n"),
            ("", "ours\n", "theirs"),
        ] {
            for (yours, side) in [(true, ours), (false, theirs)] {
                let mut view = view(base, ours, theirs);
                view.take(yours);
                assert_eq!(view.result_text(), side);
            }
        }
        // a last line break that only one side changed is as that side has it
        assert_eq!(
            view("a\n1\nb\n", "a\n1\nb", "A\n1\nb\n").result_text(),
            "A\n1\nb"
        );
        assert_eq!(
            view("a\n1\nb", "A\n1\nb", "a\n1\nb\n").result_text(),
            "A\n1\nb\n"
        );
    }
}
