//! One key press. Built from a terminal event, written back as vim notation the tests type
//! (`<C-r>`) and `:help` shows (`Ctrl+R`).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// The keys vim notation names (`<Esc>`) that aren't a char or a function key.
const NAMES: [(&str, KeyCode); 14] = [
    ("Esc", KeyCode::Esc),
    ("CR", KeyCode::Enter),
    ("BS", KeyCode::Backspace),
    ("Del", KeyCode::Delete),
    ("Tab", KeyCode::Tab),
    ("Left", KeyCode::Left),
    ("Right", KeyCode::Right),
    ("Up", KeyCode::Up),
    ("Down", KeyCode::Down),
    ("Home", KeyCode::Home),
    ("End", KeyCode::End),
    ("PageUp", KeyCode::PageUp),
    ("PageDown", KeyCode::PageDown),
    ("Insert", KeyCode::Insert),
];

/// One key press, normalized so bindings compare equal regardless of how the terminal sent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

impl Key {
    pub const fn plain(code: KeyCode) -> Self {
        Self {
            code,
            modifiers: KeyModifiers::NONE,
        }
    }

    pub const fn char(c: char) -> Self {
        Self::plain(KeyCode::Char(c))
    }

    pub const fn ctrl(c: char) -> Self {
        Self {
            code: KeyCode::Char(c),
            modifiers: KeyModifiers::CONTROL,
        }
    }

    pub const fn alt(c: char) -> Self {
        Self {
            code: KeyCode::Char(c),
            modifiers: KeyModifiers::ALT,
        }
    }

    /// The key as the help writes it: `g`, `Ctrl+R`, `<Space>`, `<CR>`, `<lt>`; held
    /// modifiers are spelled out (`Ctrl+`, `Alt+`) rather than vim's `<C-r>`.
    pub fn notation(self) -> String {
        let modifier = if self.modifiers.contains(KeyModifiers::CONTROL) {
            "Ctrl+"
        } else if self.modifiers.contains(KeyModifiers::ALT) {
            "Alt+"
        } else {
            ""
        };
        let name = match self.code {
            KeyCode::Char(' ') => "<Space>".to_string(),
            KeyCode::Char('<') => "<lt>".to_string(),
            KeyCode::Char(c) if modifier == "Ctrl+" && c.is_ascii_uppercase() => {
                format!("Shift+{c}")
            }
            KeyCode::Char(c) if !modifier.is_empty() => c.to_ascii_uppercase().to_string(),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Enter => "<CR>".to_string(),
            KeyCode::Backspace => "<BS>".to_string(),
            KeyCode::Delete => "<Del>".to_string(),
            KeyCode::F(number) => format!("<F{number}>"),
            other => format!("<{other:?}>"),
        };
        format!("{modifier}{name}")
    }

    /// `keys` as the help writes them, a space after a held-modifier key that more keys follow
    /// (`Ctrl+W v`), so the next key doesn't read as part of it.
    pub fn sequence_notation(keys: &[Key]) -> String {
        let mut written = String::new();
        for (index, key) in keys.iter().enumerate() {
            written.push_str(&key.notation());
            // a Ctrl or Alt key stands apart from its neighbours: `Ctrl+W v`, `g Ctrl+A`
            let next = keys.get(index + 1);
            if next.is_some_and(|next| !key.modifiers.is_empty() || !next.modifiers.is_empty()) {
                written.push(' ');
            }
        }
        written
    }

    /// The key in vim notation, as a macro keeps it in a register: `a`, `<Esc>`, `<C-r>`,
    /// `<M-j>`, `<lt>`; None for a key vim has no name for.
    pub fn vim_notation(self) -> Option<String> {
        let mut prefix = String::new();
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            prefix.push_str("C-");
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            prefix.push_str("M-");
        }
        let name = match self.code {
            KeyCode::Char('<') if prefix.is_empty() => "lt".to_string(),
            KeyCode::Char(c) if prefix.is_empty() => return Some(c.to_string()),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::F(number) => format!("F{number}"),
            code => NAMES
                .iter()
                .find(|(_, named)| *named == code)?
                .0
                .to_string(),
        };
        Some(format!("<{prefix}{name}>"))
    }

    /// The key a name in vim notation stands for (`Esc`, `lt`, `C-r`, `M-j`, `C-Up`, `F1`).
    pub fn named(name: &str) -> Option<Key> {
        if name == "lt" {
            return Some(Key::char('<'));
        }
        let (mut modifiers, mut rest) = (KeyModifiers::NONE, name);
        loop {
            if let Some(after) = rest.strip_prefix("C-") {
                modifiers |= KeyModifiers::CONTROL;
                rest = after;
            } else if let Some(after) = rest.strip_prefix("M-") {
                modifiers |= KeyModifiers::ALT;
                rest = after;
            } else {
                break;
            }
        }
        let mut chars = rest.chars();
        let code = match (chars.next(), chars.next()) {
            (Some(c), None) if !modifiers.is_empty() => KeyCode::Char(c),
            _ => match rest
                .strip_prefix('F')
                .and_then(|number| number.parse().ok())
            {
                Some(number) => KeyCode::F(number),
                None => NAMES.iter().find(|(named, _)| *named == rest)?.1,
            },
        };
        Some(Key { code, modifiers })
    }

    /// Keys written in vim notation (`dw<Esc>`); a `<` that starts no known name is itself.
    pub fn parse_notation(notation: &str) -> Vec<Key> {
        let mut keys = Vec::new();
        let mut rest = notation;
        while let Some(c) = rest.chars().next() {
            let named = rest
                .find('>')
                .filter(|_| c == '<')
                .and_then(|end| Some((Key::named(&rest[1..end])?, end + 1)));
            let (key, length) = named.unwrap_or((Key::char(c), c.len_utf8()));
            keys.push(key);
            rest = &rest[length..];
        }
        keys
    }

    /// The char this key types in Insert mode, if any.
    pub fn typed_char(self) -> Option<char> {
        match self.code {
            KeyCode::Char(c) if self.modifiers.is_empty() => Some(c),
            _ => None,
        }
    }
}

impl From<KeyEvent> for Key {
    fn from(event: KeyEvent) -> Self {
        let mut modifiers = event.modifiers;
        // the one key bound with Ctrl and Shift; for the others Ctrl+Shift is as Ctrl
        if modifiers == KeyModifiers::CONTROL | KeyModifiers::SHIFT
            && matches!(event.code, KeyCode::Char('p' | 'P'))
        {
            return Key::ctrl('P');
        }
        // Shift is already in the char itself ('G', '$'), so bindings never mention it
        if let KeyCode::Char(_) = event.code {
            modifiers.remove(KeyModifiers::SHIFT);
        }
        Self {
            code: event.code,
            modifiers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_chars_match_their_plain_binding() {
        let event = KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT);
        assert_eq!(Key::from(event), Key::char('G'));
    }

    #[test]
    fn ctrl_shift_p_is_a_key_of_its_own() {
        for c in ['p', 'P'] {
            let both = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
            let key = Key::from(KeyEvent::new(KeyCode::Char(c), both));
            assert_eq!(key, Key::ctrl('P'));
            assert_eq!(key.notation(), "Ctrl+Shift+P");
            assert_eq!(Key::parse_notation(&key.vim_notation().unwrap()), [key]);
        }
        let plain = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
        assert_eq!(Key::from(plain).notation(), "Ctrl+P");
        let other = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        let other = Key::from(KeyEvent::new(KeyCode::Char('w'), other));
        assert_eq!(other, Key::ctrl('w'));
    }

    #[test]
    fn ctrl_is_spelled_out_and_a_following_key_stands_apart() {
        assert_eq!(Key::ctrl('r').notation(), "Ctrl+R");
        assert_eq!(Key::char(' ').notation(), "<Space>");
        assert_eq!(Key::plain(KeyCode::Enter).notation(), "<CR>");
        let split = [Key::ctrl('w'), Key::char('v')];
        assert_eq!(Key::sequence_notation(&split), "Ctrl+W v");
        let leader = [Key::char(' '), Key::char('g'), Key::char('g')];
        assert_eq!(Key::sequence_notation(&leader), "<Space>gg");
        let progressive = [Key::char('g'), Key::ctrl('a')];
        assert_eq!(Key::sequence_notation(&progressive), "g Ctrl+A");
    }

    #[test]
    fn ctrl_chars_do_not_type_text() {
        assert_eq!(Key::char('a').typed_char(), Some('a'));
        assert_eq!(Key::ctrl('a').typed_char(), None);
        assert_eq!(Key::plain(KeyCode::Enter).typed_char(), None);
    }
}
