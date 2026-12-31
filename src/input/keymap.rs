//! What a key sequence means in a mode: `Keymap` holds the `Binding`s, `lookup` resolves a
//! sequence to one (or says it is unfinished).

use std::collections::{HashMap, HashSet};

use super::Key;
use crate::action::{Action, PutStyle};
use crate::vim::{FindKind, LEADER, Mode, Motion, Operator, TextObject};

/// What a complete key sequence does. The dispatcher combines these with counts and registers.
#[derive(Debug, Clone, PartialEq)]
pub enum Binding {
    /// Moves the cursor, or after an operator, says what text it takes.
    Motion(Motion),
    /// Waits for a motion (`d`), or in Visual mode acts on the selection.
    Operator(Operator),
    /// An operator with its motion built in (`x` = `dl`, `D` = `d$`).
    OperatorMotion(Operator, Motion),
    /// In Visual mode: an operator over the selection's whole lines (`D`, `Y`).
    LineOperator(Operator),
    /// `p`/`P`, `gp`/`gP`, `]p`/`[p`.
    Put {
        before: bool,
        style: PutStyle,
    },
    /// After an operator, the text it takes; in Visual mode, selects it (`iw`, `a(`).
    TextObject {
        object: TextObject,
        around: bool,
    },
    /// `/` and `?`: waits for a pattern typed up to Enter, then moves to its next match.
    StartSearch {
        forward: bool,
    },
    /// An action done `count` times (`3u`).
    Repeat(Action),
    /// A command that uses the count itself (`3J` joins three lines).
    Counted(CountedCommand),
    /// Waits for one more key, which is the argument (`f{char}`, `"{register}`).
    AwaitChar(CharArgument),
    Actions(Vec<Action>),
}

/// Commands that take the next typed char as their argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharArgument {
    Find(FindKind),
    Register,
    /// `r{char}`.
    Replace,
    /// `m{mark}`.
    SetMark,
    /// `Ctrl+R {reg}` in INSERT mode.
    InsertRegister,
    /// `'{mark}` (`linewise`) / `` `{mark} ``.
    GoToMark {
        linewise: bool,
    },
    /// `q{reg}`: records the keys typed next into the register.
    RecordMacro,
    /// `@{reg}`: plays the keys kept in the register (`@@`: the register played last).
    PlayMacro,
}

/// Commands whose count means something other than "do it again".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountedCommand {
    /// `J`, and `gJ` (`spaces` false).
    Join {
        spaces: bool,
    },
    /// `Ctrl+A` / `Ctrl+X` (`subtract`), and `g Ctrl+A` / `g Ctrl+X` (`progressive`).
    AddToNumber {
        subtract: bool,
        progressive: bool,
    },
    ToggleCase,
    /// `.`: a count replaces the repeated change's own.
    RepeatChange,
    Scroll(crate::action::Scroll),
}

/// What a sequence of keys means in one mode.
#[derive(Debug, PartialEq)]
pub enum Lookup<'a> {
    Matched(&'a Binding),
    /// The keys start a longer binding, so wait for more.
    Pending,
    Unbound,
}

/// Key sequences bound to what they do, separately for each mode.
#[derive(Debug, Default)]
pub struct Keymap {
    layers: HashMap<Mode, Layer>,
}

#[derive(Debug, Default)]
struct Layer {
    bindings: HashMap<Vec<Key>, Binding>,
    prefixes: HashSet<Vec<Key>>,
}

impl Keymap {
    pub fn bind(&mut self, mode: Mode, keys: &[Key], binding: Binding) {
        let layer = self.layers.entry(mode).or_default();
        for end in 1..keys.len() {
            layer.prefixes.insert(keys[..end].to_vec());
        }
        layer.bindings.insert(keys.to_vec(), binding);
    }

    /// Binds what `from` binds under `first` in `to` too.
    pub fn share(&mut self, first: Key, from: Mode, to: Mode) {
        let shared: Vec<(Vec<Key>, Binding)> = self
            .layers
            .get(&from)
            .into_iter()
            .flat_map(|layer| &layer.bindings)
            .filter(|(keys, _)| keys[0] == first)
            .map(|(keys, binding)| (keys.clone(), binding.clone()))
            .collect();
        for (keys, binding) in shared {
            self.bind(to, &keys, binding);
        }
    }

    /// Every bound key sequence, with its mode (for checking that the help covers them all).
    #[cfg(test)]
    pub fn sequences(&self) -> Vec<(Mode, Vec<Key>)> {
        self.layers
            .iter()
            .flat_map(|(&mode, layer)| layer.bindings.keys().map(move |keys| (mode, keys.clone())))
            .collect()
    }

    /// The keys that do `action` in `mode`, the leader's first, then the shortest.
    pub fn keys_for(&self, mode: Mode, action: &Action) -> Option<&[Key]> {
        let bindings = &self.layers.get(&mode)?.bindings;
        let does = |binding: &Binding| match binding {
            Binding::Actions(actions) => actions.as_slice() == std::slice::from_ref(action),
            Binding::Repeat(repeated) => repeated == action,
            _ => false,
        };
        bindings
            .iter()
            .filter(|(_, binding)| does(binding))
            .map(|(keys, _)| keys.as_slice())
            .min_by_key(|keys| {
                let is_leader = keys[0] == Key::char(LEADER);
                (!is_leader, keys.len(), Key::sequence_notation(keys))
            })
    }

    /// The keys that can follow `prefix` in `mode`, each with whether it starts a longer
    /// sequence (a group) rather than finishing one; in no set order.
    pub fn next_keys(&self, mode: Mode, prefix: &[Key]) -> Vec<(Key, bool)> {
        let Some(layer) = self.layers.get(&mode) else {
            return Vec::new();
        };
        let next: HashSet<Key> = layer
            .bindings
            .keys()
            .filter(|keys| keys.len() > prefix.len() && keys.starts_with(prefix))
            .map(|keys| keys[prefix.len()])
            .collect();
        next.into_iter()
            .map(|key| {
                let longer = [prefix, &[key]].concat();
                (key, layer.prefixes.contains(&longer))
            })
            .collect()
    }

    /// A sequence that is both bound and a prefix waits, so the longer binding stays reachable.
    pub fn lookup(&self, mode: Mode, keys: &[Key]) -> Lookup<'_> {
        let Some(layer) = self.layers.get(&mode) else {
            return Lookup::Unbound;
        };
        if layer.prefixes.contains(keys) {
            return Lookup::Pending;
        }
        match layer.bindings.get(keys) {
            Some(binding) => Lookup::Matched(binding),
            None => Lookup::Unbound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Vec<Key> {
        text.chars().map(Key::char).collect()
    }

    #[test]
    fn sequences_wait_until_complete() {
        let mut keymap = Keymap::default();
        let first_line = Binding::Motion(Motion::FirstLine);
        keymap.bind(Mode::Normal, &keys("gg"), first_line.clone());

        assert_eq!(keymap.lookup(Mode::Normal, &keys("g")), Lookup::Pending);
        assert_eq!(
            keymap.lookup(Mode::Normal, &keys("gg")),
            Lookup::Matched(&first_line)
        );
        assert_eq!(keymap.lookup(Mode::Normal, &keys("gx")), Lookup::Unbound);
    }

    #[test]
    fn bindings_belong_to_one_mode() {
        let mut keymap = Keymap::default();
        keymap.bind(
            Mode::Normal,
            &keys("x"),
            Binding::Actions(vec![Action::DeleteForward]),
        );
        assert_eq!(keymap.lookup(Mode::Insert, &keys("x")), Lookup::Unbound);
    }

    #[test]
    fn next_keys_tell_groups_from_finished_sequences() {
        let mut keymap = Keymap::default();
        let action = || Binding::Actions(vec![Action::DeleteForward]);
        for sequence in [" gg", " gb", " ghr", " e"] {
            keymap.bind(Mode::Normal, &keys(sequence), action());
        }
        let mut next = keymap.next_keys(Mode::Normal, &keys(" "));
        next.sort_by_key(|(key, _)| key.notation());
        assert_eq!(next, [(Key::char('e'), false), (Key::char('g'), true)]);
        let mut next = keymap.next_keys(Mode::Normal, &keys(" g"));
        next.sort_by_key(|(key, _)| key.notation());
        assert_eq!(
            next,
            [
                (Key::char('b'), false),
                (Key::char('g'), false),
                (Key::char('h'), true)
            ]
        );
        assert!(keymap.next_keys(Mode::Insert, &keys(" ")).is_empty());
    }
}
