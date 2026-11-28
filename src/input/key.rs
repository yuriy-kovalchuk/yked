use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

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
            if !key.modifiers.is_empty() && index + 1 < keys.len() {
                written.push(' ');
            }
        }
        written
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
    fn ctrl_is_spelled_out_and_a_following_key_stands_apart() {
        assert_eq!(Key::ctrl('r').notation(), "Ctrl+R");
        assert_eq!(Key::char(' ').notation(), "<Space>");
        assert_eq!(Key::plain(KeyCode::Enter).notation(), "<CR>");
        let split = [Key::ctrl('w'), Key::char('v')];
        assert_eq!(Key::sequence_notation(&split), "Ctrl+W v");
        let leader = [Key::char(' '), Key::char('g'), Key::char('g')];
        assert_eq!(Key::sequence_notation(&leader), "<Space>gg");
    }

    #[test]
    fn ctrl_chars_do_not_type_text() {
        assert_eq!(Key::char('a').typed_char(), Some('a'));
        assert_eq!(Key::ctrl('a').typed_char(), None);
        assert_eq!(Key::plain(KeyCode::Enter).typed_char(), None);
    }
}
