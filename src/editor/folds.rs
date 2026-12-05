//! Folds, as LazyVim's (by tree-sitter, every fold open at start): `zc` closes the fold under
//! the cursor, `zo` / `zO` / `zv` open, `za` toggles, `zM` / `zR` close / open them all, `zj` /
//! `zk` and `[z` / `]z` move between them. A closed fold shows as its first line; `j` / `k`,
//! counts and scrolling go over it as over one line, and `dd` / `yy` on it take all its lines.

use super::Editor;
use crate::action::FoldCommand;
use crate::text::{Position, TextChange};
use crate::vim::Motion;

/// The closed folds of one view, as first and last line; a fold may sit inside another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds {
    closed: Vec<(usize, usize)>,
}

impl Folds {
    pub fn is_empty(&self) -> bool {
        self.closed.is_empty()
    }

    /// The closed fold `line` is in, the outermost one: what shows in its place.
    pub fn around(&self, line: usize) -> Option<(usize, usize)> {
        self.outermost()
            .into_iter()
            .find(|&(start, end)| start <= line && line <= end)
    }

    /// The screen row `line` is on, counted from the first line: a closed fold takes one row.
    pub fn row_of(&self, line: usize) -> usize {
        let hidden: usize = self
            .outermost()
            .into_iter()
            .filter(|&(start, _)| start < line)
            .map(|(start, end)| end.min(line) - start)
            .sum();
        line - hidden
    }

    /// The line shown on screen row `row` (a closed fold's first line).
    pub fn line_at_row(&self, row: usize) -> usize {
        let mut line = row;
        for (start, end) in self.outermost() {
            if start < line {
                line += end - start;
            } else {
                break;
            }
        }
        line
    }

    /// The closed folds that aren't inside another, in order.
    fn outermost(&self) -> Vec<(usize, usize)> {
        let mut sorted = self.closed.clone();
        sorted.sort_by_key(|&(start, end)| (start, std::cmp::Reverse(end)));
        let mut outer: Vec<(usize, usize)> = Vec::new();
        for (start, end) in sorted {
            match outer.last() {
                Some(&(_, last)) if start <= last => {}
                _ => outer.push((start, end)),
            }
        }
        outer
    }

    /// Opens every fold `line` is in.
    fn open_around(&mut self, line: usize) {
        self.closed
            .retain(|&(start, end)| !(start <= line && line <= end));
    }

    /// The folds move with `edits` made to the text; one whose lines went is dropped.
    pub(super) fn follow(&mut self, edits: &[TextChange]) {
        let follow = |line: usize| {
            edits
                .iter()
                .fold(Position::new(line, 0), |pos, edit| edit.follow(pos))
                .line
        };
        self.closed = self
            .closed
            .iter()
            .map(|&(start, end)| (follow(start), follow(end)))
            .filter(|(start, end)| start < end)
            .collect();
    }
}

impl Editor {
    /// `za`, `zo`, `zc` ...: see `FoldCommand`.
    pub(super) fn fold(&mut self, command: FoldCommand) {
        let line = self.view.cursor.pos.line;
        let ranges = self.doc.fold_ranges();
        let containing = || {
            // innermost first
            let mut around: Vec<_> = ranges
                .iter()
                .copied()
                .filter(|&(start, end)| start <= line && line <= end)
                .collect();
            around.reverse();
            around
        };
        let folds = &mut self.view.folds;
        let target = match command {
            FoldCommand::Toggle if folds.around(line).is_some() => {
                return self.fold(FoldCommand::Open);
            }
            FoldCommand::Toggle => return self.fold(FoldCommand::Close),
            FoldCommand::Close => {
                let around = containing();
                if around.is_empty() {
                    return self.no_fold();
                }
                // the innermost one still open: in a closed fold, the one around it
                if let Some(&fold) = around.iter().find(|fold| !folds.closed.contains(fold)) {
                    folds.closed.push(fold);
                }
                return;
            }
            FoldCommand::Open => {
                let Some(fold) = folds.around(line) else {
                    if containing().is_empty() {
                        self.no_fold();
                    }
                    return;
                };
                folds.closed.retain(|&closed| closed != fold);
                return;
            }
            FoldCommand::OpenRecursive => {
                if containing().is_empty() {
                    return self.no_fold();
                }
                if let Some((first, last)) = folds.around(line) {
                    folds
                        .closed
                        .retain(|&(start, end)| end < first || start > last);
                }
                return;
            }
            FoldCommand::OpenAround => {
                if containing().is_empty() {
                    return self.no_fold();
                }
                folds.open_around(line);
                return;
            }
            FoldCommand::CloseAll => {
                folds.closed = ranges;
                return;
            }
            FoldCommand::OpenAll => {
                folds.closed.clear();
                return;
            }
            FoldCommand::NextStart => ranges
                .iter()
                .map(|&(start, _)| start)
                .filter(|&start| start > line)
                .min(),
            FoldCommand::PreviousEnd => ranges
                .iter()
                .map(|&(_, end)| end)
                .filter(|&end| end < line)
                .max(),
            FoldCommand::CurrentStart => containing()
                .into_iter()
                .find(|&(start, _)| start < line)
                .map(|(start, _)| start),
            FoldCommand::CurrentEnd => containing()
                .into_iter()
                .find(|&(_, end)| end > line)
                .map(|(_, end)| end),
        };
        match target {
            Some(target) => {
                self.record_jump();
                self.keep_column_on(target);
            }
            None => self.failed = true,
        }
    }

    fn no_fold(&mut self) {
        self.failed = true;
        self.status = Some("E490: No fold found".to_string());
    }

    /// The line `rows` screen rows from `line` (up when negative), a closed fold being one
    /// row; `j` / `k` and their counts move by these.
    pub(super) fn line_rows_away(&self, line: usize, rows: isize) -> usize {
        let folds = &self.view.folds;
        let last_row = folds.row_of(self.doc.buffer.last_line());
        let row = folds.row_of(line).saturating_add_signed(rows).min(last_row);
        folds.line_at_row(row)
    }

    /// The count `j` / `k` (`motion`) moves by, in lines, when closed folds count as one;
    /// `None` when there is no row left to go to.
    pub(super) fn rows_as_lines(
        &self,
        motion: Motion,
        count: Option<usize>,
    ) -> Option<Option<usize>> {
        let rows = count.unwrap_or(1) as isize;
        let rows = match motion {
            Motion::Down => rows,
            Motion::Up => -rows,
            _ => return Some(count),
        };
        if self.view.folds.is_empty() {
            return Some(count);
        }
        let line = self.view.cursor.pos.line;
        let target = self.line_rows_away(line, rows);
        // from inside a fold, up goes to the line before it
        let from = self
            .view
            .folds
            .around(line)
            .map_or(line, |(start, _)| start);
        if target == from {
            return None;
        }
        Some(Some(target.abs_diff(line)))
    }

    /// `first..=last` grown to take every closed fold they touch whole, as an operator on
    /// lines does (`dd` on a closed fold deletes it all).
    pub(super) fn whole_folds(&self, first: usize, last: usize) -> (usize, usize) {
        let folds = &self.view.folds;
        let first = folds.around(first).map_or(first, |(start, _)| start);
        let last = folds.around(last).map_or(last, |(_, end)| end);
        (first, last)
    }

    /// After a key moved the cursor (other than up or down) or changed the text, the folds
    /// it is in open, as Neovim's 'foldopen' does for searches, marks, undo and moving along
    /// a line.
    pub(super) fn open_folds_at_cursor(&mut self) {
        let line = self.view.cursor.pos.line;
        if self.view.folds.around(line).is_some() {
            self.view.folds.open_around(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Folds;
    use crate::editor::Editor;
    use crate::session::Session;
    use crate::testing::parse_marked;

    /// A Rust file: a function with an `if` inside (lines 0-5, 1-3), a list (6-9), a line.
    const CODE: &str = "fn a() {\n    if x {\n        y();\n    }\n    z();\n}\n\
                        const B: [u8; 2] = [\n    1,\n    2,\n];\nfn c() {}";

    /// The editor after `keys`, from the cursor marked in `text`, in a file named `name`.
    fn after_in(name: &str, text: &str, keys: &str) -> Editor {
        let (mut buffer, pos) = parse_marked(text);
        buffer.set_path(std::path::PathBuf::from(name));
        let mut session = Session::new(Editor::with_cursor(buffer, pos));
        session.press(keys);
        session.into_editor()
    }

    fn after(keys: &str) -> Editor {
        after_in("x.rs", &format!("|{CODE}"), keys)
    }

    /// The closed folds, outermost only, as Neovim lists them with `foldclosed()`.
    fn closed(editor: &Editor) -> Vec<(usize, usize)> {
        editor.view().folds.outermost()
    }

    fn cursor_line(editor: &Editor) -> usize {
        editor.cursor().pos.line
    }

    #[test]
    fn zc_closes_the_innermost_fold_and_zo_opens_it() {
        assert_eq!(closed(&after("2jzc")), [(1, 3)]);
        // the cursor stays on its line, inside the fold
        assert_eq!(cursor_line(&after("2jzc")), 2);
        // again: the fold around it
        assert_eq!(closed(&after("2jzczc")), [(0, 5)]);
        // `zo` opens one level, the inner fold stays closed
        assert_eq!(closed(&after("2jzczczo")), [(1, 3)]);
        assert_eq!(closed(&after("2jza")), [(1, 3)]);
        assert_eq!(closed(&after("2jzaza")), []);
        // `zc` in a closed fold with none around it changes nothing
        assert_eq!(closed(&after("zMjzc")), [(0, 5), (6, 9)]);
    }

    #[test]
    fn zm_closes_every_fold_and_zr_opens_them() {
        assert_eq!(closed(&after("zM")), [(0, 5), (6, 9)]);
        assert_eq!(closed(&after("zMzR")), []);
        // `zo` opens the outer one only, `zO` the ones inside it too, `zv` only those the
        // cursor's line is in
        assert_eq!(closed(&after("zMzo")), [(1, 3), (6, 9)]);
        assert_eq!(closed(&after("zMzO")), [(6, 9)]);
        assert_eq!(closed(&after("zMzv")), [(1, 3), (6, 9)]);
        assert_eq!(closed(&after("zM3Gzv")), [(6, 9)]);
    }

    #[test]
    fn no_fold_says_so() {
        let editor = after("Gzc");
        assert_eq!(editor.status(), Some("E490: No fold found"));
        assert_eq!(after("Gzo").status(), Some("E490: No fold found"));
        // a file without a grammar folds by indent
        let editor = after_in("x.txt", "a\n  |b\n  c\nd", "zc");
        assert_eq!(closed(&editor), [(0, 2)]);
    }

    #[test]
    fn j_and_k_go_over_a_closed_fold_as_one_line() {
        assert_eq!(cursor_line(&after("zMj")), 6);
        assert_eq!(cursor_line(&after("zMjj")), 10);
        assert_eq!(cursor_line(&after("zM2j")), 10);
        // up onto a fold lands on its first line
        assert_eq!(cursor_line(&after("zMGk")), 6);
        // from inside a closed fold, down goes past it
        assert_eq!(cursor_line(&after("2jzcj")), 4);
        assert_eq!(cursor_line(&after("2jzck")), 0);
        // G and gg can land inside a fold without opening it
        let editor = after("zM2G");
        assert_eq!(
            (cursor_line(&editor), closed(&editor)),
            (1, vec![(0, 5), (6, 9)])
        );
    }

    #[test]
    fn moving_along_a_line_searching_or_editing_in_a_fold_opens_it() {
        let editor = after("zM/z()<CR>");
        assert_eq!(cursor_line(&editor), 4);
        // the inner fold the cursor isn't in stays closed
        assert_eq!(closed(&editor), [(1, 3), (6, 9)]);
        assert_eq!(closed(&after("zM2Gl")), [(6, 9)]);
        // only the folds around the cursor's line
        assert_eq!(closed(&after("zMx")), [(1, 3), (6, 9)]);
    }

    #[test]
    fn a_line_operator_on_a_closed_fold_takes_it_all() {
        let editor = after("zMjdd");
        let function = "fn a() {\n    if x {\n        y();\n    }\n    z();\n}";
        assert_eq!(editor.buffer().text(), format!("{function}\nfn c() {{}}"));
        // a count counts a closed fold as one line
        let editor = after("zM2dd");
        assert_eq!(editor.buffer().text(), "fn c() {}");
        let editor = after("zMyyGp");
        assert_eq!(editor.buffer().line_count(), 17);
    }

    #[test]
    fn flash_labels_skip_the_lines_a_fold_hides() {
        let editor = after("zMGsfn");
        let lines: Vec<_> = editor
            .jump_labels()
            .expect("labels show")
            .targets
            .iter()
            .map(|target| target.start.line)
            .collect();
        assert_eq!(lines, [0]);
        let editor = after("zMGsy");
        assert!(editor.jump_labels().is_none());
    }

    #[test]
    fn folds_move_with_edits_above_them() {
        let editor = after("2jzcggO<Esc>");
        assert_eq!(closed(&editor), [(2, 4)]);
        // deleting a fold's lines drops it
        let editor = after("2jzcggzR2jzc:2,4d<CR>");
        assert_eq!(closed(&editor), []);
    }

    #[test]
    fn zj_zk_and_brackets_move_between_folds() {
        assert_eq!(cursor_line(&after("zj")), 1);
        assert_eq!(cursor_line(&after("zjzj")), 6);
        assert_eq!(cursor_line(&after("Gzk")), 9);
        assert_eq!(cursor_line(&after("5G[z")), 0);
        assert_eq!(cursor_line(&after("5G]z")), 5);
        assert_eq!(cursor_line(&after("4G[z")), 1);
        assert_eq!(cursor_line(&after("4G]z")), 5);
        assert_eq!(cursor_line(&after("3G[z")), 1);
        assert_eq!(cursor_line(&after("2G[z")), 0);
    }

    #[test]
    fn rows_count_a_closed_fold_as_one() {
        let folds = Folds {
            closed: vec![(2, 7), (3, 5), (9, 11)],
        };
        let rows: Vec<_> = (0..14).map(|line| folds.row_of(line)).collect();
        assert_eq!(rows, [0, 1, 2, 2, 2, 2, 2, 2, 3, 4, 4, 4, 5, 6]);
        let lines: Vec<_> = (0..7).map(|row| folds.line_at_row(row)).collect();
        assert_eq!(lines, [0, 1, 2, 8, 9, 12, 13]);
        assert_eq!(folds.around(4), Some((2, 7)));
        assert_eq!(folds.around(8), None);
    }
}
