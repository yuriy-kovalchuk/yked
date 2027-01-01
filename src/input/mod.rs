//! Turning key presses into actions. Knows nothing about terminals or buffers.
//!
//! Normal-mode grammar: `["{reg}] [count] (operator [count] (motion | same operator) | motion | command)`.
//! In Visual mode an operator acts on the selection right away.

mod key;
mod keymap;

pub use key::Key;
pub use keymap::{Binding, CharArgument, CountedCommand, Keymap, Lookup};

use ratatui::crossterm::event::KeyCode;

use crate::action::Action;
use crate::prompt_history::PromptHistory;
use crate::vim::{Find, Mode, Motion, Operator};

/// Collects keys until they form a complete command, then hands back its actions.
pub struct Dispatcher {
    keymap: Keymap,
    /// Every key of the command being typed, shown in the status bar like vim's `showcmd`.
    typed: Vec<Key>,
    register: Option<char>,
    count: Option<usize>,
    operator: Option<Operator>,
    /// A count typed after the operator (`d3w`); multiplies the first one.
    motion_count: Option<usize>,
    /// The keys after the count, matched against the keymap.
    sequence: Vec<Key>,
    awaiting_char: Option<CharArgument>,
    /// The pattern being typed after `/` (`true`) or `?` (`false`).
    search_input: Option<(bool, String)>,
    /// The patterns searched for before, for `<Up>` / `<Down>` in the search prompt.
    search_history: PromptHistory,
}

/// The most times a count repeats a key (`3L`, `5u`): each one is an action of its own.
const MAX_REPEAT: usize = 10_000;

impl Dispatcher {
    pub fn new(keymap: Keymap) -> Self {
        Self {
            keymap,
            typed: Vec::new(),
            register: None,
            count: None,
            operator: None,
            motion_count: None,
            sequence: Vec::new(),
            awaiting_char: None,
            search_input: None,
            search_history: PromptHistory::default(),
        }
    }

    /// Keeps the searched patterns in `history` (and where it is stored).
    pub fn set_search_history(&mut self, history: PromptHistory) {
        self.search_history = history;
    }

    pub fn pending(&self) -> &[Key] {
        &self.typed
    }

    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The search prompt while a pattern is typed: `/` or `?`, and the pattern so far.
    pub fn search_prompt(&self) -> Option<(char, &str)> {
        let (forward, pattern) = self.search_input.as_ref()?;
        Some((if *forward { '/' } else { '?' }, pattern))
    }

    pub fn feed(&mut self, mode: Mode, key: Key) -> Vec<Action> {
        self.typed.push(key);
        if self.search_input.is_some() {
            return self.search_key(mode, key);
        }
        if let Some(argument) = self.awaiting_char.take() {
            return self.with_char(mode, argument, key);
        }
        if self.is_count_key(mode, key)
            && let Some(digit) = count_digit(key, true)
        {
            let count = self.current_count().unwrap_or(0);
            *self.current_count_mut() = Some(count.saturating_mul(10).saturating_add(digit));
            return Vec::new();
        }

        // LazyVim's gco / gcO: not motions, so caught before the operator waits for one
        if self.operator == Some(Operator::Comment)
            && self.sequence.is_empty()
            && let Some(above) = [('o', false), ('O', true)]
                .into_iter()
                .find_map(|(c, above)| (key == Key::char(c)).then_some(above))
        {
            self.reset();
            return vec![Action::AddCommentLine { above }];
        }
        if let Some(operator) = self.operator
            && self.sequence.is_empty()
            && operator
                .line_key()
                .is_some_and(|line_key| key == Key::char(line_key))
        {
            return self.resolve(mode, Binding::Operator(operator));
        }
        self.sequence.push(key);
        let layer = if self.operator.is_some() {
            Mode::OperatorPending
        } else {
            mode
        };
        let binding = match self.keymap.lookup(layer, &self.sequence) {
            Lookup::Pending => return Vec::new(),
            Lookup::Matched(binding) => binding.clone(),
            Lookup::Unbound => {
                let keys = std::mem::take(&mut self.sequence);
                let was_complete_command = self.operator.is_none();
                self.reset();
                return if was_complete_command {
                    typed_text(mode, &keys)
                } else {
                    Vec::new()
                };
            }
        };
        self.sequence.clear();
        self.resolve(mode, binding)
    }

    fn resolve(&mut self, mode: Mode, binding: Binding) -> Vec<Action> {
        let register = self.register;
        let count = self.total_count();
        let actions = match (self.operator, binding) {
            (_, Binding::AwaitChar(argument)) => {
                self.awaiting_char = Some(argument);
                return Vec::new();
            }
            (_, Binding::StartSearch { forward }) => {
                self.search_input = Some((forward, String::new()));
                return Vec::new();
            }
            // only a motion, or the operator's own key, can complete a pending operator
            (Some(operator), Binding::Motion(motion)) => vec![Action::Operate {
                operator,
                motion,
                count,
                register,
            }],
            (Some(operator), Binding::TextObject { object, around }) => {
                vec![Action::OperateTextObject {
                    operator,
                    object,
                    around,
                    count,
                    register,
                }]
            }
            (Some(pending), Binding::Operator(operator)) if pending == operator => {
                vec![Action::OperateLines {
                    operator,
                    count,
                    register,
                }]
            }
            (Some(_), _) => Vec::new(),
            (None, Binding::Operator(operator)) if mode.is_visual() => {
                vec![Action::OperateSelection {
                    operator,
                    register,
                    linewise: false,
                }]
            }
            (None, Binding::LineOperator(operator)) if mode.is_visual() => {
                vec![Action::OperateSelection {
                    operator,
                    register,
                    linewise: true,
                }]
            }
            (None, Binding::Operator(operator)) => {
                self.operator = Some(operator);
                return Vec::new();
            }
            (None, Binding::LineOperator(operator)) => vec![Action::OperateLines {
                operator,
                count,
                register,
            }],
            (None, Binding::OperatorMotion(operator, motion)) => vec![Action::Operate {
                operator,
                motion,
                count,
                register,
            }],
            (None, Binding::Motion(motion)) => vec![Action::Move { motion, count }],
            (None, Binding::Put { before, style }) => vec![Action::Put {
                before,
                count,
                register,
                style,
            }],
            (None, Binding::TextObject { object, around }) => {
                vec![Action::SelectTextObject {
                    object,
                    around,
                    count,
                }]
            }
            (None, Binding::Counted(CountedCommand::Join { spaces })) => {
                vec![Action::JoinLines { count, spaces }]
            }
            (
                None,
                Binding::Counted(CountedCommand::AddToNumber {
                    subtract,
                    progressive,
                }),
            ) => {
                let amount = i64::try_from(count.unwrap_or(1)).unwrap_or(i64::MAX);
                vec![Action::AddToNumber {
                    delta: if subtract { -amount } else { amount },
                    progressive,
                }]
            }
            (None, Binding::Counted(CountedCommand::RepeatChange)) => {
                vec![Action::RepeatChange { count }]
            }
            (None, Binding::Counted(CountedCommand::ToggleCase)) => {
                vec![Action::ToggleCase { count }]
            }
            (None, Binding::Counted(CountedCommand::Scroll(scroll))) => {
                vec![Action::Scroll { scroll, count }]
            }
            (None, Binding::Repeat(action)) => vec![action; count.unwrap_or(1).min(MAX_REPEAT)],
            (None, Binding::Actions(actions)) => actions,
        };
        self.reset();
        actions
    }

    /// The char completes the command; anything that doesn't type a char cancels it.
    fn with_char(&mut self, mode: Mode, argument: CharArgument, key: Key) -> Vec<Action> {
        let Some(ch) = key.typed_char() else {
            self.reset();
            return Vec::new();
        };
        match argument {
            CharArgument::Find(kind) => {
                self.resolve(mode, Binding::Motion(Motion::Find(Find { kind, ch })))
            }
            CharArgument::Register => {
                self.register = Some(ch);
                Vec::new()
            }
            CharArgument::SetMark => {
                self.reset();
                vec![Action::SetMark(ch)]
            }
            CharArgument::InsertRegister => {
                self.reset();
                vec![Action::InsertRegister(ch)]
            }
            CharArgument::GoToMark { linewise } => {
                let motion = Motion::ToMark { mark: ch, linewise };
                self.resolve(mode, Binding::Motion(motion))
            }
            CharArgument::RecordMacro => {
                self.reset();
                vec![Action::RecordMacro(ch)]
            }
            CharArgument::PlayMacro => {
                let count = self.total_count();
                self.reset();
                vec![Action::PlayMacro {
                    register: ch,
                    count,
                }]
            }
            CharArgument::Replace => {
                let actions = match self.operator {
                    Some(_) => Vec::new(),
                    None => vec![Action::ReplaceChar {
                        ch,
                        count: self.total_count(),
                    }],
                };
                self.reset();
                actions
            }
        }
    }

    /// A key typed into the search prompt. Enter searches (and finishes a pending operator,
    /// as in `d/foo<CR>`); Esc cancels; Backspace on an empty pattern leaves.
    fn search_key(&mut self, mode: Mode, key: Key) -> Vec<Action> {
        let Some((forward, pattern)) = &mut self.search_input else {
            return Vec::new();
        };
        match key.code {
            KeyCode::Enter => {
                self.search_history.add(pattern);
                let reversed = !*forward;
                let set = Action::SetSearch {
                    pattern: std::mem::take(pattern),
                };
                self.search_input = None;
                let mut actions = vec![set];
                actions
                    .extend(self.resolve(mode, Binding::Motion(Motion::SearchNext { reversed })));
                return actions;
            }
            KeyCode::Up | KeyCode::Down => {
                let back = key.code == KeyCode::Up;
                if let Some(earlier) = self.search_history.step(pattern, back, true) {
                    *pattern = earlier;
                }
                return Vec::new();
            }
            KeyCode::Char('p' | 'n') if key == Key::ctrl('p') || key == Key::ctrl('n') => {
                let back = key == Key::ctrl('p');
                if let Some(earlier) = self.search_history.step(pattern, back, false) {
                    *pattern = earlier;
                }
                return Vec::new();
            }
            _ => self.search_history.stop_browsing(),
        }
        let Some((_, pattern)) = &mut self.search_input else {
            return Vec::new();
        };
        match key.code {
            KeyCode::Esc => self.reset(),
            KeyCode::Char('c') if key == Key::ctrl('c') => self.reset(),
            KeyCode::Backspace => {
                if pattern.pop().is_none() {
                    self.reset();
                }
            }
            KeyCode::Char('w') if key == Key::ctrl('w') => {
                let kept = pattern.trim_end().len();
                let word_start = pattern[..kept].rfind(' ').map_or(0, |space| space + 1);
                pattern.truncate(word_start);
            }
            KeyCode::Char('u') if key == Key::ctrl('u') => pattern.clear(),
            _ => pattern.extend(key.typed_char()),
        }
        Vec::new()
    }

    /// Whether `key` would be read as (part of) a count rather than a command.
    pub fn is_count_key(&self, mode: Mode, key: Key) -> bool {
        mode.takes_count()
            && self.sequence.is_empty()
            && self.awaiting_char.is_none()
            && self.search_input.is_none()
            && count_digit(key, self.current_count().is_some()).is_some()
    }

    fn current_count(&self) -> Option<usize> {
        if self.operator.is_some() {
            self.motion_count
        } else {
            self.count
        }
    }

    fn current_count_mut(&mut self) -> &mut Option<usize> {
        if self.operator.is_some() {
            &mut self.motion_count
        } else {
            &mut self.count
        }
    }

    /// `2d3w` deletes six words.
    fn total_count(&self) -> Option<usize> {
        match (self.count, self.motion_count) {
            (None, None) => None,
            (before, after) => Some(before.unwrap_or(1).saturating_mul(after.unwrap_or(1))),
        }
    }

    /// Drops a half-typed command (a click ends one, as in vim).
    pub fn cancel(&mut self) {
        self.reset();
    }

    fn reset(&mut self) {
        self.typed.clear();
        self.register = None;
        self.count = None;
        self.operator = None;
        self.motion_count = None;
        self.sequence.clear();
        self.awaiting_char = None;
        self.search_input = None;
    }
}

/// `0` only continues a count; on its own it is the line-start motion.
fn count_digit(key: Key, has_count: bool) -> Option<usize> {
    let KeyCode::Char(c) = key.code else {
        return None;
    };
    let digit = c.to_digit(10)? as usize;
    (key.typed_char().is_some() && (digit != 0 || has_count)).then_some(digit)
}

/// Unbound keys type themselves in Insert and Command mode and are dropped elsewhere, like in vim.
fn typed_text(mode: Mode, keys: &[Key]) -> Vec<Action> {
    if !mode.types_text() {
        return Vec::new();
    }
    keys.iter()
        .filter_map(|key| key.typed_char())
        .map(Action::InsertChar)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{keys, type_keys};
    use crate::vim::{FindKind, default_keymap};

    fn feed_all(mode: Mode, notation: &str) -> Vec<Action> {
        let mut dispatcher = Dispatcher::new(default_keymap());
        keys(notation)
            .into_iter()
            .flat_map(|key| dispatcher.feed(mode, key))
            .collect()
    }

    fn moved(motion: Motion, count: Option<usize>) -> Action {
        Action::Move { motion, count }
    }

    #[test]
    fn up_in_the_search_prompt_brings_back_earlier_patterns() {
        let after = |keys: &str| type_keys("|x a b a b", &format!("/b<CR>/a<CR>{keys}")).0;
        assert_eq!(after("/<Up><CR>"), "x |a b a b");
        assert_eq!(after("/<Up><Up><CR>"), "x a b a |b");
        // only patterns starting with what was typed
        assert_eq!(after("/b<Up><CR>"), "x a b a |b");
        assert_eq!(after("/<Up><Up><Down><CR>"), "x |a b a b");
        assert_eq!(after("/<C-p><C-p><CR>"), "x a b a |b");
    }

    #[test]
    fn a_pending_sequence_produces_nothing_until_complete() {
        let mut dispatcher = Dispatcher::new(default_keymap());
        assert!(dispatcher.feed(Mode::Normal, Key::char('g')).is_empty());
        assert_eq!(dispatcher.pending(), [Key::char('g')]);
        assert_eq!(
            dispatcher.feed(Mode::Normal, Key::char('g')),
            [moved(Motion::FirstLine, None)]
        );
        assert!(dispatcher.pending().is_empty());
    }

    #[test]
    fn counts_are_passed_to_the_motion() {
        assert_eq!(feed_all(Mode::Normal, "3j"), [moved(Motion::Down, Some(3))]);
        assert_eq!(
            feed_all(Mode::Normal, "10j"),
            [moved(Motion::Down, Some(10))]
        );
        assert_eq!(
            feed_all(Mode::Normal, "0"),
            [moved(Motion::LineStart, None)]
        );
        assert_eq!(
            feed_all(Mode::Normal, "2jj"),
            [moved(Motion::Down, Some(2)), moved(Motion::Down, None)]
        );
    }

    #[test]
    fn digits_type_in_insert_mode() {
        assert_eq!(feed_all(Mode::Insert, "1"), [Action::InsertChar('1')]);
    }

    #[test]
    fn find_waits_for_its_char() {
        let find = |ch| {
            Motion::Find(Find {
                kind: FindKind {
                    forward: true,
                    till: false,
                },
                ch,
            })
        };
        assert_eq!(feed_all(Mode::Normal, "fx"), [moved(find('x'), None)]);
        assert_eq!(feed_all(Mode::Normal, "2fj"), [moved(find('j'), Some(2))]);
        assert!(feed_all(Mode::Normal, "f<Esc>").is_empty());
        assert_eq!(
            feed_all(Mode::Normal, "f<Esc>j"),
            [moved(Motion::Down, None)]
        );
    }

    #[test]
    fn pending_shows_count_and_keys() {
        let mut dispatcher = Dispatcher::new(default_keymap());
        for key in keys("2g") {
            dispatcher.feed(Mode::Normal, key);
        }
        assert_eq!(dispatcher.pending(), keys("2g"));
    }

    #[test]
    fn unbound_keys_type_in_insert_mode_only() {
        assert_eq!(
            feed_all(Mode::Insert, "hi"),
            [Action::InsertChar('h'), Action::InsertChar('i')]
        );
        assert!(feed_all(Mode::Normal, "zq").is_empty());
    }

    #[test]
    fn a_broken_sequence_is_dropped_in_normal_mode() {
        assert_eq!(feed_all(Mode::Normal, "gzj"), [moved(Motion::Down, None)]);
    }

    fn operate(motion: Motion, count: Option<usize>, register: Option<char>) -> Action {
        Action::Operate {
            operator: Operator::Delete,
            motion,
            count,
            register,
        }
    }

    #[test]
    fn an_operator_waits_for_its_motion() {
        let word = Motion::NextWordStart(crate::vim::WordKind::Word);
        assert_eq!(feed_all(Mode::Normal, "dw"), [operate(word, None, None)]);
        assert_eq!(
            feed_all(Mode::Normal, "2d3w"),
            [operate(word, Some(6), None)]
        );
        assert_eq!(
            feed_all(Mode::Normal, "d3w"),
            [operate(word, Some(3), None)]
        );
        assert_eq!(
            feed_all(Mode::Normal, "\"a2dw"),
            [operate(word, Some(2), Some('a'))]
        );
    }

    #[test]
    fn doubling_the_operator_takes_whole_lines() {
        assert_eq!(
            feed_all(Mode::Normal, "3dd"),
            [Action::OperateLines {
                operator: Operator::Delete,
                count: Some(3),
                register: None,
            }]
        );
    }

    #[test]
    fn a_wrong_key_cancels_a_pending_operator() {
        assert!(feed_all(Mode::Normal, "dy").is_empty());
        assert!(feed_all(Mode::Normal, "d<Esc>").is_empty());
        assert_eq!(feed_all(Mode::Normal, "dzj"), [moved(Motion::Down, None)]);
    }

    #[test]
    fn visual_operators_act_at_once() {
        assert_eq!(
            feed_all(Mode::Visual, "\"ay"),
            [Action::OperateSelection {
                operator: Operator::Yank,
                register: Some('a'),
                linewise: false,
            }]
        );
    }

    #[test]
    fn put_takes_count_and_register() {
        assert_eq!(
            feed_all(Mode::Normal, "\"b3P"),
            [Action::Put {
                before: true,
                count: Some(3),
                register: Some('b'),
                style: crate::action::PutStyle::Plain,
            }]
        );
    }
}
