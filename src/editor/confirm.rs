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
            let found = self
                .search
                .spans_on(buffer, self.line)
                .into_iter()
                .find(|(start, _)| *start >= self.col);
            if let Some((start, end)) = found {
                let matched = (self.line, start, end);
                self.asked = matched;
                self.found = true;
                return Some(matched);
            }
            self.line += 1;
            self.col = 0;
        }
    }

    /// Looks past the match just answered: `added` is the line breaks the replacement put in
    /// and `delta` how many chars the line gained.
    fn after(&mut self, start: usize, end: usize, added: usize, delta: isize) {
        if added > 0 {
            // the rest of the line moved onto the last line the replacement made, and the
            // range's end moved down with it
            self.line += added;
            self.last_line += added;
            self.col = 0;
        } else if self.all {
            let next = (end as isize + delta).max(0) as usize;
            // past a match of no text that was left as it was, or it is found again
            self.col = if start == end && delta == 0 {
                next + 1
            } else {
                next
            };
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
        let (line, start, end) = asking.asked;
        let (added, delta) = if matches!(
            answer,
            Answer::Replace | Answer::ReplaceRest | Answer::ReplaceLast
        ) {
            self.replace_match(&mut asking, line, start)
        } else {
            (0, 0)
        };
        asking.after(start, end, added, delta);
        // `q` and `l` end the command here; `a` takes the rest without asking again
        if matches!(answer, Answer::Stop | Answer::ReplaceLast) {
            self.finish_substitute(asking);
            return;
        }
        if answer == Answer::ReplaceRest {
            while let Some((line, start, end)) = asking.next_match(&self.doc.buffer) {
                let (added, delta) = self.replace_match(&mut asking, line, start);
                asking.after(start, end, added, delta);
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

    /// Replaces the match `start..end` on `line`; the line breaks it put in and the chars the
    /// line gained.
    fn replace_match(
        &mut self,
        asking: &mut ConfirmSubstitute,
        line: usize,
        start: usize,
    ) -> (usize, isize) {
        let text = self.doc.buffer.line(line).to_string();
        let Some((new, _)) = asking
            .search
            .substitute_at(&text, start, &asking.replacement)
        else {
            return (0, 0);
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
        (
            added,
            new.chars().count() as isize - text.chars().count() as isize,
        )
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
