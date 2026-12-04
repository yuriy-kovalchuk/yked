//! `:` commands. Adding one: an `ExCommand` variant, its spelling in `parse`, its arm in the editor.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExCommand {
    Write,
    /// `:wa`: every changed file.
    WriteAll,
    /// `:q` closes the window while there are others, else quits; `force` (`:q!`) quits
    /// even with unsaved changes.
    Quit {
        force: bool,
    },
    /// `:qa`: quits whatever windows there are.
    QuitAll {
        force: bool,
    },
    WriteQuit,
    /// `:x` writes only when there are changes, then quits.
    Exit,
    /// `:wqa`/`:xa`: writes every changed file, then quits.
    WriteAllQuit,
    /// `:bd`: closes the current tab; `force` (`:bd!`) discards its unsaved changes.
    CloseTab {
        force: bool,
    },
    NextTab,
    PreviousTab,
    /// `:noh`: search highlighting off until the next search.
    NoHighlight,
    /// `:sp` / `:vs`: splits the window below or beside, on `path` if given.
    Split {
        path: Option<PathBuf>,
        vertical: bool,
    },
    /// `:close`: closes the window.
    Close,
    /// `:only`: closes every other window.
    Only,
    /// `:help`: the popup listing every key and command (the session opens it).
    Help,
    /// `:e path` opens a file; with no path it reloads the current one. `force` (`:e!`)
    /// discards unsaved changes.
    Edit {
        path: Option<PathBuf>,
        force: bool,
    },
    /// `:suspend` / `:stop`: hands the terminal back to the shell until `fg`.
    Suspend,
    /// `:42`, `:$`, `:.+3`: a range alone goes to its last line.
    GoToLine(LineAddress),
    /// `:s/old/new/g`, `:%s/...`, `:'<,'>s/...`.
    Substitute(Substitute),
}

/// A line of a range as typed, worked out against the buffer when the command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineAddress {
    pub base: Address,
    /// `+3` / `-2` after the base.
    pub offset: isize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// `.`, or nothing before an offset.
    Current,
    /// `$`.
    Last,
    /// A line number, counted from 1 as typed.
    Number(usize),
    /// `'<` / `'>`: the first and last line of the last Visual selection.
    SelectionStart,
    SelectionEnd,
}

/// The lines a command acts on, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: LineAddress,
    pub end: LineAddress,
}

impl LineAddress {
    const CURRENT: Self = Self {
        base: Address::Current,
        offset: 0,
    };
}

impl LineRange {
    /// The cursor's line, where a command acts when no range is given.
    pub const CURRENT: Self = Self {
        start: LineAddress::CURRENT,
        end: LineAddress::CURRENT,
    };
}

/// `:s`: what `pattern` (vim's syntax) matches becomes `replacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Substitute {
    pub range: Option<LineRange>,
    /// Empty: the last search's pattern.
    pub pattern: String,
    /// `&` is the match, `\1` ... `\9` its groups, `\r` / `\n` a line break.
    pub replacement: String,
    /// `g`: every match on a line, not just the first.
    pub all: bool,
    /// `i` / `I`: ignore case or not, whatever the pattern's letters say.
    pub ignore_case: Option<bool>,
    /// `e`: no error when nothing matches.
    pub quiet: bool,
}

/// The commands by their usual names, for checking that `:help` lists them all (RULES.md).
/// Keep it in step with `parse`.
#[cfg(test)]
pub const NAMES: [&str; 27] = [
    "w",
    "wa",
    "q",
    "qa",
    "q!",
    "qa!",
    "wq",
    "x",
    "wqa",
    "xa",
    "e",
    "e!",
    "bd",
    "bd!",
    "bn",
    "bp",
    "noh",
    "help",
    "h",
    "sp",
    "vs",
    "close",
    "only",
    "sus",
    "st",
    "s/{old}/{new}/g",
    "42",
];

const SELECTION_START: &str = "'<";
const SELECTION_END: &str = "'>";

pub fn parse(input: &str) -> Result<ExCommand, String> {
    let input = input.trim();
    let (range, rest) = parse_range(input)?;
    let rest = rest.trim_start();
    if let Some(substitute) = parse_substitute(rest, range) {
        return substitute.map(ExCommand::Substitute);
    }
    match range {
        Some(range) if rest.is_empty() => return Ok(ExCommand::GoToLine(range.end)),
        Some(_) => return Err("E481: No range allowed".to_string()),
        None => {}
    }
    let (name, argument) = input
        .split_once(char::is_whitespace)
        .map_or((input, ""), |(name, argument)| (name, argument.trim()));
    let command = match name {
        "e" | "edit" => {
            return Ok(ExCommand::Edit {
                path: file_path(argument),
                force: false,
            });
        }
        "e!" | "edit!" => {
            return Ok(ExCommand::Edit {
                path: file_path(argument),
                force: true,
            });
        }
        "sp" | "split" | "vs" | "vsplit" => {
            return Ok(ExCommand::Split {
                path: file_path(argument),
                vertical: name.starts_with('v'),
            });
        }
        "w" | "write" => ExCommand::Write,
        "q" | "quit" => ExCommand::Quit { force: false },
        "q!" | "quit!" => ExCommand::Quit { force: true },
        "qa" | "qall" => ExCommand::QuitAll { force: false },
        "qa!" | "qall!" => ExCommand::QuitAll { force: true },
        "clo" | "close" => ExCommand::Close,
        "on" | "only" => ExCommand::Only,
        "wq" => ExCommand::WriteQuit,
        "x" | "xit" | "exit" => ExCommand::Exit,
        "wa" | "wall" => ExCommand::WriteAll,
        "wqa" | "wqall" | "xa" | "xall" => ExCommand::WriteAllQuit,
        "bd" | "bdelete" => ExCommand::CloseTab { force: false },
        "bd!" | "bdelete!" => ExCommand::CloseTab { force: true },
        "bn" | "bnext" => ExCommand::NextTab,
        "noh" | "nohl" | "nohlsearch" => ExCommand::NoHighlight,
        "h" | "help" => ExCommand::Help,
        // the ! form also writes nothing first: yked has no 'autowrite'
        "sus" | "suspend" | "sus!" | "suspend!" | "st" | "stop" | "st!" | "stop!" => {
            ExCommand::Suspend
        }
        "bp" | "bprevious" | "bN" | "bNext" => ExCommand::PreviousTab,
        _ => return Err(format!("E492: Not an editor command: {input}")),
    };
    if !argument.is_empty() {
        return Err(format!("E488: Trailing characters: {argument}"));
    }
    Ok(command)
}

/// `%`, `3`, `3,7`, `.,$`, `'<,'>`, `.+1,$-2` at the start of `input`; the rest after it.
fn parse_range(input: &str) -> Result<(Option<LineRange>, &str), String> {
    if let Some(rest) = input.strip_prefix('%') {
        let whole = LineRange {
            start: LineAddress {
                base: Address::Number(1),
                offset: 0,
            },
            end: LineAddress {
                base: Address::Last,
                offset: 0,
            },
        };
        return Ok((Some(whole), rest));
    }
    let Some((start, rest)) = parse_address(input)? else {
        return Ok((None, input));
    };
    let Some(rest) = rest.strip_prefix([',', ';']) else {
        return Ok((Some(LineRange { start, end: start }), rest));
    };
    let (end, rest) = parse_address(rest)?.unwrap_or((LineAddress::CURRENT, rest));
    Ok((Some(LineRange { start, end }), rest))
}

/// One address with its offsets (`$-1`, `+2`, `'<`), or none when `input` starts with none.
fn parse_address(input: &str) -> Result<Option<(LineAddress, &str)>, String> {
    let digits = input.len() - input.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (base, mut rest) = if let Some(rest) = input.strip_prefix('.') {
        (Some(Address::Current), rest)
    } else if let Some(rest) = input.strip_prefix('$') {
        (Some(Address::Last), rest)
    } else if let Some(rest) = input.strip_prefix(SELECTION_START) {
        (Some(Address::SelectionStart), rest)
    } else if let Some(rest) = input.strip_prefix(SELECTION_END) {
        (Some(Address::SelectionEnd), rest)
    } else if input.starts_with('\'') {
        return Err("Marks are not in yked yet: only '< and '> work in a range".to_string());
    } else if digits > 0 {
        let number = input[..digits]
            .parse()
            .map_err(|_| "E16: Invalid range".to_string())?;
        (Some(Address::Number(number)), &input[digits..])
    } else {
        (None, input)
    };
    let mut offset: isize = 0;
    while let Some(sign) = rest.chars().next().filter(|c| matches!(c, '+' | '-')) {
        rest = &rest[1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let step: isize = if digits == 0 {
            1
        } else {
            rest[..digits]
                .parse()
                .map_err(|_| "E16: Invalid range".to_string())?
        };
        rest = &rest[digits..];
        offset += if sign == '+' { step } else { -step };
    }
    if base.is_none() && offset == 0 && rest.len() == input.len() {
        return Ok(None);
    }
    let base = base.unwrap_or(Address::Current);
    Ok(Some((LineAddress { base, offset }, rest)))
}

/// `s/old/new/flags` (any delimiter that isn't a letter, digit or space); `None` when `rest`
/// is another command (`sp`, `sus`).
fn parse_substitute(rest: &str, range: Option<LineRange>) -> Option<Result<Substitute, String>> {
    let after = rest
        .strip_prefix("substitute")
        .or_else(|| rest.strip_prefix('s'))?;
    let Some(delimiter) = after.chars().next() else {
        return Some(Err(
            ":s without a pattern (repeat the last one) is not in yked yet".to_string(),
        ));
    };
    if delimiter.is_alphanumeric() || delimiter.is_whitespace() || "\\\"|".contains(delimiter) {
        return None;
    }
    let (pattern, rest) = split_at_delimiter(&after[delimiter.len_utf8()..], delimiter);
    let (replacement, flags) = match rest {
        Some(rest) => split_at_delimiter(rest, delimiter),
        None => (String::new(), None),
    };
    let mut substitute = Substitute {
        range,
        pattern,
        replacement,
        all: false,
        ignore_case: None,
        quiet: false,
    };
    for flag in flags.unwrap_or_default().chars() {
        match flag {
            'g' => substitute.all = true,
            'i' => substitute.ignore_case = Some(true),
            'I' => substitute.ignore_case = Some(false),
            'e' => substitute.quiet = true,
            'c' => {
                return Some(Err(
                    "Confirming each change (the c flag) is not in yked yet".to_string(),
                ));
            }
            _ => {
                let flags = flags.unwrap_or_default();
                return Some(Err(format!("E488: Trailing characters: {flags}")));
            }
        }
    }
    Some(Ok(substitute))
}

/// The text up to the first `delimiter` not escaped with `\` (an escaped one becomes plain),
/// and what follows that delimiter, if there is one.
fn split_at_delimiter(text: &str, delimiter: char) -> (String, Option<&str>) {
    let mut part = String::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        if c == delimiter {
            return (part, Some(&text[at + c.len_utf8()..]));
        }
        if c == '\\' {
            match chars.next() {
                Some((_, escaped)) if escaped == delimiter => part.push(escaped),
                Some((_, escaped)) => {
                    part.push('\\');
                    part.push(escaped);
                }
                None => part.push('\\'),
            }
            continue;
        }
        part.push(c);
    }
    (part, None)
}

/// The argument as a path, with a leading `~/` meaning the home directory.
fn file_path(argument: &str) -> Option<PathBuf> {
    if argument.is_empty() {
        return None;
    }
    match (argument.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Some(PathBuf::from(home).join(rest)),
        _ => Some(PathBuf::from(argument)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_commands_parse() {
        assert_eq!(parse("w"), Ok(ExCommand::Write));
        assert_eq!(parse(" q "), Ok(ExCommand::Quit { force: false }));
        assert_eq!(parse("qa!"), Ok(ExCommand::QuitAll { force: true }));
        assert_eq!(parse("wq"), Ok(ExCommand::WriteQuit));
        assert_eq!(parse("x"), Ok(ExCommand::Exit));
    }

    #[test]
    fn suspend_commands_parse() {
        for name in ["sus", "suspend", "st", "stop", "sus!", "stop!"] {
            assert_eq!(parse(name), Ok(ExCommand::Suspend), ":{name}");
        }
    }

    #[test]
    fn every_listed_name_is_a_command() {
        for name in NAMES {
            assert!(parse(name).is_ok(), ":{name}");
        }
    }

    #[test]
    fn tab_commands_parse() {
        assert_eq!(parse("wa"), Ok(ExCommand::WriteAll));
        assert_eq!(parse("xa"), Ok(ExCommand::WriteAllQuit));
        assert_eq!(parse("bd!"), Ok(ExCommand::CloseTab { force: true }));
        assert_eq!(parse("bn"), Ok(ExCommand::NextTab));
        assert_eq!(parse("bp"), Ok(ExCommand::PreviousTab));
    }

    #[test]
    fn window_commands_parse() {
        assert_eq!(
            parse("vs src/main.rs"),
            Ok(ExCommand::Split {
                path: Some(PathBuf::from("src/main.rs")),
                vertical: true
            })
        );
        assert_eq!(
            parse("sp"),
            Ok(ExCommand::Split {
                path: None,
                vertical: false
            })
        );
        assert_eq!(parse("clo"), Ok(ExCommand::Close));
        assert_eq!(parse("only"), Ok(ExCommand::Only));
    }

    #[test]
    fn edit_takes_an_optional_path() {
        assert_eq!(
            parse("e src/main.rs"),
            Ok(ExCommand::Edit {
                path: Some(PathBuf::from("src/main.rs")),
                force: false
            })
        );
        assert_eq!(
            parse("e!"),
            Ok(ExCommand::Edit {
                path: None,
                force: true
            })
        );
        assert_eq!(
            parse("edit   a b.txt "),
            Ok(ExCommand::Edit {
                path: Some(PathBuf::from("a b.txt")),
                force: false
            })
        );
    }

    #[test]
    fn home_is_expanded() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(
            parse("e ~/notes.md"),
            Ok(ExCommand::Edit {
                path: Some(home.join("notes.md")),
                force: false
            })
        );
    }

    fn at(base: Address, offset: isize) -> LineAddress {
        LineAddress { base, offset }
    }

    fn substitute(range: Option<LineRange>, pattern: &str, replacement: &str) -> Substitute {
        Substitute {
            range,
            pattern: pattern.to_string(),
            replacement: replacement.to_string(),
            all: false,
            ignore_case: None,
            quiet: false,
        }
    }

    #[test]
    fn a_range_alone_goes_to_its_last_line() {
        let go = |address| Ok(ExCommand::GoToLine(address));
        assert_eq!(parse("42"), go(at(Address::Number(42), 0)));
        assert_eq!(parse("$"), go(at(Address::Last, 0)));
        assert_eq!(parse(".+3"), go(at(Address::Current, 3)));
        assert_eq!(parse("-"), go(at(Address::Current, -1)));
        assert_eq!(parse("3,7"), go(at(Address::Number(7), 0)));
    }

    #[test]
    fn substitute_parses_its_range_parts_and_flags() {
        let whole = LineRange {
            start: at(Address::Number(1), 0),
            end: at(Address::Last, 0),
        };
        let selection = LineRange {
            start: at(Address::SelectionStart, 0),
            end: at(Address::SelectionEnd, 0),
        };
        let all = Substitute {
            all: true,
            ..substitute(Some(whole), "a", "b")
        };
        assert_eq!(parse("%s/a/b/g"), Ok(ExCommand::Substitute(all)));
        assert_eq!(
            parse("'<,'>s/a/b/"),
            Ok(ExCommand::Substitute(substitute(Some(selection), "a", "b")))
        );
        let lines = LineRange {
            start: at(Address::Current, 0),
            end: at(Address::Last, -1),
        };
        assert_eq!(
            parse(".,$-1s#a/b#c#"),
            Ok(ExCommand::Substitute(substitute(Some(lines), "a/b", "c")))
        );
        assert_eq!(
            parse(r"s/a\/b/&\//"),
            Ok(ExCommand::Substitute(substitute(None, "a/b", "&/")))
        );
        assert_eq!(
            parse("s/a"),
            Ok(ExCommand::Substitute(substitute(None, "a", "")))
        );
        let flags = Substitute {
            ignore_case: Some(false),
            quiet: true,
            ..substitute(None, "a", "b")
        };
        assert_eq!(parse("s/a/b/Ie"), Ok(ExCommand::Substitute(flags)));
    }

    #[test]
    fn commands_starting_with_s_are_not_substitutes() {
        assert!(matches!(parse("sp"), Ok(ExCommand::Split { .. })));
        assert_eq!(parse("sus"), Ok(ExCommand::Suspend));
        assert_eq!(parse("st!"), Ok(ExCommand::Suspend));
    }

    #[test]
    fn wrong_substitutes_and_ranges_are_reported() {
        assert!(parse("s").is_err());
        assert!(parse("s/a/b/c").is_err());
        assert_eq!(
            parse("s/a/b/x"),
            Err("E488: Trailing characters: x".to_string())
        );
        assert_eq!(parse("3w"), Err("E481: No range allowed".to_string()));
        assert!(parse("'as/a/b/").is_err());
    }

    #[test]
    fn unknown_commands_and_extra_words_report_like_vim() {
        assert_eq!(
            parse("foo"),
            Err("E492: Not an editor command: foo".to_string())
        );
        assert_eq!(
            parse("q now"),
            Err("E488: Trailing characters: now".to_string())
        );
    }
}
