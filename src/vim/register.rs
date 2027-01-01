//! Registers: where yanked and deleted text goes, and where `p` takes it from.

use std::collections::HashMap;
use std::io;

/// Text in a register, and whether it was taken as whole lines (then `p` puts it below) or
/// as a Visual block (then `p` puts its lines one under another, in a column).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    pub text: String,
    pub linewise: bool,
    pub block: bool,
}

/// The system clipboard, behind `"+` and `"*`.
pub trait Clipboard {
    fn get(&self) -> io::Result<String>;
    fn set(&mut self, text: &str) -> io::Result<()>;
}

/// Register names: none or `"` (unnamed), `0` (last yank), `a`-`z` (`A`-`Z` append),
/// `+`/`*` (system clipboard), `_` (discards).
///
/// The unnamed register is the system clipboard, as with LazyVim's `clipboard=unnamedplus`:
/// what is yanked or deleted lands there, and `p` pastes what other apps copied.
pub struct Registers {
    unnamed: Register,
    last_yank: Register,
    named: HashMap<char, Register>,
    clipboard: Box<dyn Clipboard>,
    /// Why the clipboard couldn't be reached, if it couldn't; the text was kept anyway.
    warning: Option<String>,
}

impl Registers {
    pub fn new(clipboard: Box<dyn Clipboard>) -> Self {
        Self {
            unnamed: Register::default(),
            last_yank: Register::default(),
            named: HashMap::new(),
            clipboard,
            warning: None,
        }
    }

    /// A clipboard problem from the last store or get, which didn't stop it.
    pub fn take_warning(&mut self) -> Option<String> {
        self.warning.take()
    }

    /// Checks a name before any text is changed, so a typo can't lose a delete.
    pub fn validate(name: Option<char>) -> Result<(), String> {
        match name {
            None | Some('"' | '0' | '+' | '*' | '_' | 'a'..='z' | 'A'..='Z') => Ok(()),
            Some(other) => Err(format!("E354: Invalid register name: '{other}'")),
        }
    }

    /// A recorded macro's keys into register `name`, leaving the unnamed register as it was,
    /// as vim does; `A`-`Z` add them to what `a`-`z` hold. Other names keep nothing.
    pub fn record(&mut self, name: char, keys: &str) {
        let content = Register {
            text: keys.to_string(),
            linewise: false,
            block: false,
        };
        match name {
            'a'..='z' => {
                self.named.insert(name, content);
            }
            'A'..='Z' => append(
                self.named.entry(name.to_ascii_lowercase()).or_default(),
                &content,
            ),
            _ => {}
        }
    }

    pub fn store(
        &mut self,
        name: Option<char>,
        content: Register,
        is_yank: bool,
    ) -> Result<(), String> {
        Self::validate(name)?;
        match name {
            Some('_') => return Ok(()),
            Some('+' | '*') => self.clipboard.set(&content.text).map_err(clipboard_error)?,
            Some(c @ 'a'..='z') => {
                self.named.insert(c, content.clone());
            }
            Some(c @ 'A'..='Z') => {
                let named = self.named.entry(c.to_ascii_lowercase()).or_default();
                append(named, &content);
            }
            None | Some(_) => {
                if is_yank {
                    self.last_yank = content.clone();
                }
                if let Err(error) = self.clipboard.set(&content.text) {
                    self.warning = Some(clipboard_error(error));
                }
            }
        }
        self.unnamed = content;
        Ok(())
    }

    pub fn get(&mut self, name: Option<char>) -> Result<Register, String> {
        Self::validate(name)?;
        Ok(match name {
            Some('0') => self.last_yank.clone(),
            Some('+' | '*') => {
                let text = self.clipboard.get().map_err(clipboard_error)?;
                let linewise = text.ends_with('\n');
                Register {
                    text,
                    linewise,
                    block: false,
                }
            }
            Some('_') => Register::default(),
            Some(c @ ('a'..='z' | 'A'..='Z')) => self
                .named
                .get(&c.to_ascii_lowercase())
                .cloned()
                .unwrap_or_default(),
            _ => self.unnamed_or_clipboard(),
        })
    }

    /// The clipboard's text; while it is still the last yank, that yank as stored, so whole
    /// lines still paste as lines (Neovim does the same).
    fn unnamed_or_clipboard(&mut self) -> Register {
        match self.clipboard.get() {
            Ok(text) if text == self.unnamed.text => self.unnamed.clone(),
            Ok(text) => {
                let linewise = text.ends_with('\n');
                Register {
                    text,
                    linewise,
                    block: false,
                }
            }
            Err(error) => {
                self.warning = Some(clipboard_error(error));
                self.unnamed.clone()
            }
        }
    }
}

/// Appending to a register: lines stay lines when either side is linewise, as in vim.
fn append(register: &mut Register, content: &Register) {
    if content.linewise && !register.text.is_empty() && !register.text.ends_with('\n') {
        register.text.push('\n');
    }
    register.text.push_str(&content.text);
    register.linewise |= content.linewise;
    if register.linewise && !register.text.ends_with('\n') {
        register.text.push('\n');
    }
}

fn clipboard_error(error: io::Error) -> String {
    format!("clipboard: {error}")
}

#[cfg(test)]
pub mod fake {
    use super::*;

    /// A clipboard that lives in memory, so tests never touch the real one.
    #[derive(Default)]
    pub struct FakeClipboard(pub String);

    /// A clipboard whose tool is missing.
    pub struct BrokenClipboard;

    impl Clipboard for BrokenClipboard {
        fn get(&self) -> io::Result<String> {
            Err(io::Error::other("no clipboard tool"))
        }

        fn set(&mut self, _: &str) -> io::Result<()> {
            Err(io::Error::other("no clipboard tool"))
        }
    }

    impl Clipboard for FakeClipboard {
        fn get(&self) -> io::Result<String> {
            Ok(self.0.clone())
        }

        fn set(&mut self, text: &str) -> io::Result<()> {
            self.0 = text.to_string();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{BrokenClipboard, FakeClipboard};
    use super::*;

    fn chars(text: &str) -> Register {
        Register {
            text: text.to_string(),
            linewise: false,
            block: false,
        }
    }

    fn registers() -> Registers {
        Registers::new(Box::new(FakeClipboard::default()))
    }

    #[test]
    fn unnamed_yanks_and_deletes_go_to_the_clipboard() {
        let mut registers = registers();
        registers.store(None, chars("yanked"), true).unwrap();
        assert_eq!(registers.get(Some('+')).unwrap(), chars("yanked"));
        registers.store(None, chars("deleted"), false).unwrap();
        assert_eq!(registers.get(Some('+')).unwrap(), chars("deleted"));
    }

    #[test]
    fn named_registers_leave_the_clipboard_alone() {
        let mut registers = registers();
        registers.store(None, chars("copied"), true).unwrap();
        registers.store(Some('a'), chars("x"), true).unwrap();
        assert_eq!(registers.get(Some('a')).unwrap(), chars("x"));
        assert_eq!(registers.get(None).unwrap(), chars("copied"));
    }

    #[test]
    fn paste_takes_what_other_apps_copied() {
        let mut registers = registers();
        registers.store(None, chars("ours"), true).unwrap();
        registers
            .store(Some('+'), chars("from a browser"), true)
            .unwrap();
        assert_eq!(registers.get(None).unwrap(), chars("from a browser"));
    }

    #[test]
    fn lines_stay_lines_while_the_clipboard_holds_them() {
        let mut registers = registers();
        let line = Register {
            text: "a".to_string(),
            linewise: true,
            block: false,
        };
        registers.store(None, line.clone(), true).unwrap();
        assert_eq!(registers.get(None).unwrap(), line);
    }

    #[test]
    fn a_missing_clipboard_warns_but_keeps_the_text() {
        let mut registers = Registers::new(Box::new(BrokenClipboard));
        assert!(registers.store(None, chars("kept"), false).is_ok());
        assert_eq!(
            registers.take_warning(),
            Some("clipboard: no clipboard tool".to_string())
        );
        assert_eq!(registers.get(None).unwrap(), chars("kept"));
        assert!(registers.take_warning().is_some());
        assert!(registers.store(Some('+'), chars("x"), true).is_err());
    }

    #[test]
    fn register_zero_keeps_the_last_yank_through_deletes() {
        let mut registers = registers();
        registers.store(None, chars("yanked"), true).unwrap();
        registers.store(None, chars("deleted"), false).unwrap();
        assert_eq!(registers.get(Some('0')).unwrap(), chars("yanked"));
        assert_eq!(registers.get(None).unwrap(), chars("deleted"));
    }

    #[test]
    fn uppercase_appends() {
        let mut registers = registers();
        registers.store(Some('a'), chars("one"), true).unwrap();
        registers.store(Some('A'), chars("two"), true).unwrap();
        assert_eq!(registers.get(Some('a')).unwrap(), chars("onetwo"));
    }

    #[test]
    fn black_hole_keeps_the_unnamed_register() {
        let mut registers = registers();
        registers.store(None, chars("kept"), true).unwrap();
        registers.store(Some('_'), chars("gone"), false).unwrap();
        assert_eq!(registers.get(None).unwrap(), chars("kept"));
    }

    #[test]
    fn clipboard_text_ending_in_a_newline_is_lines() {
        let mut registers = registers();
        registers.store(Some('+'), chars("a\n"), true).unwrap();
        assert!(registers.get(Some('+')).unwrap().linewise);
    }

    #[test]
    fn invalid_names_are_rejected() {
        assert_eq!(
            registers().get(Some('%')),
            Err("E354: Invalid register name: '%'".to_string())
        );
    }

    #[test]
    fn chars_appended_to_lines_are_a_line() {
        crate::testing::assert_normal(&[("|one\ntwo", "\"ayy\"Ayiw\"aP", "|one\none\none\ntwo")]);
    }
}
