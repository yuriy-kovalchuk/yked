//! `:` commands on lines: working out a range, `:42` and `:s`.

use super::Editor;
use super::Flash;
use crate::text::Position;
use crate::text::counted;
use crate::vim::Range;
use crate::vim::ex::{Address, LineAddress, LineCommand, LineRange, Substitute};
use crate::vim::first_non_blank;
use crate::vim::search::{self, Search};

/// More changes than this and `:s` says how many, as vim's 'report'.
pub(super) const REPORT_ABOVE: usize = 2;

impl Editor {
    /// `:42`, `:$`: the cursor goes to that line (the first or last when beyond), keeping its
    /// column, as Neovim's 'nostartofline'.
    pub(super) fn go_to_line(&mut self, address: LineAddress) {
        match self.line_of(address) {
            Ok(line) => {
                let last = self.doc.buffer.last_line();
                let line = line.clamp(0, last as isize) as usize;
                if line != self.view.cursor.pos.line {
                    self.record_jump();
                }
                self.keep_column_on(line);
            }
            Err(message) => self.status = Some(message),
        }
    }

    /// `:s/old/new/`: on each line of the range (the cursor's if none), the first match, or
    /// every one with `g`, is replaced. The cursor ends on the last line changed.
    pub(super) fn substitute(&mut self, command: &Substitute) {
        let range = command.range.unwrap_or(LineRange::CURRENT);
        let (first, last) = match self.lines_of(range) {
            Ok(lines) => lines,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let pattern = match self.pattern_or_last(&command.pattern) {
            Ok(pattern) => pattern,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let case = match command.ignore_case {
            Some(true) => r"\c",
            Some(false) => r"\C",
            None => "",
        };
        let search = match Search::new(&format!("{pattern}{case}")) {
            Ok(search) => search,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let previous = self
            .last_substitute
            .as_ref()
            .map_or("", |last| last.replacement.as_str());
        // what `&`, `:&` and `~` repeat: the pattern and replacement that were really used
        let substitute = Substitute {
            pattern,
            replacement: search::with_previous(&command.replacement, previous),
            ..command.clone()
        };
        self.last_substitute = Some(substitute.clone());
        if substitute.confirm {
            self.ask_about(search, &substitute, first, last);
            return;
        }
        let (replaced, lines, cursor_line) =
            self.replace_on_lines(&search, &substitute, first, last);
        if replaced == 0 {
            if !substitute.quiet {
                self.status = Some(format!("E486: Pattern not found: {}", substitute.pattern));
            }
            return;
        }
        // the pattern becomes the last search, so `n` finds the next one, as in vim
        if let Ok(last_search) = Search::new(&substitute.pattern) {
            self.search = Some(last_search);
            self.is_search_highlighted = true;
        }
        let col = first_non_blank(&self.doc.buffer, cursor_line);
        self.place_cursor(Position::new(cursor_line, col));
        if replaced > REPORT_ABOVE {
            self.status = Some(format!(
                "{replaced} substitutions on {}",
                counted(lines, "line")
            ));
        }
    }

    /// The pattern `:s` and `:g` use: the one typed, or the last search's for an empty one.
    fn pattern_or_last(&self, typed: &str) -> Result<String, String> {
        match (&self.search, typed) {
            (Some(search), "") => Ok(search.pattern.clone()),
            (None, "") => Err("E35: No previous regular expression".to_string()),
            (_, pattern) => Ok(pattern.to_string()),
        }
    }

    /// `:s`, `:&`, `:&&` and the `&` key: the last `:s` again, over `range` (the cursor's line
    /// when none was given); `:&&` keeps its flags, `:&` and `&` do not.
    pub(super) fn repeat_substitute(&mut self, range: Option<LineRange>, keep_flags: bool) {
        let Some(last) = self.last_substitute.clone() else {
            self.status = Some("E33: No previous substitute regular expression".to_string());
            return;
        };
        let substitute = if keep_flags {
            Substitute { range, ..last }
        } else {
            last.without_flags(range)
        };
        self.substitute(&substitute);
    }

    /// Replaces on lines `first..=last`, from the bottom up so a line break put in keeps the
    /// lines above where they are. How many matches, on how many lines, and the line the
    /// cursor goes to: the last one changed, below any line breaks put in above it.
    fn replace_on_lines(
        &mut self,
        search: &Search,
        substitute: &Substitute,
        first: usize,
        last: usize,
    ) -> (usize, usize, usize) {
        let (mut replaced, mut lines) = (0, 0);
        let mut cursor_line = None;
        for line in (first..=last).rev() {
            let text = self.doc.buffer.line(line).to_string();
            let Some((new, count)) =
                search.substitute(&text, &substitute.replacement, substitute.all)
            else {
                continue;
            };
            let end = Position::new(line, self.doc.buffer.line_len(line));
            self.doc.buffer.remove(Position::new(line, 0), end);
            self.doc.buffer.insert(Position::new(line, 0), &new);
            let added = new.matches('\n').count();
            cursor_line = Some(cursor_line.map_or(line + added, |below: usize| below + added));
            replaced += count;
            lines += 1;
        }
        (replaced, lines, cursor_line.unwrap_or(first))
    }

    /// `:d`, `:y`, `:m`, `:t`, `:>`, `:<`: `command` on the lines of the range (the cursor's
    /// line when none was given).
    pub(super) fn run_lines(&mut self, range: Option<LineRange>, command: LineCommand) {
        let range = range.unwrap_or(LineRange::CURRENT);
        let (first, last) = match self.lines_of(range) {
            Ok(lines) => lines,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        match command {
            LineCommand::Delete { register } => self.delete_lines(first, last, register),
            LineCommand::Yank { register } => self.yank_lines(first, last, register),
            LineCommand::Move { dest, copy } => match self.line_below(dest) {
                Ok(below) => self.relocate_lines(first, last, below, copy),
                Err(message) => self.status = Some(message),
            },
            LineCommand::Shift { outward, levels } => {
                for _ in 0..levels {
                    // `shift_lines` is told whether to take indent away, so `>` is `false`
                    self.shift_lines(Range::Lines { first, last }, !outward);
                }
            }
            // only `:g/pat/s/…/…/` gets here; `:s` with a range is a command of its own
            LineCommand::Substitute(substitute) => self.substitute(&Substitute {
                range: Some(LineRange::covering(first, last)),
                ..substitute
            }),
        }
    }

    /// `:d [x]`: the lines go into register `x`, and the cursor stays on the line that took
    /// their place.
    fn delete_lines(&mut self, first: usize, last: usize, register: Option<char>) {
        let content = self.content_of(Range::Lines { first, last });
        if let Err(message) = self.registers.store(register, content, false) {
            self.status = Some(message);
            return;
        }
        self.remove_lines(first, last);
        let line = first.min(self.doc.buffer.last_line());
        self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
    }

    /// `:y [x]`: the lines go into register `x`, the cursor stays where it was.
    fn yank_lines(&mut self, first: usize, last: usize, register: Option<char>) {
        let content = self.content_of(Range::Lines { first, last });
        if let Err(message) = self.registers.store(register, content, true) {
            self.status = Some(message);
            return;
        }
        self.start_flash(Flash::Text(Range::Lines { first, last }));
    }

    /// `:m {line}` / `:t {line}`: the block goes below `below`, `:m 0` puts it above the
    /// first line; the cursor ends on its last line.
    fn relocate_lines(&mut self, first: usize, last: usize, below: isize, copy: bool) {
        let moved = below >= first as isize && below <= last as isize;
        if !copy && moved {
            self.status = Some("E134: Cannot move a range of lines into itself".to_string());
            return;
        }
        let count = last - first + 1;
        let text = self.content_of(Range::Lines { first, last }).text;
        if !copy {
            self.remove_lines(first, last);
        }
        // the destination was before the block, or below it and moves up with it
        let below = if copy || below < first as isize {
            below
        } else {
            below - count as isize
        };
        let at = (below + 1).max(0) as usize;
        self.insert_lines(at, &text);
        let line = (at + count - 1).min(self.doc.buffer.last_line());
        self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
    }

    /// Where a moved block goes: below the address's line, or above the first for `:m 0`.
    fn line_below(&self, address: LineAddress) -> Result<isize, String> {
        if address.base == Address::Number(0) && address.offset == 0 {
            return Ok(-1);
        }
        let line = self.line_of(address)?;
        if line > self.doc.buffer.last_line() as isize {
            return Err("E16: Invalid range".to_string());
        }
        Ok(line)
    }

    /// `:g/pat/cmd` and `:v/pat/cmd` (`:g!`): `command` on every line of the range that
    /// matches `pat` (or, inverted, doesn't); with no range, every line of the file. The
    /// lines are picked first and follow the edits, so each one is found again after the
    /// others changed; the whole command is one undo step.
    pub(super) fn global(
        &mut self,
        range: Option<LineRange>,
        pattern: &str,
        inverted: bool,
        command: &LineCommand,
    ) {
        let range = range.unwrap_or(LineRange::ALL);
        let (first, last) = match self.lines_of(range) {
            Ok(lines) => lines,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let search = match self
            .pattern_or_last(pattern)
            .and_then(|pattern| Search::new(&pattern))
        {
            Ok(search) => search,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let mut lines: Vec<usize> = (first..=last)
            .filter(|&line| search.spans_on(&self.doc.buffer, line).is_empty() == inverted)
            .collect();
        // the pattern becomes the last search, as in vim: `n` and `:s//…/` use it
        self.search = Some(search);
        self.is_search_highlighted = true;
        if lines.is_empty() {
            let pattern = self.search.as_ref().map_or("", |search| &search.pattern);
            self.status = Some(format!("E486: Pattern not found: {pattern}"));
            return;
        }
        for index in 0..lines.len() {
            self.run_lines(Some(LineRange::on(lines[index])), command.clone());
            let edits = self.doc.sync_syntax();
            let last_line = self.doc.buffer.last_line();
            for line in &mut lines[index..] {
                let followed = edits
                    .iter()
                    .fold(Position::new(*line, 0), |pos, edit| edit.follow(pos));
                *line = followed.line.min(last_line);
            }
        }
    }

    /// A range's first and last line, in order (vim asks before turning a backwards one
    /// around; yked just does).
    fn lines_of(&self, range: LineRange) -> Result<(usize, usize), String> {
        let last = self.doc.buffer.line_count() as isize - 1;
        let (start, end) = (self.line_of(range.start)?, self.line_of(range.end)?);
        let (first, final_line) = (start.min(end), start.max(end));
        if first < 0 || final_line > last {
            return Err("E16: Invalid range".to_string());
        }
        Ok((first as usize, final_line as usize))
    }

    /// The 0-based line an address names; may be outside the buffer.
    fn line_of(&self, address: LineAddress) -> Result<isize, String> {
        let selection = self.view.last_selection;
        let base = match address.base {
            Address::Current => self.view.cursor.pos.line as isize,
            Address::Last => self.doc.buffer.line_count() as isize - 1,
            // `:0` is before the first line; going there means the first
            Address::Number(number) => number.max(1) as isize - 1,
            Address::SelectionStart => selection.ok_or_else(mark_not_set)?.0 as isize,
            Address::SelectionEnd => selection.ok_or_else(mark_not_set)?.1 as isize,
            Address::Mark(mark) => self.mark_position(mark).ok_or_else(mark_not_set)?.line as isize,
        };
        Ok(base + address.offset)
    }
}

fn mark_not_set() -> String {
    "E20: Mark not set".to_string()
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after};
    use crate::text::Buffer;
    use crate::vim::Mode;

    #[test]
    fn a_line_number_goes_to_that_line_keeping_the_column() {
        assert_normal(&[
            ("a|bc\nabc\nabc", ":3<CR>", "abc\nabc\na|bc"),
            ("|a\nb\nc", ":$<CR>", "a\nb\n|c"),
            ("|a\nb\nc", ":99<CR>", "a\nb\n|c"),
            ("a\nb\n|c", ":0<CR>", "|a\nb\nc"),
            ("|a\nb\nc", ":.+1<CR>", "a\n|b\nc"),
        ]);
    }

    #[test]
    fn substitute_replaces_on_the_cursor_line_or_a_range() {
        assert_normal(&[
            ("|a a\na a", ":s/a/b/<CR>", "|b a\na a"),
            ("|a a\na a", ":s/a/b/g<CR>", "|b b\na a"),
            ("|a a\na a", ":%s/a/b/g<CR>", "b b\n|b b"),
            ("|  x\nx\nx", ":%s/x/y/<CR>", "  y\ny\n|y"),
            ("|a\na\na", ":2,3s/a/b/<CR>", "a\nb\n|b"),
            ("|a\na\na", ":.,.+1s/a/b/<CR>", "b\n|b\na"),
            ("|k=v", r":s/\(\w\+\)=\(\w\+\)/\2=\1/<CR>", "|v=k"),
            ("|a,b", r":s/,/\r/<CR>", "a\n|b"),
            ("|a,b\nc,d", r":%s/,/\r/<CR>", "a\nb\nc\n|d"),
            ("|x\nfoo", ":%s/^/# /<CR>", "# x\n|# foo"),
            ("|Ab ab", ":s/ab/x/g<CR>", "|x x"),
            ("|Ab ab", ":s/Ab/x/g<CR>", "|x ab"),
            ("|Ab ab", ":s/ab/x/gI<CR>", "|Ab x"),
            ("|a/b", r":s#/#\\#<CR>", r"|a\b"),
        ]);
    }

    #[test]
    fn substitute_on_a_visual_selection_takes_its_lines() {
        assert_normal(&[
            ("a\n|a\na\na", "Vj:s/a/b/<CR>", "a\nb\n|b\na"),
            ("a\n|a\na\na", "vj:s/a/b/<CR>", "a\nb\n|b\na"),
        ]);
        let editor = editor_after(Buffer::from_text("a\nb"), "Vj:");
        assert_eq!(editor.command_line(), "'<,'>");
        assert_eq!(editor.mode(), Mode::Command);
    }

    #[test]
    fn substitute_is_one_undo_step_and_sets_the_search() {
        assert_normal(&[
            ("|a\na\na", ":%s/a/b/<CR>u", "|a\na\na"),
            ("|xa a\na", ":s/a/b/<CR>n", "xb |a\na"),
            ("|a\nb", "/b<CR>gg:s//c/<CR>", "|a\nb"),
            ("b|\nb", "/b<CR>:%s//c/<CR>", "c\n|c"),
        ]);
    }

    #[test]
    fn substitute_repeats_itself() {
        assert_normal(&[
            // `&` and `:&` take the last pattern and replacement but not its flags
            ("|a a\na a", ":s/a/b/g<CR>j&", "b b\n|b a"),
            ("|a a\na a", ":s/a/b/g<CR>j:&<CR>", "b b\n|b a"),
            // nor asking about each match
            ("|a\na", ":s/a/b/c<CR>yj:&<CR>", "b\n|b"),
            // `:&&` keeps them
            ("|a a\na a", ":s/a/b/g<CR>j:&&<CR>", "b b\n|b b"),
            ("|a\na", ":s/a/B/<CR>j:&&<CR>", "B\n|B"),
            // `:s` with nothing after it repeats the whole command
            ("|a\na", ":s/a/B/<CR>j:s<CR>", "B\n|B"),
            // a range before it says which lines
            ("|a\na\na", ":1s/a/B/<CR>:%&&<CR>", "B\nB\n|B"),
            // `~` in the replacement is the last replacement
            ("|a\nb", ":s/a/X/<CR>j:s/b/~/<CR>", "X\n|X"),
            ("|a\nb\nc", ":s/a/X/<CR>:2,3s/.*/&~/<CR>", "X\nbX\n|cX"),
            ("|a\nb", r":s/a/X/<CR>j:s/b/\~/<CR>", "X\n|~"),
        ]);
    }

    #[test]
    fn substitute_changes_case_in_the_replacement() {
        assert_normal(&[
            ("|abc def", r":s/\(\w\+\)/\u\1/g<CR>", "|Abc Def"),
            ("|ABC DEF", r":s/\(\w\+\)/\l\1/g<CR>", "|aBC dEF"),
            ("|ab cd", r":s/\w\+/\U&/g<CR>", "|AB CD"),
            ("|AB CD", r":s/\w\+/\L&/g<CR>", "|ab cd"),
            ("|ab", r":s/ab/XY\UEab/<CR>", "|XYEAB"),
            ("|ab", r":s/ab/XY\eab/<CR>", "|XYab"),
            // a one-char change inside a running one, as Neovim
            ("|ab", r":s/ab/\U\l&x/<CR>", "|aBX"),
            ("|ab", r":s/ab/\u\L&X/<CR>", "|Abx"),
        ]);
    }

    #[test]
    fn a_substitute_never_repeated_says_so() {
        let said = |keys: &str| {
            let editor = editor_after(Buffer::from_text("a\na"), keys);
            editor.status().map(str::to_string)
        };
        assert_eq!(
            said("&"),
            Some("E33: No previous substitute regular expression".to_string())
        );
        assert_eq!(
            said(":&&<CR>"),
            Some("E33: No previous substitute regular expression".to_string())
        );
        assert_eq!(said(":s/a/b/<CR>j&"), None);
    }

    #[test]
    fn a_range_deletes_and_yanks_whole_lines() {
        assert_normal(&[
            ("a\n|b\nc", ":d<CR>", "a\n|c"),
            ("|a\nb\nc", ":2d<CR>", "a\n|c"),
            ("|a\nb\nc", ":2,3delete<CR>", "|a"),
            ("|a\nb\nc", ":1,3d<CR>", "|"),
            ("|a\nb\nc", ":2y<CR>", "|a\nb\nc"),
        ]);
        let editor = editor_after(Buffer::from_text("a\nb\nc"), ":2y a<CR>gg\"ap");
        assert_eq!(editor.buffer().text(), "a\nb\nb\nc");
    }

    #[test]
    fn a_range_moves_or_copies_its_lines() {
        assert_normal(&[
            ("|a\nb\nc", ":2m0<CR>", "|b\na\nc"),
            ("|a\nb\nc", ":3m1<CR>", "a\n|c\nb"),
            ("|a\nb\nc", ":2m$<CR>", "a\nc\n|b"),
            ("|a\nb\nc\nd", ":2,3m1<CR>", "a\nb\n|c\nd"),
            ("|a\nb\nc\nd", ":1,2m3<CR>", "c\na\n|b\nd"),
            ("|a\nb\nc", ":2t1<CR>", "a\n|b\nb\nc"),
            ("|a\nb\nc", ":2,3co 0<CR>", "b\n|c\na\nb\nc"),
            ("|a\nb\nc", ":2,3m 2<CR>", "|a\nb\nc"),
        ]);
    }

    #[test]
    fn a_range_shifts_its_lines() {
        assert_normal(&[
            ("|a\nb", ":><CR>", "|  a\nb"),
            ("|a\nb", ":1,2><CR>", "|  a\n  b"),
            ("|a\nb", ":1,2>><CR>", "|    a\n    b"),
            ("|  a\nb", ":<lt><CR>", "|a\nb"),
            ("|    a\nb", ":1,2<lt><lt><CR>", "|a\nb"),
        ]);
    }

    #[test]
    fn global_runs_a_command_on_matching_lines() {
        assert_normal(&[
            ("|a\nb\nb\nc", ":g/b/d<CR>", "a\n|c"),
            ("|a\nb\nb\nc", ":v/b/d<CR>", "b\n|b"),
            ("|a\nb\nb\nc", ":g!/b/d<CR>", "b\n|b"),
            ("|a\nb\nb\nc", ":g/b/s/b/B/<CR>", "a\nB\n|B\nc"),
            ("|a\nb\nc\nb", ":g/b/m 0<CR>", "|b\nb\na\nc"),
            ("a\n|b\nc", ":g/b/><CR>", "a\n|  b\nc"),
            // patterns that match no text still pick their lines
            ("|a\n\nb\n", ":g/^$/d<CR>", "a\n|b"),
            ("|a\nb\nc", ":g/^/m0<CR>", "|c\nb\na"),
            // an empty pattern in the command is :g's own, which becomes the last search
            ("|foo 1\nbar\nfoo 2", ":g/foo/s//X/<CR>", "X 1\nbar\n|X 2"),
            ("|a\nb\na", ":g/a/d<CR>ggn", "|b"),
            // the whole `:g` is one undo step, back to where the cursor stood
            ("|a\nb\nb\nc", ":g/b/d<CR>u", "|a\nb\nb\nc"),
        ]);
    }

    #[test]
    fn a_line_command_says_what_went_wrong() {
        let said = |keys: &str| {
            let editor = editor_after(Buffer::from_text("a\nb"), keys);
            editor.status().map(str::to_string)
        };
        assert_eq!(
            said(":g/q/d<CR>"),
            Some("E486: Pattern not found: q".to_string())
        );
        assert_eq!(
            said(":1,2m1<CR>"),
            Some("E134: Cannot move a range of lines into itself".to_string())
        );
        assert_eq!(said(":5d<CR>"), Some("E16: Invalid range".to_string()));
        assert_eq!(
            said(":m 0x<CR>"),
            Some("E488: Trailing characters: x".to_string())
        );
        assert_eq!(
            said(":d 3<CR>"),
            Some("E354: Invalid register name: '3'".to_string())
        );
    }

    #[test]
    fn substitute_reports_like_vim() {
        let said = |text: &str, keys: &str| {
            let editor = editor_after(Buffer::from_text(text), keys);
            editor.status().map(str::to_string)
        };
        assert_eq!(
            said("a\nb", ":s/x/y/<CR>"),
            Some("E486: Pattern not found: x".to_string())
        );
        assert_eq!(said("a", ":s/x/y/e<CR>"), None);
        assert_eq!(said("a", ":s/a/b/<CR>"), None);
        assert_eq!(
            said("a a\na a", ":%s/a/b/g<CR>"),
            Some("4 substitutions on 2 lines".to_string())
        );
        assert_eq!(
            said("a", ":5,6s/a/b/<CR>"),
            Some("E16: Invalid range".to_string())
        );
        assert_eq!(
            said("a", ":'<lt>,'>s/a/b/<CR>"),
            Some("E20: Mark not set".to_string())
        );
    }

    #[test]
    fn substitute_asks_about_each_match_with_the_c_flag() {
        assert_normal(&[
            // `y` takes this match and asks about the next; `n` leaves it
            ("|a a", ":s/a/b/gc<CR>yy", "|b b"),
            ("|a a", ":s/a/b/gc<CR>yn", "|b a"),
            // `a` takes this one and every one after it
            ("|a a", ":s/a/b/gc<CR>na", "|a b"),
            ("|a a\na a", ":s/a/b/gc<CR>a", "|b b\na a"),
            ("|a a\na a", ":%s/a/b/gc<CR>a", "b b\n|b b"),
            // `l` takes this one and stops; `q` and `<Esc>` stop at once
            ("|a a\na a", ":s/a/b/gc<CR>l", "|b a\na a"),
            ("|a a\na a", ":s/a/b/gc<CR>q", "|a a\na a"),
            ("|a a\na a", ":s/a/b/gc<CR><Esc>", "|a a\na a"),
            // without g, one match per line
            ("|a\na", ":%s/a/b/c<CR>ny", "a\n|b"),
            // a line break in the replacement carries on after the lines it made
            ("|a\na", r":%s/a/X\rb/gc<CR>yy", "X\nb\nX\n|b"),
            // a pattern matching no text asks about every line
            ("|a\nb", ":%s/^/# /c<CR>a", "# a\n|# b"),
            ("|a\nb", ":%s/^/# /gc<CR>ny", "a\n|# b"),
            // every match asked about is one undo step
            ("|a\na", ":%s/a/b/gc<CR>yyu", "|a\na"),
        ]);
    }

    #[test]
    fn asking_about_a_match_asks_in_the_status_line() {
        let said = |text: &str, keys: &str| {
            let editor = editor_after(Buffer::from_text(text), keys);
            editor.status().map(str::to_string)
        };
        assert_eq!(
            said("a b", ":s/a/b/c<CR>"),
            Some("replace with b (y/n/a/q/l)?".to_string())
        );
        assert_eq!(
            said("a", r":s/a/X\rb/c<CR>"),
            Some(r"replace with X\rb (y/n/a/q/l)?".to_string())
        );
        // the lines the replacement put in don't end the range early
        assert_eq!(
            said("a\na", r":%s/a/X\rb/gc<CR>y"),
            Some(r"replace with X\rb (y/n/a/q/l)?".to_string())
        );
        // counted per line, as Neovim
        assert_eq!(
            said("a a a\na", ":%s/a/b/gc<CR>yyyy"),
            Some("4 substitutions on 2 lines".to_string())
        );
        // matches were found, only not taken: nothing to say
        assert_eq!(said("a a\na a", ":%s/a/b/gc<CR>q"), None);
        assert_eq!(said("a a\na a", ":%s/a/b/gc<CR>nnnn"), None);
        // a pattern that matches nothing asks nothing
        assert_eq!(
            said("a b", ":s/q/x/c<CR>"),
            Some("E486: Pattern not found: q".to_string())
        );
    }

    #[test]
    fn moving_or_copying_lines_past_the_end_is_refused() {
        for keys in ["G:m+1<CR>", ":m 9<CR>", ":t 9<CR>", "G:t+1<CR>"] {
            let editor = editor_after(Buffer::from_text("a\nb"), keys);
            assert_eq!(editor.buffer().text(), "a\nb", "{keys}");
            assert_eq!(editor.status(), Some("E16: Invalid range"), "{keys}");
        }
    }

    #[test]
    fn global_without_a_pattern_uses_the_last_search() {
        assert_normal(&[("|a\nb\nc", "/b<CR>:g//d<CR>", "a\n|c")]);
        let editor = editor_after(Buffer::from_text("a\nb"), ":g//d<CR>");
        assert_eq!(editor.buffer().text(), "a\nb");
        assert_eq!(editor.status(), Some("E35: No previous regular expression"));
    }

    #[test]
    fn substitute_asked_about_looks_past_what_it_put_in() {
        assert_normal(&[
            ("|a", ":s/$/x/gc<CR>a", "|ax"),
            ("|a", r":s/$/\rx/gc<CR>a", "a\n|x"),
            ("|ab", r":s/a/\ra/gc<CR>a", "\n|ab"),
            ("|a\nb", r":%s/a/X\ra/c<CR>a", "X\n|a\nb"),
            ("|a a", r":s/a/\rb/gc<CR>yy", "\nb \n|b"),
        ]);
    }
}
