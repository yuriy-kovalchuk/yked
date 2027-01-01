//! The settings before a diagram: YAML between two `---` lines, and `%%{init: {...}}%%`.

use std::collections::HashMap;

use super::source::unquoted;

/// How deep settings can be in each other.
const MAX_DEPTH: usize = 20;

/// Settings by their path: `gitGraph.showBranches`.
#[derive(Debug, Default, PartialEq)]
pub struct Config {
    values: HashMap<String, String>,
}

impl Config {
    pub fn get(&self, path: &str) -> Option<&str> {
        self.values.get(path).map(String::as_str)
    }

    /// A setting that is on or off, and `default` when nothing says so.
    pub fn is(&self, path: &str, default: bool) -> bool {
        match self.get(path) {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }

    pub fn number(&self, path: &str) -> Option<f32> {
        let number: f32 = self.get(path)?.parse().ok()?;
        number.is_finite().then_some(number)
    }

    /// The settings whose path starts with `prefix`, by the rest of it.
    pub fn under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        let all = self.values.iter();
        all.filter_map(move |(path, value)| Some((path.strip_prefix(prefix)?, value.as_str())))
    }

    /// Keeps `value`, whichever way the settings were written: what is under `config` or `init`
    /// is no different from what is beside it.
    fn set(&mut self, path: &[&str], value: &str) {
        let value = unquoted(value.trim()).to_string();
        self.values.insert(joined(path), value);
    }

    /// Adds a line to a setting that is a list.
    fn add(&mut self, path: &[&str], item: &str) {
        let list = self.values.entry(joined(path)).or_default();
        *list += item.trim();
        list.push('\n');
    }

    /// Reads the part of YAML settings are written in: names, each deeper than what it is in.
    pub fn read_yaml(&mut self, text: &str) {
        let mut open: Vec<(usize, &str)> = Vec::new();
        for line in text.lines() {
            let line = without_comment(line);
            let text = line.trim_start();
            if let Some(item) = text.strip_prefix("- ") {
                // the items of a list are lines of one setting
                let depth = line.len() - text.len();
                open.retain(|&(other, _)| other <= depth);
                let path: Vec<&str> = open.iter().map(|&(_, name)| name).collect();
                self.add(&path, item);
                continue;
            }
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let depth = name.len() - name.trim_start().len();
            open.retain(|&(other, _)| other < depth);
            open.push((depth, unquoted(name.trim())));
            if !value.trim().is_empty() {
                let path: Vec<&str> = open.iter().map(|&(_, name)| name).collect();
                self.set(&path, value);
            }
        }
    }

    /// Reads what is between `%%{` and `}%%`, which is JSON with fewer quotes.
    pub fn read_directive(&mut self, text: &str) {
        let mut open: Vec<&str> = Vec::new();
        let (mut name, mut word) = (None, "");
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let mut length = c.len_utf8();
            match c {
                '"' | '\'' => {
                    let end = rest[1..].find(c).map_or(rest.len(), |end| end + 2);
                    word = &rest[..end];
                    length = end;
                }
                ':' => name = Some(unquoted(std::mem::take(&mut word))),
                // none that yked knows is that deep
                '{' if open.len() == MAX_DEPTH => return,
                '{' => open.push(name.take().unwrap_or_default()),
                ',' | '}' => {
                    self.keep(&open, &mut name, &mut word);
                    if c == '}' {
                        open.pop();
                    }
                }
                c if c.is_whitespace() => {}
                _ => {
                    let is_end = |c: char| c.is_whitespace() || ",:{}\"'".contains(c);
                    length = rest.find(is_end).unwrap_or(rest.len()).max(length);
                    word = &rest[..length];
                }
            }
            rest = &rest[length..];
        }
        self.keep(&open, &mut name, &mut word);
    }

    fn keep<'a>(&mut self, open: &[&'a str], name: &mut Option<&'a str>, word: &mut &'a str) {
        if let (Some(name), word) = (name.take(), std::mem::take(word))
            && !word.is_empty()
        {
            self.set(&[open, &[name]].concat(), word);
        }
    }
}

fn joined(path: &[&str]) -> String {
    let path = match path {
        ["config" | "init" | "initialize", rest @ ..] => rest,
        path => path,
    };
    path.join(".")
}

/// `line` up to a `#` that starts a comment: one after a space, outside quotes.
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    let mut before = ' ';
    for (at, c) in line.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None if c == '#' && before.is_whitespace() => return &line[..at],
            _ => {}
        }
        before = c;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_settings_are_found_by_their_path() {
        let mut config = Config::default();
        config.read_yaml(
            "# a comment\ntitle: 'A: b'\ndisplayMode: compact # here too\nconfig:\n  theme: base\n  \
             gitGraph:\n    showBranches: false\n    mainBranchName: \"trunk\"\n  pie:\n    donutHole: 0.2",
        );
        assert_eq!(config.get("title"), Some("A: b"));
        assert_eq!(config.get("displayMode"), Some("compact"));
        assert!(!config.is("gitGraph.showBranches", true));
        assert!(config.is("gitGraph.showCommitLabel", true));
        assert_eq!(config.get("gitGraph.mainBranchName"), Some("trunk"));
        assert_eq!(config.number("pie.donutHole"), Some(0.2));
        assert_eq!(config.number("theme"), None);
    }

    #[test]
    fn a_directive_is_read_as_the_same_settings() {
        let mut config = Config::default();
        config.read_directive(
            r#"init: { "theme": "base", 'gitGraph': {'showBranches': false, mainBranchName: "a b"}, "pie": {"textPosition": 0.5} }"#,
        );
        assert_eq!(config.get("theme"), Some("base"));
        assert!(!config.is("gitGraph.showBranches", true));
        assert_eq!(config.get("gitGraph.mainBranchName"), Some("a b"));
        assert_eq!(config.number("pie.textPosition"), Some(0.5));
        // half typed
        for text in ["init: {'a", "init: {a: ", "}}}", "é: {'é': é"] {
            Config::default().read_directive(text);
        }
    }
}
