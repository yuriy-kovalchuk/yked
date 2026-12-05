//! Motions: where a key sends the cursor. Each family of motions lives in its own file.

mod find;
mod pair;
mod paragraph;
pub(super) mod sentence;
mod word;

pub use find::{Find, FindKind};
pub use word::{Class as WordClass, WordKind, class as word_class};

use super::Mode;
use super::search::Search;
use crate::text::{Buffer, Cursor, END_OF_LINE, Position};

/// A cursor movement. Operators reuse these to describe the text they act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    LineStart,
    FirstNonBlank,
    LineEnd,
    FirstLine,
    LastLine,
    NextWordStart(WordKind),
    NextWordEnd(WordKind),
    PrevWordStart(WordKind),
    /// `ge` / `gE`: back to the end of the word before.
    PrevWordEnd(WordKind),
    /// What `cw` changes: like `e`, but a cursor already on a word's last char stays put.
    CurrentWordEnd(WordKind),
    Find(Find),
    RepeatFind {
        reversed: bool,
    },
    MatchingPair,
    NextParagraph,
    PrevParagraph,
    /// `)`: the start of the next sentence.
    NextSentence,
    /// `(`: the start of this sentence, or of the one before when already there.
    PrevSentence,
    /// `+` / `<CR>`: `count` lines down, on the first non-blank char.
    NextLineFirstNonBlank,
    /// `-`: `count` lines up, on the first non-blank char.
    PrevLineFirstNonBlank,
    /// `_`: `count - 1` lines down, on the first non-blank char (`d_` takes the line).
    CurrentLineFirstNonBlank,
    /// `|`: column `count` of the line (the first without one).
    Column,
    /// `M`: the middle line of the window, on its first non-blank char.
    WindowMiddle,
    /// `'{mark}` (`linewise`: its line, on the first non-blank char) / `` `{mark} ``.
    ToMark {
        mark: char,
        linewise: bool,
    },
    /// `n` (and `N`, reversed): the next match of the last search further down (up), even
    /// after `?` or `#`, as LazyVim maps them.
    SearchNext {
        reversed: bool,
    },
    /// `s` / `S` (`nodes`), LazyVim's flash: labels show on the screen's matches of what is
    /// typed next (on the syntax nodes around the cursor); the editor waits for one.
    JumpLabels {
        nodes: bool,
    },
    /// Where a jump label took the cursor.
    JumpTo(Position),
}

/// How much text an operator takes when it is given this motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionKind {
    /// Up to, not including, the target (`w`, `h`, `}`).
    Exclusive,
    /// Up to and including the target (`e`, `$`, `f`).
    Inclusive,
    /// Every line from the cursor's to the target's (`j`, `G`).
    Linewise,
}

/// Everything a motion may need besides the cursor. New motions add fields here.
#[derive(Debug, Clone, Copy)]
pub struct MotionContext<'a> {
    pub buffer: &'a Buffer,
    pub mode: Mode,
    /// After an operator (`dl`), the cursor may reach the end of the line.
    pub operator_pending: bool,
    pub count: Option<usize>,
    /// The last `f`/`t`/`F`/`T`, for `;` and `,`.
    pub last_find: Option<Find>,
    /// The last `/` or `?`, for `n` and `N`.
    pub search: Option<&'a Search>,
    /// The lines the window shows, first and last, for `M`; `None` where there is no window.
    pub window: Option<(usize, usize)>,
    /// Where the mark of a `ToMark` motion is, if it is set in this file.
    pub mark: Option<Position>,
}

impl MotionContext<'_> {
    fn clamp_col(&self, line: usize, col: usize) -> usize {
        let len = self.buffer.line_len(line);
        let limit = if self.operator_pending || self.mode.is_typing() {
            len
        } else {
            len.saturating_sub(1)
        };
        col.min(limit)
    }

    /// The find that `;`/`,` repeat, turned around for `,`.
    fn repeated_find(&self, reversed: bool) -> Option<Find> {
        let find = self.last_find?;
        Some(if reversed { find.reversed() } else { find })
    }
}

impl Motion {
    /// Where the cursor lands, limited to what the mode allows; `None` when the motion fails.
    pub fn apply(self, cursor: Cursor, context: &MotionContext) -> Option<Cursor> {
        let buffer = context.buffer;
        let steps = context.count.unwrap_or(1);
        let Position { line, col } = cursor.pos;
        let last_line = buffer.last_line();
        let target = match self {
            Motion::Left => Position::new(line, col.saturating_sub(steps)),
            Motion::Right => Position::new(line, col.saturating_add(steps)),
            Motion::Up if line == 0 => return None,
            Motion::Up => return Some(to_line(cursor, line.saturating_sub(steps), context)),
            Motion::Down if line == last_line => return None,
            Motion::Down => {
                let line = line.saturating_add(steps).min(last_line);
                return Some(to_line(cursor, line, context));
            }
            Motion::LineStart => Position::new(line, 0),
            Motion::FirstNonBlank => Position::new(line, first_non_blank(buffer, line)),
            Motion::LineEnd => {
                // `3$` ends two lines down; in Visual mode `$` also takes the line break
                let line = (line + steps - 1).min(last_line);
                let len = buffer.line_len(line);
                let col = if context.mode.is_visual() || context.mode.is_typing() {
                    len
                } else {
                    len.saturating_sub(1)
                };
                return Some(Cursor {
                    pos: Position::new(line, col),
                    preferred_col: END_OF_LINE,
                });
            }
            Motion::FirstLine => {
                let line = context.count.map_or(0, |n| (n - 1).min(last_line));
                return Some(to_line(cursor, line, context));
            }
            Motion::LastLine => {
                let line = context.count.map_or(last_line, |n| (n - 1).min(last_line));
                return Some(to_line(cursor, line, context));
            }
            Motion::NextWordStart(kind) => word::next_start(buffer, cursor.pos, kind, steps),
            Motion::NextWordEnd(kind) => word::next_end(buffer, cursor.pos, kind, steps),
            Motion::PrevWordStart(kind) => word::prev_start(buffer, cursor.pos, kind, steps),
            Motion::CurrentWordEnd(kind) => word::current_end(buffer, cursor.pos, kind, steps),
            Motion::PrevWordEnd(kind) => word::prev_end(buffer, cursor.pos, kind, steps),
            Motion::Find(find) => find::target(buffer, cursor.pos, find, steps, false)?,
            Motion::RepeatFind { reversed } => {
                let find = context.repeated_find(reversed)?;
                find::target(buffer, cursor.pos, find, steps, true)?
            }
            Motion::MatchingPair => pair::matching(buffer, cursor.pos)?,
            // the editor shows labels instead; it never moves the cursor itself
            Motion::JumpLabels { .. } => return None,
            Motion::JumpTo(pos) => return Some(Cursor::at(pos)),
            Motion::SearchNext { reversed } => {
                let search = context.search?;
                search.find(buffer, cursor.pos, !reversed, steps)?.start
            }
            Motion::NextParagraph => paragraph::next(buffer, cursor.pos, steps),
            Motion::PrevParagraph => paragraph::prev(buffer, cursor.pos, steps),
            Motion::NextSentence => sentence::next(buffer, cursor.pos, steps)?,
            Motion::PrevSentence => sentence::prev(buffer, cursor.pos, steps)?,
            Motion::NextLineFirstNonBlank if line == last_line => return None,
            Motion::NextLineFirstNonBlank => {
                let line = line.saturating_add(steps).min(last_line);
                Position::new(line, first_non_blank(buffer, line))
            }
            Motion::PrevLineFirstNonBlank if line == 0 => return None,
            Motion::PrevLineFirstNonBlank => {
                let line = line.saturating_sub(steps);
                Position::new(line, first_non_blank(buffer, line))
            }
            Motion::CurrentLineFirstNonBlank => {
                let line = line.saturating_add(steps - 1).min(last_line);
                Position::new(line, first_non_blank(buffer, line))
            }
            Motion::Column => {
                let col = context.clamp_col(line, steps - 1);
                return Some(Cursor {
                    pos: Position::new(line, col),
                    preferred_col: steps - 1,
                });
            }
            Motion::ToMark { linewise: true, .. } => {
                let line = context.mark?.line;
                Position::new(line, first_non_blank(buffer, line))
            }
            Motion::ToMark { .. } => context.mark?,
            Motion::WindowMiddle => {
                let (top, bottom) = context.window?;
                let bottom = bottom.min(last_line);
                let line = top.min(bottom) + (bottom.saturating_sub(top)) / 2;
                Position::new(line, first_non_blank(buffer, line))
            }
        };
        let col = context.clamp_col(target.line, target.col);
        Some(Cursor::at(Position::new(target.line, col)))
    }

    /// Whether moving with it is a jump, which `Ctrl+O` comes back from, as in vim.
    pub fn is_jump(self) -> bool {
        matches!(
            self,
            Motion::FirstLine
                | Motion::LastLine
                | Motion::SearchNext { .. }
                | Motion::MatchingPair
                | Motion::NextParagraph
                | Motion::PrevParagraph
                | Motion::NextSentence
                | Motion::PrevSentence
                | Motion::WindowMiddle
                | Motion::ToMark { .. }
                | Motion::JumpTo(_)
        )
    }

    pub fn kind(self, context: &MotionContext) -> MotionKind {
        match self {
            Motion::Up
            | Motion::Down
            | Motion::FirstLine
            | Motion::LastLine
            | Motion::NextLineFirstNonBlank
            | Motion::PrevLineFirstNonBlank
            | Motion::CurrentLineFirstNonBlank
            | Motion::WindowMiddle
            | Motion::ToMark { linewise: true, .. } => MotionKind::Linewise,
            Motion::LineEnd
            | Motion::NextWordEnd(_)
            | Motion::PrevWordEnd(_)
            | Motion::CurrentWordEnd(_)
            | Motion::MatchingPair => MotionKind::Inclusive,
            Motion::Find(find) => find.kind.motion_kind(),
            Motion::RepeatFind { reversed } => context
                .repeated_find(reversed)
                .map_or(MotionKind::Exclusive, |find| find.kind.motion_kind()),
            Motion::Left
            | Motion::Right
            | Motion::LineStart
            | Motion::FirstNonBlank
            | Motion::NextWordStart(_)
            | Motion::PrevWordStart(_)
            | Motion::NextParagraph
            | Motion::PrevParagraph
            | Motion::NextSentence
            | Motion::PrevSentence
            | Motion::Column
            | Motion::ToMark {
                linewise: false, ..
            }
            | Motion::SearchNext { .. }
            | Motion::JumpLabels { .. }
            | Motion::JumpTo(_) => MotionKind::Exclusive,
        }
    }
}

/// Vertical moves aim for the remembered column and keep remembering it.
fn to_line(cursor: Cursor, line: usize, context: &MotionContext) -> Cursor {
    Cursor {
        pos: Position::new(line, context.clamp_col(line, cursor.preferred_col)),
        preferred_col: cursor.preferred_col,
    }
}

/// Column of the first non-blank char on `line`, or its length when it is all blank.
pub fn first_non_blank(buffer: &Buffer, line: usize) -> usize {
    let text = buffer.line(line);
    text.chars()
        .position(|c| !c.is_whitespace())
        .unwrap_or(text.len_chars())
}

#[cfg(test)]
mod tests {
    use crate::testing::assert_normal;
    use crate::text::Position;

    #[test]
    fn horizontal_motions() {
        assert_normal(&[
            ("ab|c", "h", "a|bc"),
            ("|abc", "h", "|abc"),
            ("a|bc", "l", "ab|c"),
            ("ab|c", "l", "ab|c"),
            ("abcde|f", "3h", "ab|cdef"),
            ("|abcdef", "9l", "abcde|f"),
            ("ab|c", "0", "|abc"),
            ("|abc", "$", "ab|c"),
            ("ab|cd", "|", "|abcd"),
            ("|abcd", "3|", "ab|cd"),
            ("|abcd", "9|", "abc|d"),
            ("|", "$", "|"),
            ("  a|b", "^", "  |ab"),
            ("|   ", "^", "  | "),
        ]);
    }

    #[test]
    fn line_end_with_a_count_moves_down() {
        assert_normal(&[("|ab\ncd\nef", "2$", "ab\nc|d\nef")]);
    }

    #[test]
    fn vertical_motions() {
        assert_normal(&[
            ("a|bc\ndef", "j", "abc\nd|ef"),
            ("abc\nd|ef", "k", "a|bc\ndef"),
            ("a|bc\ndef", "k", "a|bc\ndef"),
            ("abc\nd|ef", "j", "abc\nd|ef"),
            ("|a\nb\nc\nd", "2j", "a\nb\n|c\nd"),
            ("|a\nb", "99j", "a\n|b"),
            ("abc\nd|ef\nghi", "gg", "a|bc\ndef\nghi"),
            ("a|bc\ndef\nghi", "G", "abc\ndef\ng|hi"),
            ("|a\nb\nc", "2G", "a\n|b\nc"),
            ("a\nb\n|c", "1gg", "|a\nb\nc"),
            ("|a\nb", "9G", "a\n|b"),
        ]);
    }

    #[test]
    fn line_motions_land_on_the_first_non_blank_char() {
        assert_normal(&[
            ("a|b\n  cd\nef", "+", "ab\n  |cd\nef"),
            ("a|b\n  cd\nef", "<CR>", "ab\n  |cd\nef"),
            ("|ab\ncd\n  ef", "2+", "ab\ncd\n  |ef"),
            ("|ab\ncd", "9+", "ab\n|cd"),
            ("ab\n|cd", "+", "ab\n|cd"),
            ("  ab\nc|d", "-", "  |ab\ncd"),
            ("a|b", "-", "a|b"),
            ("  a|b\ncd", "_", "  |ab\ncd"),
            ("|ab\n  cd", "2_", "ab\n  |cd"),
            ("a\n|b\nc", "d_", "a\n|c"),
            ("a\n|b\nc", "d+", "|a"),
            ("a\n|b\nc", "d-", "|c"),
            ("ab\nc|d\nef", "c|X<Esc>", "ab\n|Xd\nef"),
        ]);
    }

    #[test]
    fn m_goes_to_the_middle_of_the_window() {
        // the test window shows 21 lines
        let text = vec!["  x"; 50].join("\n");
        let editor = crate::testing::editor_after(crate::text::Buffer::from_text(&text), "M");
        assert_eq!(editor.cursor().pos, Position::new(10, 2));
        let editor = crate::testing::editor_after(crate::text::Buffer::from_text("a\nb\nc"), "M");
        assert_eq!(editor.cursor().pos, Position::new(1, 0));
        let editor = crate::testing::editor_after(crate::text::Buffer::from_text(&text), "dM");
        assert_eq!(editor.buffer().line_count(), 39);
    }

    #[test]
    fn vertical_motions_return_to_the_remembered_column() {
        assert_normal(&[
            ("abcd|e\nx\nabcdef", "j", "abcde\n|x\nabcdef"),
            ("abcd|e\nx\nabcdef", "jj", "abcde\nx\nabcd|ef"),
            ("|ab\nabcdef", "$j", "ab\nabcde|f"),
        ]);
    }
}
