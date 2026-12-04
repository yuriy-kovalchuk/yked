//! Test helpers: text with a `|` marking the cursor, and keys written in vim notation.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use crate::editor::Editor;
use crate::input::Key;
use crate::session::Session;
use crate::text::{Buffer, Position};
use crate::vim::Mode;

const CURSOR: char = '|';

/// `"ab|c"` → a buffer holding `"abc"` and the position of the `|`.
pub fn parse_marked(marked: &str) -> (Buffer, Position) {
    let offset = marked.find(CURSOR).expect("text marks the cursor with |");
    let before = &marked[..offset];
    let line = before.matches('\n').count();
    let col = before.rsplit('\n').next().unwrap_or("").chars().count();
    let text = marked.replacen(CURSOR, "", 1);
    (Buffer::from_text(&text), Position::new(line, col))
}

/// The buffer's text with a `|` at `pos`.
pub fn marked(buffer: &Buffer, pos: Position) -> String {
    let mut text: Vec<char> = buffer.text().chars().collect();
    text.insert(buffer.char_index(pos), CURSOR);
    text.into_iter().collect()
}

/// Parses `"ab<Esc><C-s>"` into keys. Supports `<Esc> <CR> <BS> <Del> <Tab> <Left> <lt> <C-x> <M-x>`.
pub fn keys(notation: &str) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut rest = notation;
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            let end = rest.find('>').expect("<name> is closed");
            keys.push(named_key(&rest[1..end]));
            rest = &rest[end + 1..];
        } else {
            keys.push(Key::char(c));
            rest = &rest[c.len_utf8()..];
        }
    }
    keys
}

fn named_key(name: &str) -> Key {
    match name {
        "Esc" => Key::plain(KeyCode::Esc),
        "CR" => Key::plain(KeyCode::Enter),
        "BS" => Key::plain(KeyCode::Backspace),
        "Del" => Key::plain(KeyCode::Delete),
        "Tab" => Key::plain(KeyCode::Tab),
        "lt" => Key::char('<'),
        "F1" => Key::plain(KeyCode::F(1)),
        "Left" => Key::plain(KeyCode::Left),
        "C-Up" | "C-Down" | "C-Left" | "C-Right" => Key {
            code: match name {
                "C-Up" => KeyCode::Up,
                "C-Down" => KeyCode::Down,
                "C-Left" => KeyCode::Left,
                _ => KeyCode::Right,
            },
            modifiers: KeyModifiers::CONTROL,
        },
        _ => {
            let single = |prefix| {
                let rest: &str = name.strip_prefix(prefix)?;
                let mut chars = rest.chars();
                let c = chars.next()?;
                chars.next().is_none().then_some(c)
            };
            match (single("C-"), single("M-")) {
                (Some(c), _) => Key::ctrl(c),
                (_, Some(c)) => Key {
                    code: KeyCode::Char(c),
                    modifiers: KeyModifiers::ALT,
                },
                _ => panic!("unknown key <{name}>"),
            }
        }
    }
}

/// Types `notation` into an editor opened on `start`; returns the marked text and the mode.
pub fn type_keys(start: &str, notation: &str) -> (String, Mode) {
    let (buffer, pos) = parse_marked(start);
    let editor = typed_into(Editor::with_cursor(buffer, pos), notation);
    (marked(editor.buffer(), editor.cursor().pos), editor.mode())
}

/// The editor after typing `notation` into `buffer`, for checking state beyond the text.
pub fn editor_after(buffer: Buffer, notation: &str) -> Editor {
    typed_into(Editor::for_test(buffer), notation)
}

fn typed_into(editor: Editor, notation: &str) -> Editor {
    let mut session = Session::new(editor);
    for key in keys(notation) {
        session.handle_key(key);
    }
    session.into_editor()
}

/// Asserts that typing `keys` on `start` gives `expected` and leaves Normal mode active.
pub fn assert_normal(cases: &[(&str, &str, &str)]) {
    for &(start, notation, expected) in cases {
        assert_eq!(
            type_keys(start, notation),
            (expected.to_string(), Mode::Normal),
            "{notation:?} on {start:?}"
        );
    }
}

/// A new git repository in a temp folder with `committed` committed. Git's settings are
/// given here for the test only; the user's own (signing, hooks' identity) never apply.
pub fn git_repository(name: &str, committed: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("yked-git-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let git = |args: &[&str]| {
        let mut all = vec![
            "-c",
            "user.name=yked",
            "-c",
            "user.email=yked@example.com",
            "-c",
            "commit.gpgsign=false",
        ];
        all.extend(args);
        crate::git::run(&dir, &all).unwrap();
    };
    git(&["init", "-q", "-b", "main"]);
    with_identity(&dir);
    for (path, text) in committed {
        if let Some(parent) = dir.join(path).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(dir.join(path), text).unwrap();
    }
    git(&["add", "."]);
    git(&["commit", "-q", "--allow-empty", "-m", "start"]);
    dir
}

/// Commits every change to a tracked file in `dir`, with `message`.
pub fn commit_all(dir: &std::path::Path, message: &str) {
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let mut args = identity.to_vec();
    args.extend(["-c", "commit.gpgsign=false", "commit", "-qam", message]);
    crate::git::run(dir, &args).unwrap();
}

/// A repository pushed to a bare remote beside it, and a second clone of that remote
/// ("someone else"), each with `a.txt` holding three lines.
pub fn git_repository_with_remote(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let identity = [
        "-c",
        "user.name=yked",
        "-c",
        "user.email=yked@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let git = |dir: &std::path::Path, args: &[&str]| {
        let mut all = identity.to_vec();
        all.extend(args);
        crate::git::run(dir, &all).unwrap();
    };
    let mine = git_repository(name, &[("a.txt", "1\n2\n3\n")]);
    let remote = mine.with_extension("remote.git");
    let theirs = mine.with_extension("theirs");
    for dir in [&remote, &theirs] {
        let _ = std::fs::remove_dir_all(dir);
    }
    let parent = mine.parent().unwrap();
    git(
        parent,
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            remote.to_str().unwrap(),
        ],
    );
    git(
        &mine,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&mine, &["push", "-q", "-u", "origin", "main"]);
    git(
        parent,
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            theirs.to_str().unwrap(),
        ],
    );
    with_identity(&theirs);
    (mine, theirs)
}

/// Gives the repository at `dir` its own author, so the commits yked makes in tests work on a
/// machine with no git identity set up (a CI runner), and never sign.
fn with_identity(dir: &std::path::Path) {
    for (key, value) in [
        ("user.name", "yked"),
        ("user.email", "yked@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        crate::git::run(dir, &["config", key, value]).unwrap();
    }
}

/// Removes what `git_repository_with_remote` made.
pub fn clean_up_remote(mine: &std::path::Path) {
    for dir in [
        mine.to_path_buf(),
        mine.with_extension("remote.git"),
        mine.with_extension("theirs"),
    ] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
