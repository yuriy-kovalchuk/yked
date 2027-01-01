//! `:s/…/…/c`: asking about every match, one key at a time, as vim's confirm flag does.
//! While it asks, the session sends each key to `Editor::answer_substitute`.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::Editor;
use super::command::REPORT_ABOVE;
use crate::input::Key;
use crate::text::{Buffer, Position};
use crate::vim::ex::Substitute;
use crate::vim::first_non_blank;
use crate::vim::search::Search;

/// What the keys answering a match mean.
#[derive(PartialEq, Eq)]
enum Answer {
    Replace,
    Skip,
    /// `a`: this one and every one after it, without asking again.
    ReplaceRest,
    /// `l`: this one, then stop.
    ReplaceLast,
    Stop,
}

/// A `:s` whose matches are answered one by one: enough to carry on after each answer.
pub(super) struct ConfirmSubstitute {
    search: Search,
    /// The replacement, with `~` already in place.
    replacement: String,
    /// `g`: ask about every match on a line, not just the first.
    all: bool,
    quiet: bool,
    /// For E486, when nothing was replaced.
    pattern: String,
    /// The line and column the next match is looked for from, and the range's last line.
    line: usize,
    col: usize,
    last_line: usize,
    /// Whether a match that had text ends right before `col`.
    is_after_text: bool,
    /// The match being asked about: line, first column, one past its last.
    asked: (usize, usize, usize),
    /// Whether any match was asked about: declining them all is no error.
    found: bool,
    replaced: usize,
    lines: usize,
    /// Where the last line replaced on now ends, so a line is counted once.
    counted_line: Option<usize>,
    cursor_line: Option<usize>,
}

impl ConfirmSubstitute {
    /// The next match to ask about, from `line` and `col` on.
    fn next_match(&mut self, buffer: &Buffer) -> Option<(usize, usize, usize)> {
        loop {
            if self.line > self.last_line {
                return None;
            }
            let from = |col| self.search.span_from(buffer, self.line, col);
            let found = match from(self.col) {
                // no text right after a match is no match of its own
                Some((start, end)) if start == end && self.is_after_text && start == self.col => {
                    from(self.col + 1)
                }
                found => found,
            };
            if let Some((start, end)) = found {
                let matched = (self.line, start, end);
                self.asked = matched;
                self.found = true;
                return Some(matched);
            }
            self.line += 1;
            self.col = 0;
            self.is_after_text = false;
        }
    }

    /// Looks past the match just answered, which ends at `end` now: the text its replacement
    /// put in is not searched again. The range's end moves down with the line breaks put in.
    fn after(&mut self, end: Position) {
        let (_, start, old_end) = self.asked;
        self.last_line += end.line - self.line;
        self.line = end.line;
        if self.all {
            // past a match of no text too, or it is found again
            self.col = end.col + usize::from(start == old_end);
            self.is_after_text = start != old_end;
        } else {
            self.line += 1;
            self.col = 0;
        }
    }
}

impl Editor {
    /// Whether `:s/…/…/c` is waiting for the answer to a match.
    pub fn is_confirming_substitute(&self) -> bool {
        self.confirm_substitute.is_some()
    }

    /// `:s/…/…/c`: start asking, from the range's first match.
    pub(super) fn ask_about(
        &mut self,
        search: Search,
        substitute: &Substitute,
        first: usize,
        last: usize,
    ) {
        let mut asking = ConfirmSubstitute {
            search,
            replacement: substitute.replacement.clone(),
            all: substitute.all,
            quiet: substitute.quiet,
            pattern: substitute.pattern.clone(),
            line: first,
            col: 0,
            last_line: last,
            is_after_text: false,
            asked: (first, 0, 0),
            found: false,
            replaced: 0,
            lines: 0,
            counted_line: None,
            cursor_line: None,
        };
        // every match lights up while its line is asked about
        self.search = Some(asking.search.clone());
        self.is_search_highlighted = true;
        match asking.next_match(&self.doc.buffer) {
            Some(found) => {
                self.confirm_substitute = Some(asking);
                self.ask_again(found);
            }
            None => self.finish_substitute(asking),
        }
    }

    /// The prompt for the match at `found`: the cursor goes onto it.
    fn ask_again(&mut self, found: (usize, usize, usize)) {
        let Some(replacement) = self
            .confirm_substitute
            .as_ref()
            .map(|asking| asking.replacement.replace('\n', "\\r"))
        else {
            return;
        };
        self.place_cursor(Position::new(found.0, found.1));
        self.status = Some(format!("replace with {replacement} (y/n/a/q/l)?"));
    }

    /// `y` / `n` / `a` / `q` / `l`, while `:s/…/…/c` asks about a match.
    pub(super) fn answer_substitute(&mut self, key: Key) {
        let Some(mut asking) = self.confirm_substitute.take() else {
            return;
        };
        let answer = match key.code {
            KeyCode::Char('y' | ' ') => Answer::Replace,
            KeyCode::Char('n') => Answer::Skip,
            KeyCode::Char('a') => Answer::ReplaceRest,
            KeyCode::Char('l') => Answer::ReplaceLast,
            KeyCode::Char('q') | KeyCode::Esc => Answer::Stop,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Answer::Stop,
            _ => {
                self.confirm_substitute = Some(asking);
                return;
            }
        };
        let end = if matches!(answer, Answer::Skip | Answer::Stop) {
            Position::new(asking.asked.0, asking.asked.2)
        } else {
            self.replace_asked(&mut asking)
        };
        asking.after(end);
        // `q` and `l` end the command here; `a` takes the rest without asking again
        if matches!(answer, Answer::Stop | Answer::ReplaceLast) {
            self.finish_substitute(asking);
            return;
        }
        if answer == Answer::ReplaceRest {
            while asking.next_match(&self.doc.buffer).is_some() {
                let end = self.replace_asked(&mut asking);
                asking.after(end);
            }
            self.finish_substitute(asking);
            return;
        }
        match asking.next_match(&self.doc.buffer) {
            Some(found) => {
                self.confirm_substitute = Some(asking);
                self.ask_again(found);
            }
            None => self.finish_substitute(asking),
        }
    }

    /// `:s/…/…/c` stops asking, as `q` does: another tab or text is about to take its place.
    pub(super) fn stop_asking(&mut self) {
        if let Some(asking) = self.confirm_substitute.take() {
            self.finish_substitute(asking);
        }
    }

    /// Replaces the match asked about; where its replacement ends.
    fn replace_asked(&mut self, asking: &mut ConfirmSubstitute) -> Position {
        let (line, start, end) = asking.asked;
        let text = self.doc.buffer.line(line).to_string();
        let Some((new, _)) = asking
            .search
            .substitute_at(&text, start, &asking.replacement)
        else {
            return Position::new(line, end);
        };
        let end_of_line = Position::new(line, self.doc.buffer.line_len(line));
        self.doc.buffer.remove(Position::new(line, 0), end_of_line);
        self.doc.buffer.insert(Position::new(line, 0), &new);
        let added = new.matches('\n').count();
        asking.replaced += 1;
        if asking.counted_line != Some(line) {
            asking.lines += 1;
        }
        asking.counted_line = Some(line + added);
        asking.cursor_line = Some(line + added);
        // what followed the match follows its replacement
        let rest = text.chars().count() - end;
        let last = new.rsplit('\n').next().unwrap_or_default();
        Position::new(line + added, last.chars().count() - rest)
    }

    /// The command is over: the cursor and the counts, as plain `:s` leaves them, and one
    /// undo step for all the matches that were replaced.
    fn finish_substitute(&mut self, asking: ConfirmSubstitute) {
        self.doc.buffer.commit_change(self.view.change_start);
        if asking.replaced == 0 {
            self.status = (!asking.quiet && !asking.found)
                .then(|| format!("E486: Pattern not found: {}", asking.pattern));
            return;
        }
        let line = asking
            .cursor_line
            .unwrap_or(asking.line)
            .min(self.doc.buffer.last_line());
        self.place_cursor(Position::new(line, first_non_blank(&self.doc.buffer, line)));
        self.status = if asking.replaced > REPORT_ABOVE {
            Some(format!(
                "{} substitutions on {}",
                asking.replaced,
                crate::text::counted(asking.lines, "line")
            ))
        } else {
            None
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::editor_after;
    use crate::text::Buffer;

    #[test]
    fn a_takes_the_same_matches_as_without_asking() {
        for (text, command) in [
            ("aaaa", "s/aa/a/g"),
            ("xab", "s/x*/-/g"),
            ("aXbX", "s/X/XX/g"),
            ("a b", "s/\\<lt>/_/g"),
        ] {
            let plain = editor_after(Buffer::from_text(text), &format!(":{command}<CR>"));
            let asked = editor_after(Buffer::from_text(text), &format!(":{command}c<CR>a"));
            assert_eq!(asked.buffer().text(), plain.buffer().text(), "{command}");
        }
    }
}
