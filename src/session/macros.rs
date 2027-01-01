//! Macros (`q`, `@`) and repeating the last change (`.`).

use ratatui::crossterm::event::KeyCode;

use super::Session;
use crate::action::Action;
use crate::input::Key;

/// The keys of a change, without its counts, and the count they came to (`2d3w` → `dw`, 6).
/// A terminal paste has no keys: `pasted` holds its text, and `.` replays that instead.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Change {
    pub(super) keys: Vec<Key>,
    pub(super) count: Option<usize>,
    pub(super) pasted: Option<String>,
}

/// Macros being recorded and played.
#[derive(Debug, Default)]
pub(super) struct Macros {
    /// The keys typed since `q{reg}` began recording.
    pub(super) keys: Vec<Key>,
    /// The keys macros being played still have to type, as vim's typeahead: a macro played
    /// from a macro puts its keys first, and a failed motion drops them all.
    /// The one being typed is the last.
    playing: Vec<Playing>,
    /// Whether `playing` is being typed.
    is_playing: bool,
    /// The register `@@` plays again.
    last: Option<char>,
}

/// A macro being played.
#[derive(Debug)]
struct Playing {
    keys: Vec<Key>,
    /// The next key to type, and how many more times they are all typed after this one.
    at: usize,
    left: usize,
}

impl Playing {
    fn next(&mut self) -> Option<Key> {
        if self.at == self.keys.len() && self.left > 0 {
            (self.at, self.left) = (0, self.left - 1);
        }
        let key = self.keys.get(self.at).copied();
        self.at += 1;
        key
    }

    fn is_done(&self) -> bool {
        self.at >= self.keys.len() && self.left == 0
    }
}

impl Macros {
    /// The next key to type. A macro is gone with its last key, so one that plays itself at its
    /// end does not wait for what it starts.
    fn next_key(&mut self) -> Option<Key> {
        let playing = self.playing.last_mut()?;
        let key = playing.next();
        if playing.is_done() {
            self.playing.pop();
        }
        key
    }

    /// How many keys wait for the macros they started.
    fn waiting(&self) -> usize {
        self.playing.iter().map(|it| it.keys.len()).sum()
    }
}

/// What `.` repeats: the keys being typed, until they come to a change.
#[derive(Debug)]
pub(super) struct Repeat {
    /// Keys since the editor was last idle in Normal mode, each marked if it was a count digit.
    keys: Vec<(Key, bool)>,
    /// The buffer's revision when the first of them was typed, to tell whether they changed text.
    revision: usize,
    /// False once they hold something `.` must not repeat (undo, `.` itself).
    pub(super) is_allowed: bool,
    change: Change,
}

impl Default for Repeat {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            revision: 0,
            is_allowed: true,
            change: Change::default(),
        }
    }
}

impl Repeat {
    /// Starts over at text `revision`: the editor is idle.
    pub(super) fn restart(&mut self, revision: usize) {
        self.keys.clear();
        self.revision = revision;
        self.is_allowed = true;
    }

    /// Pasted text is a change without keys, which left the text at `revision`; keys typed
    /// around the paste must not record a change over it.
    pub(super) fn set_pasted(&mut self, text: String, revision: usize) {
        self.change = Change {
            pasted: Some(text),
            ..Change::default()
        };
        self.keys.clear();
        self.revision = revision;
    }

    pub(super) fn note_key(&mut self, key: Key, is_count: bool) {
        self.keys.push((key, is_count));
    }

    /// The editor is idle again with its text at `revision`: keys that changed it are what `.`
    /// repeats from now on.
    pub(super) fn finish(&mut self, revision: usize) {
        if revision != self.revision && self.is_allowed {
            self.change = split_counts(&self.keys);
        }
    }
}

impl Session {
    /// `q{reg}`: the keys typed from now on go into the register at the next `q`.
    pub(super) fn record_macro(&mut self, register: char) {
        if !register.is_ascii_alphabetic() {
            let message = format!("E354: Invalid register name: '{register}'");
            self.editor.show_message(message);
            return;
        }
        self.macros.keys.clear();
        self.editor.set_recording_macro(Some(register), "");
    }

    /// `@{reg}`: the register's keys, `count` times, go before any keys a macro still has
    /// to type; then they are typed, stopping at the first motion or search that fails.
    pub(super) fn play_macro(&mut self, register: char, count: Option<usize>) {
        /// A macro that keeps playing itself without failing stops after this many keys.
        const MAX_KEYS: usize = 1_000_000;
        /// So many macros can wait for the one they started.
        const MAX_DEPTH: usize = 1000;
        let register = match (register, self.macros.last) {
            ('@', Some(last)) => last,
            ('@', None) => {
                let message = "E748: No previously used register".to_string();
                self.editor.show_message(message);
                return;
            }
            _ => register,
        };
        let text = match self.editor.macro_keys(register) {
            Ok(text) => text,
            Err(message) => {
                self.editor.show_message(message);
                return;
            }
        };
        self.macros.last = Some(register);
        // a line break in the register (a yanked line) is Enter, as in vim
        let keys: Vec<Key> = Key::parse_notation(&text)
            .into_iter()
            .map(|key| match key {
                key if key == Key::char('\n') => Key::plain(KeyCode::Enter),
                key => key,
            })
            .collect();
        let left = count.unwrap_or(1).saturating_sub(1);
        if !keys.is_empty() {
            self.macros.playing.push(Playing { keys, at: 0, left });
        }
        if self.macros.playing.len() > MAX_DEPTH || self.macros.waiting() > MAX_KEYS {
            self.macros.playing.clear();
            let message = "The macro stopped: it keeps starting itself".to_string();
            self.editor.show_message(message);
        }
        if self.macros.is_playing {
            return;
        }
        self.macros.is_playing = true;
        self.editor.take_failure();
        let mut typed = 0;
        while let Some(key) = self.macros.next_key() {
            self.type_key(key);
            typed += 1;
            if self.editor.take_failure() {
                self.macros.playing.clear();
            } else if typed == MAX_KEYS {
                self.macros.playing.clear();
                let message = "The macro stopped after a million keys".to_string();
                self.editor.show_message(message);
            }
        }
        self.macros.is_playing = false;
    }

    /// Replays the last change; a count given to `.` replaces the change's own.
    pub(super) fn repeat_change(&mut self, count: Option<usize>) {
        if let Some(pasted) = &self.repeat.change.pasted {
            self.editor.apply(&Action::Paste(pasted.clone()));
            return;
        }
        let count = count.or(self.repeat.change.count);
        let digits = count.map(|count| count.to_string()).unwrap_or_default();
        let keys: Vec<Key> = digits
            .chars()
            .map(Key::char)
            .chain(self.repeat.change.keys.clone())
            .collect();
        for key in keys {
            for action in self.dispatcher.feed(self.editor.mode(), key) {
                self.editor.apply(&action);
            }
        }
    }
}

/// Separates count digits from the other keys; separate counts multiply, as they do in vim.
pub(super) fn split_counts(recording: &[(Key, bool)]) -> Change {
    let mut change = Change::default();
    let mut number: Option<usize> = None;
    for &(key, is_count) in recording {
        if is_count {
            let KeyCode::Char(c) = key.code else { continue };
            let digit = c.to_digit(10).unwrap_or(0) as usize;
            number = Some(number.unwrap_or(0).saturating_mul(10).saturating_add(digit));
            continue;
        }
        if let Some(number) = number.take() {
            change.count = Some(change.count.unwrap_or(1).saturating_mul(number));
        }
        change.keys.push(key);
    }
    change
}
