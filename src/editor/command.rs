//! `:` commands on lines: working out a range, `:42` and `:s`.

use super::Editor;
use crate::text::Position;
use crate::text::counted;
use crate::vim::ex::{Address, LineAddress, LineRange, Substitute};
use crate::vim::first_non_blank;
use crate::vim::search::Search;

/// More changes than this and `:s` says how many, as vim's 'report'.
const REPORT_ABOVE: usize = 2;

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
    pub(super) fn substitute(&mut self, substitute: &Substitute) {
        let range = substitute.range.unwrap_or(LineRange::CURRENT);
        let (first, last) = match self.lines_of(range) {
            Ok(lines) => lines,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let pattern = match (&self.search, substitute.pattern.as_str()) {
            (Some(search), "") => search.pattern.clone(),
            (None, "") => {
                self.status = Some("E35: No previous regular expression".to_string());
                return;
            }
            (_, pattern) => pattern.to_string(),
        };
        let case = match substitute.ignore_case {
            Some(true) => r"\c",
            Some(false) => r"\C",
            None => "",
        };
        let search = match Search::new(&format!("{pattern}{case}"), true) {
            Ok(search) => search,
            Err(message) => {
                self.status = Some(message);
                return;
            }
        };
        let (replaced, lines, cursor_line) =
            self.replace_on_lines(&search, substitute, first, last);
        if replaced == 0 {
            if !substitute.quiet {
                self.status = Some(format!("E486: Pattern not found: {pattern}"));
            }
            return;
        }
        // the pattern becomes the last search, so `n` finds the next one, as in vim
        if let Ok(last_search) = Search::new(&pattern, true) {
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
        };
        Ok(base + address.offset)
    }
}

fn mark_not_set() -> String {
    "E20: Mark not set".to_string()
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_normal, editor_after, type_keys};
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
        assert_eq!(
            type_keys("|a", ":s/a/b/c<CR>").0,
            "|a",
            "the c flag changes nothing"
        );
    }
}
