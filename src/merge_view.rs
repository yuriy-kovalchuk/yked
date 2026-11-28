//! The merge window: yours on the left, the result in the middle, theirs on
//! the right. Changes that don't conflict are applied at once; each conflict is resolved by
//! taking a side (or both, or neither); the result is saved as the file's resolution.

use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::git::merge::{self, Region, RegionKind, Versions};
use crate::syntax::{self, LineHighlights};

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
    base: Vec<String>,
    ours: Vec<String>,
    theirs: Vec<String>,
    ends_with_line_break: bool,
    regions: Vec<Region>,
    resolutions: Vec<Resolution>,
    ours_highlights: Vec<LineHighlights>,
    theirs_highlights: Vec<LineHighlights>,
    result_highlights: Vec<LineHighlights>,
    /// The result's lines as they stand, kept in step with each decision.
    result: Vec<String>,
    /// The region the keys act on, after a jump.
    current: Option<usize>,
    /// The first row shown; drawing keeps it within the rows.
    pub top: Cell<usize>,
}

impl MergeView {
    /// The three versions lined up; what doesn't conflict is applied already.
    pub fn new(path: &Path, title: String, versions: &Versions) -> Self {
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
            base: lines(&versions.base),
            ours: lines(&versions.ours),
            theirs: lines(&versions.theirs),
            ends_with_line_break: versions.ours.ends_with('\n') || versions.theirs.ends_with('\n'),
            ours_highlights: syntax::highlight_text(path, &versions.ours),
            theirs_highlights: syntax::highlight_text(path, &versions.theirs),
            result_highlights: Vec::new(),
            result: Vec::new(),
            regions,
            resolutions,
            current: None,
            top: Cell::new(0),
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

    /// The result as it stands, as the file's text.
    pub fn result_text(&self) -> String {
        let lines: Vec<&str> = (0..self.regions.len())
            .flat_map(|index| self.result_of(index))
            .collect();
        let mut text = lines.join("\n");
        if self.ends_with_line_break && !text.is_empty() {
            text.push('\n');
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
        self.resolutions[index] = match (self.resolutions[index], yours) {
            (Theirs, true) => TheirsThenOurs,
            (Ours, false) => OursThenTheirs,
            (_, true) => Ours,
            (_, false) => Theirs,
        };
        self.resolved();
    }

    /// `x`: neither side; the base text stays, decided.
    pub fn ignore(&mut self) {
        if let Some(index) = self.current {
            self.resolutions[index] = Resolution::Ignored;
            self.resolved();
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
        let last = self.rows().len().saturating_sub(1);
        self.top
            .set(self.top.get().saturating_add_signed(rows).min(last));
    }

    pub fn scroll_to_end(&mut self, is_bottom: bool) {
        self.top.set(if is_bottom { usize::MAX } else { 0 });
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
        };
        MergeView::new(Path::new("x.txt"), "x.txt".into(), &versions)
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
        view.ignore();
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
}
