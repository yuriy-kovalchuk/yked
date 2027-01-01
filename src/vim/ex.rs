//! `:` commands. Adding one: an `ExCommand` variant, its spelling in `parse`, its arm in the editor.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExCommand {
    /// `:w`; `force` (`:w!`) writes over what another program changed in the file.
    Write {
        force: bool,
    },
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
    /// `:w {path}` (`:w! {path}` over an existing file): a copy of the text written there; a
    /// file with no name takes that name.
    WriteTo {
        path: PathBuf,
        force: bool,
    },
    /// `:sav {path}` (`:saveas`): the file is saved under `path`, its name from now on.
    SaveAs {
        path: PathBuf,
        force: bool,
    },
    /// `:enew`: a new, empty file in a new tab.
    NewFile,
    /// `:help`: the popup listing every key and command (the session opens it).
    Help,
    /// `:settings`: the panel of the project's toggles (the session opens it).
    Settings,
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
    /// `:s`, `:&`, `:&&` and the `&` key: the last `:s` again, with its flags only for `:&&`.
    RepeatSubstitute {
        range: Option<LineRange>,
        keep_flags: bool,
    },
    /// `:d`, `:y`, `:m`, `:t`, `:>`, `:<`: a command over the lines of a range (the cursor's
    /// line when none is given).
    Lines {
        range: Option<LineRange>,
        command: LineCommand,
    },
    /// `:g/pat/cmd` / `:v/pat/cmd` (`:g!`): `cmd` on every line of the range that matches
    /// `pat` (with `:v` and `:g!`, on every one that does not).
    Global {
        range: Option<LineRange>,
        pattern: String,
        inverted: bool,
        command: Box<LineCommand>,
    },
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
    /// `'a`, `'A`, `'.` ...: the line of a mark.
    Mark(char),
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

    /// Every line, as `%` writes it and as `:g` takes the buffer when given no range.
    pub const ALL: Self = Self {
        start: LineAddress {
            base: Address::Number(1),
            offset: 0,
        },
        end: LineAddress {
            base: Address::Last,
            offset: 0,
        },
    };

    /// One line, as `:g` runs its command on each line in turn.
    pub fn on(line: usize) -> Self {
        Self {
            start: number(line),
            end: number(line),
        }
    }

    /// The lines `first..=last`, counted as the editor counts them (from 0).
    pub fn covering(first: usize, last: usize) -> Self {
        Self {
            start: number(first),
            end: number(last),
        }
    }
}

fn number(line: usize) -> LineAddress {
    LineAddress {
        base: Address::Number(line + 1),
        offset: 0,
    }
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
    /// `c`: ask before each change.
    pub confirm: bool,
}

impl Substitute {
    /// The same command on `range`, without the flags (`:&`, `&`).
    pub fn without_flags(&self, range: Option<LineRange>) -> Self {
        Substitute {
            range,
            all: false,
            ignore_case: None,
            quiet: false,
            confirm: false,
            ..self.clone()
        }
    }
}

/// What a range of lines is used for: `:d`, `:y`, `:m`, `:t`, `:>`, `:<`, and the command
/// `:g/pat/cmd` runs on each matching line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineCommand {
    /// `:d [x]`: take the lines out, leaving them in register `x`.
    Delete { register: Option<char> },
    /// `:y [x]`: copy the lines into register `x`.
    Yank { register: Option<char> },
    /// `:m {line}` / `:t {line}` (`:co {line}`): move / copy them below that line.
    Move { dest: LineAddress, copy: bool },
    /// `:>` / `:<`, one indent level for each `>` or `<`.
    Shift { outward: bool, levels: usize },
    /// `:s/{old}/{new}/` on each line.
    Substitute(Substitute),
}

/// The commands by their usual names, for checking that `:help` lists them all (AGENTS.md
/// section 4). Keep it in step with `parse`.
#[cfg(test)]
pub const NAMES: [&str; 40] = [
    "ene",
    "w",
    "sav new.rs",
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
    "settings",
    "sp",
    "vs",
    "close",
    "only",
    "sus",
    "st",
    "s/{old}/{new}/g",
    "&",
    "d",
    "y",
    "m 42",
    "t 42",
    "co 42",
    ">",
    "<",
    "g/{pat}/d",
    "v/{pat}/d",
    "42",
];

/// The full names `<Tab>` completes a command to.
const COMMANDS: [&str; 30] = [
    "bdelete",
    "bnext",
    "bprevious",
    "close",
    "copy",
    "delete",
    "edit",
    "enew",
    "exit",
    "global",
    "help",
    "move",
    "nohlsearch",
    "only",
    "qall",
    "quit",
    "saveas",
    "split",
    "stop",
    "substitute",
    "suspend",
    "vglobal",
    "vsplit",
    "wall",
    "wq",
    "wqall",
    "write",
    "xall",
    "xit",
    "yank",
];

/// The commands whose argument is a file.
const TAKES_PATH: [&str; 10] = [
    "e", "edit", "sp", "split", "vs", "vsplit", "w", "write", "sav", "saveas",
];

/// What `<Tab>` can put in place of the end of the command `line`: the byte where the word it
/// replaces starts, and the words, in order. A command's name, or after a command taking a
/// file, a file or folder (folders end in `/`) in `folder` or the folder typed.
pub fn completions(line: &str, folder: &Path) -> (usize, Vec<String>) {
    let Some(space) = line.find(' ') else {
        // after a range (`'<,'>`): the letters that start the command
        let start = line
            .rfind(|c: char| !c.is_ascii_alphabetic())
            .map_or(0, |at| at + 1);
        let word = &line[start..];
        let names = COMMANDS.iter().filter(|name| name.starts_with(word));
        return (start, names.map(|name| name.to_string()).collect());
    };
    let command = line[..space].trim_end_matches('!');
    if !TAKES_PATH.contains(&command) {
        return (line.len(), Vec::new());
    }
    let start = line.rfind(' ').map_or(0, |at| at + 1);
    let word = &line[start..];
    let (typed_folder, prefix) = word
        .rsplit_once('/')
        .map_or(("", word), |(folder, prefix)| {
            (&word[..=folder.len()], prefix)
        });
    let look_in = match typed_folder {
        "" => folder.to_path_buf(),
        typed => file_path(typed).map_or_else(|| folder.to_path_buf(), |path| folder.join(path)),
    };
    let Ok(entries) = std::fs::read_dir(look_in) else {
        return (start, Vec::new());
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let hidden = name.starts_with('.') && !prefix.starts_with('.');
            (name.starts_with(prefix) && !hidden).then(|| {
                let slash = if entry.path().is_dir() { "/" } else { "" };
                format!("{typed_folder}{name}{slash}")
            })
        })
        .collect();
    names.sort();
    (start, names)
}

const SELECTION_START: &str = "'<";
const SELECTION_END: &str = "'>";

pub fn parse(input: &str) -> Result<ExCommand, String> {
    let input = input.trim();
    let (range, rest) = parse_range(input)?;
    let rest = rest.trim_start();
    if let Some(substitute) = parse_substitute(rest, range) {
        return substitute;
    }
    if rest == "&" || rest == "&&" {
        return Ok(ExCommand::RepeatSubstitute {
            range,
            keep_flags: rest == "&&",
        });
    }
    if let Some(command) = parse_line_command(rest) {
        return command.map(|command| ExCommand::Lines { range, command });
    }
    if let Some(global) = parse_global(rest) {
        return global.map(|(inverted, pattern, command)| ExCommand::Global {
            range,
            pattern,
            inverted,
            command: Box::new(command),
        });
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
        "w" | "write" | "w!" | "write!" => match file_path(argument) {
            Some(path) => {
                let force = name.ends_with('!');
                return Ok(ExCommand::WriteTo { path, force });
            }
            None => ExCommand::Write {
                force: name.ends_with('!'),
            },
        },
        "sav" | "saveas" | "sav!" | "saveas!" => {
            let path = file_path(argument).ok_or("E471: Argument required")?;
            let force = name.ends_with('!');
            return Ok(ExCommand::SaveAs { path, force });
        }
        "q" | "quit" => ExCommand::Quit { force: false },
        "q!" | "quit!" => ExCommand::Quit { force: true },
        "qa" | "qall" => ExCommand::QuitAll { force: false },
        "qa!" | "qall!" => ExCommand::QuitAll { force: true },
        "clo" | "close" => ExCommand::Close,
        "on" | "only" => ExCommand::Only,
        "ene" | "enew" => ExCommand::NewFile,
        "wq" => ExCommand::WriteQuit,
        "x" | "xit" | "exit" => ExCommand::Exit,
        "wa" | "wall" => ExCommand::WriteAll,
        "wqa" | "wqall" | "xa" | "xall" => ExCommand::WriteAllQuit,
        "bd" | "bdelete" => ExCommand::CloseTab { force: false },
        "bd!" | "bdelete!" => ExCommand::CloseTab { force: true },
        "bn" | "bnext" => ExCommand::NextTab,
        "noh" | "nohl" | "nohlsearch" => ExCommand::NoHighlight,
        "h" | "help" => ExCommand::Help,
        "settings" => ExCommand::Settings,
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
        return Ok((Some(LineRange::ALL), rest));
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
    } else if let Some(rest) = input.strip_prefix('\'') {
        let mark = rest.chars().next().ok_or("E20: Mark not set")?;
        (Some(Address::Mark(mark)), &rest[mark.len_utf8()..])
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
/// is another command (`sp`, `sus`). `:s` with nothing after it repeats the last substitute.
fn parse_substitute(rest: &str, range: Option<LineRange>) -> Option<Result<ExCommand, String>> {
    let after = rest
        .strip_prefix("substitute")
        .or_else(|| rest.strip_prefix('s'))?;
    let Some(delimiter) = after.chars().next() else {
        return Some(Ok(ExCommand::RepeatSubstitute {
            range,
            keep_flags: false,
        }));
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
        confirm: false,
    };
    for flag in flags.unwrap_or_default().chars() {
        match flag {
            'g' => substitute.all = true,
            'i' => substitute.ignore_case = Some(true),
            'I' => substitute.ignore_case = Some(false),
            'e' => substitute.quiet = true,
            'c' => substitute.confirm = true,
            _ => {
                let flags = flags.unwrap_or_default();
                return Some(Err(format!("E488: Trailing characters: {flags}")));
            }
        }
    }
    Some(Ok(ExCommand::Substitute(substitute)))
}

/// `d`, `y`, `m`, `t` / `co`, `>` / `<` and their long names, with their argument.
fn parse_line_command(text: &str) -> Option<Result<LineCommand, String>> {
    if let Some(command) = parse_move(text) {
        return Some(command);
    }
    let (name, argument) = text
        .split_once(char::is_whitespace)
        .map_or((text, ""), |(name, argument)| (name, argument.trim()));
    let command = match name {
        "d" | "de" | "del" | "delete" => match line_register(argument) {
            Ok(register) => LineCommand::Delete { register },
            Err(message) => return Some(Err(message)),
        },
        "y" | "ya" | "yan" | "yank" => match line_register(argument) {
            Ok(register) => LineCommand::Yank { register },
            Err(message) => return Some(Err(message)),
        },
        ">" | ">>" | ">>>" => LineCommand::Shift {
            outward: true,
            levels: name.len(),
        },
        "<" | "<<" | "<<<" => LineCommand::Shift {
            outward: false,
            levels: name.len(),
        },
        _ => return None,
    };
    Some(Ok(command))
}

/// The names of `:m` and `:t` / `:co`, longest first.
const MOVE_NAMES: [&str; 10] = [
    "move", "copy", "toc", "mov", "cop", "mo", "to", "co", "m", "t",
];

/// `:m {line}` and `:t {line}` / `:co {line}`, whose address may follow the name at once
/// (`:m0`); `None` when `text` starts with another command (`close`).
fn parse_move(text: &str) -> Option<Result<LineCommand, String>> {
    let name = MOVE_NAMES.iter().find(|&&name| {
        text.starts_with(name) && !text[name.len()..].starts_with(char::is_alphabetic)
    })?;
    let dest = parse_address(text[name.len()..].trim());
    Some(match dest {
        Ok(Some((_, rest))) if !rest.trim().is_empty() => {
            Err(format!("E488: Trailing characters: {}", rest.trim()))
        }
        Ok(Some((dest, _))) => Ok(LineCommand::Move {
            dest,
            copy: name.starts_with('t') || name.starts_with('c'),
        }),
        _ => Err("E16: Invalid range".to_string()),
    })
}

/// `:g/pat/cmd`, `:v/pat/cmd` and `:g!/pat/cmd`; the command may be any of those above.
fn parse_global(rest: &str) -> Option<Result<(bool, String, LineCommand), String>> {
    let long = |name| rest.strip_prefix(name);
    let (after, inverted) = match (long("global"), long("vglobal")) {
        (Some(after), _) => (after, false),
        (None, Some(after)) => (after, true),
        _ => match (rest.strip_prefix('g'), rest.strip_prefix('v')) {
            (Some(after), _) => (after, false),
            (None, Some(after)) => (after, true),
            _ => return None,
        },
    };
    let (after, negated) = match after.strip_prefix('!') {
        Some(after) => (after, true),
        None => (after, false),
    };
    let delimiter = after.chars().next()?;
    if delimiter.is_alphanumeric() || delimiter.is_whitespace() || "\\\"|".contains(delimiter) {
        return None;
    }
    let (pattern, rest) = split_at_delimiter(&after[delimiter.len_utf8()..], delimiter);
    let Some(command) = rest.map(str::trim) else {
        return Some(Err(format!("E488: Trailing characters: {pattern}")));
    };
    let command = match parse_substitute(command, None) {
        Some(Ok(ExCommand::Substitute(substitute))) => Ok(LineCommand::Substitute(substitute)),
        Some(Err(message)) => Err(message),
        _ => match parse_line_command(command) {
            Some(Ok(command)) => Ok(command),
            Some(Err(message)) => Err(message),
            None => Err(format!("E492: Not an editor command: {command}")),
        },
    };
    Some(command.map(|command| (inverted || negated, pattern, command)))
}

/// The register a `:d` / `:y` argument names (`"a` and `a` both); nothing names the unnamed
/// one, and anything else is an error.
fn line_register(argument: &str) -> Result<Option<char>, String> {
    if argument.is_empty() {
        return Ok(None);
    }
    let name = argument.trim_start_matches('"');
    match name.chars().count() {
        1 => Ok(name.chars().next()),
        _ => Err(format!(
            "E488: Trailing characters: {}",
            name.chars().skip(1).collect::<String>()
        )),
    }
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
        assert_eq!(parse("w"), Ok(ExCommand::Write { force: false }));
        assert_eq!(parse("w!"), Ok(ExCommand::Write { force: true }));
        let to = |path: &str, force| ExCommand::WriteTo {
            path: PathBuf::from(path),
            force,
        };
        assert_eq!(parse("w a.txt"), Ok(to("a.txt", false)));
        assert_eq!(parse("write! a.txt"), Ok(to("a.txt", true)));
        let save_as = |path: &str, force| ExCommand::SaveAs {
            path: PathBuf::from(path),
            force,
        };
        assert_eq!(parse("sav b.rs"), Ok(save_as("b.rs", false)));
        assert_eq!(parse("saveas! b.rs"), Ok(save_as("b.rs", true)));
        assert!(parse("sav").is_err());
        assert_eq!(parse(" q "), Ok(ExCommand::Quit { force: false }));
        assert_eq!(parse("qa!"), Ok(ExCommand::QuitAll { force: true }));
        assert_eq!(parse("wq"), Ok(ExCommand::WriteQuit));
        assert_eq!(parse("x"), Ok(ExCommand::Exit));
    }

    #[test]
    fn garbage_is_rejected() {
        for input in [
            "", " ", "!", "!!", "%%", "5x", "1,2,3", "$$$", "g/", "g/x", "q junk", "noh x", "\\",
            "\u{fffd}",
        ] {
            assert!(parse(input).is_err(), "parse({input:?}) should fail");
        }
    }

    #[test]
    fn suspend_commands_parse() {
        for name in ["sus", "suspend", "st", "stop", "sus!", "stop!"] {
            assert_eq!(parse(name), Ok(ExCommand::Suspend), ":{name}");
        }
    }

    #[test]
    fn tab_completes_command_names_and_files() {
        let dir = crate::testing::TempDir::new("complete");
        std::fs::create_dir(dir.join("src")).unwrap();
        for file in ["src/main.rs", "src/lib.rs", "Cargo.toml", ".env"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let complete = |line: &str| {
            let (start, words) = completions(line, &dir);
            (start, words.join(" "))
        };
        assert_eq!(complete("sp"), (0, "split".to_string()));
        // after a range, the command's letters
        let s_names = "saveas split stop substitute suspend".to_string();
        assert_eq!(complete("'<,'>s"), (5, s_names));
        // files after a command taking one; folders end in /
        assert_eq!(complete("e "), (2, "Cargo.toml src/".to_string()));
        assert_eq!(complete("vs src/m"), (3, "src/main.rs".to_string()));
        assert_eq!(
            complete("e! src/"),
            (3, "src/lib.rs src/main.rs".to_string())
        );
        // hidden files only when the name starts with a dot
        assert_eq!(complete("w ."), (2, ".env".to_string()));
        // other commands take no files
        assert_eq!(complete("noh x"), (5, String::new()));
    }

    #[test]
    fn every_completed_name_is_a_command() {
        for name in COMMANDS {
            let parses = [name.to_string(), format!("{name} 1"), format!("{name}/a/d")]
                .iter()
                .any(|line| parse(line).is_ok());
            assert!(parses, ":{name}");
        }
    }

    #[test]
    fn every_listed_name_is_a_command() {
        for name in NAMES {
            assert!(parse(name).is_ok(), ":{name}");
        }
    }

    #[test]
    fn the_settings_command_takes_no_argument() {
        assert_eq!(parse("settings"), Ok(ExCommand::Settings));
        assert!(parse("settings now").is_err());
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
        assert_eq!(parse("enew"), Ok(ExCommand::NewFile));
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
            confirm: false,
        }
    }

    #[test]
    fn repeating_a_substitute_parses() {
        let repeat = |range, keep_flags| Ok(ExCommand::RepeatSubstitute { range, keep_flags });
        assert_eq!(parse("s"), repeat(None, false));
        assert_eq!(parse("&"), repeat(None, false));
        assert_eq!(parse("&&"), repeat(None, true));
        assert_eq!(
            parse("%&&"),
            repeat(
                Some(LineRange {
                    start: at(Address::Number(1), 0),
                    end: at(Address::Last, 0),
                }),
                true
            )
        );
    }

    #[test]
    fn line_commands_take_a_range() {
        let lines = |range, command| Ok(ExCommand::Lines { range, command });
        let two_to_three = Some(LineRange {
            start: at(Address::Number(2), 0),
            end: at(Address::Number(3), 0),
        });
        let whole = Some(LineRange {
            start: at(Address::Number(1), 0),
            end: at(Address::Last, 0),
        });
        assert_eq!(
            parse("2d"),
            lines(
                Some(LineRange::on(1)),
                LineCommand::Delete { register: None }
            )
        );
        assert_eq!(
            parse("2,3delete a"),
            lines(
                two_to_three,
                LineCommand::Delete {
                    register: Some('a')
                }
            )
        );
        assert_eq!(
            parse("y"),
            lines(None, LineCommand::Yank { register: None })
        );
        assert_eq!(
            parse("m0"),
            lines(
                None,
                LineCommand::Move {
                    dest: at(Address::Number(0), 0),
                    copy: false
                }
            )
        );
        assert_eq!(
            parse("%co$"),
            lines(
                whole,
                LineCommand::Move {
                    dest: at(Address::Last, 0),
                    copy: true
                }
            )
        );
        assert_eq!(
            parse("3,4>>"),
            lines(
                Some(LineRange {
                    start: at(Address::Number(3), 0),
                    end: at(Address::Number(4), 0),
                }),
                LineCommand::Shift {
                    outward: true,
                    levels: 2
                }
            )
        );
    }

    #[test]
    fn global_runs_a_line_command_on_matching_lines() {
        let global =
            |range: Option<LineRange>, pattern: &str, inverted: bool, command: LineCommand| {
                Ok(ExCommand::Global {
                    range,
                    pattern: pattern.to_string(),
                    inverted,
                    command: Box::new(command),
                })
            };
        assert_eq!(
            parse("g/b/d"),
            global(None, "b", false, LineCommand::Delete { register: None })
        );
        assert_eq!(
            parse("v/b/d"),
            global(None, "b", true, LineCommand::Delete { register: None })
        );
        assert_eq!(parse("global/b/d"), parse("g/b/d"));
        assert_eq!(parse("vglobal/b/d"), parse("v/b/d"));
        assert_eq!(
            parse("%g!#b#m 0"),
            global(
                Some(LineRange {
                    start: at(Address::Number(1), 0),
                    end: at(Address::Last, 0),
                }),
                "b",
                true,
                LineCommand::Move {
                    dest: at(Address::Number(0), 0),
                    copy: false
                }
            )
        );
        assert_eq!(
            parse("g/b/s/b/B/g"),
            global(
                None,
                "b",
                false,
                LineCommand::Substitute(Substitute {
                    all: true,
                    ..substitute(None, "b", "B")
                })
            )
        );
    }

    #[test]
    fn wrong_line_commands_are_reported() {
        assert_eq!(
            parse("d ab"),
            Err("E488: Trailing characters: b".to_string())
        );
        assert_eq!(parse("m"), Err("E16: Invalid range".to_string()));
        assert_eq!(parse("m x"), Err("E16: Invalid range".to_string()));
        assert_eq!(
            parse("g/b/foo"),
            Err("E492: Not an editor command: foo".to_string())
        );
        assert!(parse("g/b/").is_err());
        assert_eq!(
            parse("3d"),
            Ok(ExCommand::Lines {
                range: Some(LineRange::on(2)),
                command: LineCommand::Delete { register: None }
            })
        );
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
        assert_eq!(
            parse("s/a/b/x"),
            Err("E488: Trailing characters: x".to_string())
        );
        assert_eq!(parse("3w"), Err("E481: No range allowed".to_string()));
        assert!(parse("'").is_err());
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

    #[test]
    fn a_register_that_is_several_letters_is_an_error() {
        assert_eq!(
            line_register("éa"),
            Err("E488: Trailing characters: a".to_string())
        );
    }
}
