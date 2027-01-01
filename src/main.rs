//! yked's way in: the arguments (`yked [FILE | FOLDER...]`) and the buffers and project they
//! open, then `app::run` takes over the terminal.

mod action;
mod app;
mod blame_card;
mod branches;
mod change_tree;
mod clipboard;
mod command_picker;
mod commit;
mod conflicts;
mod diff_pane;
mod diff_view;
mod editor;
mod file_dialog;
mod find_in_files;
mod git;
mod git_panel;
mod graphics;
mod help;
mod input;
mod language_picker;
mod merge_view;
#[cfg(feature = "mermaid")]
mod mermaid;
mod message_box;
mod name_picker;
mod palette;
mod popup;
mod project;
mod prompt_history;
mod recent;
mod recovery;
mod search;
mod session;
mod settings;
mod settings_panel;
mod syntax;
mod text;
mod ui;
mod vim;
mod which_key;

#[cfg(test)]
mod testing;
mod theme_picker;

use std::path::Path;
use std::process::ExitCode;

use project::ProjectTree;
use text::Buffer;

const VERSION: &str = match option_env!("YKED_VERSION") {
    Some(version) => version,
    None => "dev",
};

const USAGE: &str = "usage: yked [--version] [FILE | FOLDER...]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag] = args.as_slice()
        && (flag == "--version" || flag == "-V")
    {
        println!("yked {VERSION}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg.starts_with('-')) {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let (buffers, project) = match open(&args) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("yked: {error}");
            return ExitCode::FAILURE;
        }
    };

    match app::run(buffers, project) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("yked: {error}");
            ExitCode::FAILURE
        }
    }
}

/// What the arguments open: the first folder becomes the project, shown in the tree; files
/// open in tabs. No arguments at all open the current folder, as `yked .` does.
fn open(args: &[String]) -> Result<(Vec<Buffer>, Option<ProjectTree>), String> {
    let mut project = None;
    let mut buffers = Vec::new();
    let current = [".".to_string()];
    let args = if args.is_empty() { &current[..] } else { args };
    for arg in args {
        let path = Path::new(arg);
        let opened = if path.is_dir() && project.is_none() {
            ProjectTree::open(path).map(|tree| project = Some(tree))
        } else {
            Buffer::open(path).map(|buffer| buffers.push(buffer))
        };
        opened.map_err(|error| format!("{arg}: {error}"))?;
    }
    Ok((buffers, project))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_open_the_current_folder_as_the_project() {
        let (buffers, project) = open(&[]).unwrap();
        assert!(buffers.is_empty());
        let current = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(project.unwrap().root(), current);
    }
}
