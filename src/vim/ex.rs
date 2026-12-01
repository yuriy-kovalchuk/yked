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
}

/// The commands by their usual names, for checking that `:help` lists them all (RULES.md).
/// Keep it in step with `parse`.
#[cfg(test)]
pub const NAMES: [&str; 25] = [
    "w", "wa", "q", "qa", "q!", "qa!", "wq", "x", "wqa", "xa", "e", "e!", "bd", "bd!", "bn", "bp",
    "noh", "help", "h", "sp", "vs", "close", "only", "sus", "st",
];

pub fn parse(input: &str) -> Result<ExCommand, String> {
    let input = input.trim();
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
