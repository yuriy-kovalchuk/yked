//! Test helpers: text with a `|` marking the cursor, and keys written in vim notation.

use std::ops::Deref;
use std::path::{Path, PathBuf};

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

/// Parses `"ab<Esc><C-s>"` into keys. Supports `<Esc> <CR> <BS> <Del> <Tab> <Left> <Right>
/// <Home> <End> <lt> <C-x> <M-x>`.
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
        "Right" => Key::plain(KeyCode::Right),
        "Home" => Key::plain(KeyCode::Home),
        "End" => Key::plain(KeyCode::End),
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
    session.press(notation);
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

/// A new, empty folder under the temp folder, deleted with all it holds when dropped (also
/// when a test fails). Its path is canonical: on macOS the temp folder is a symlink. Not
/// `AsRef<Path>` on purpose, so `remove_dir_all(dir)` on one doesn't compile.
pub struct TempDir {
    path: PathBuf,
    /// Folders beside it that go with it (a test repository's remote).
    siblings: Vec<PathBuf>,
}

impl TempDir {
    /// `yked-{name}-{process id}`, emptied if an earlier run left it.
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("yked-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self {
            path: path.canonicalize().unwrap(),
            siblings: Vec::new(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        for dir in std::iter::once(&self.path).chain(&self.siblings) {
            // already gone is fine: some tests delete what they made
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A new git repository in a temp folder with `committed` committed. Git's settings are
/// given here for the test only; the user's own (signing, hooks' identity) never apply.
pub fn git_repository(name: &str, committed: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new(&format!("git-{name}"));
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
        crate::git::run(dir.path(), &all).unwrap();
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
pub fn commit_all(dir: &Path, message: &str) {
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let mut args = identity.to_vec();
    args.extend(["-c", "commit.gpgsign=false", "commit", "-qam", message]);
    crate::git::run(dir, &args).unwrap();
}

/// A repository pushed to a bare remote beside it, and a second clone of that remote
/// ("someone else"), each with `a.txt` holding three lines. The remote and the clone go
/// when the repository's folder does.
pub fn git_repository_with_remote(name: &str) -> (TempDir, PathBuf) {
    let identity = [
        "-c",
        "user.name=yked",
        "-c",
        "user.email=yked@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let git = |dir: &Path, args: &[&str]| {
        let mut all = identity.to_vec();
        all.extend(args);
        crate::git::run(dir, &all).unwrap();
    };
    let mut mine = git_repository(name, &[("a.txt", "1\n2\n3\n")]);
    let remote = mine.with_extension("remote.git");
    let theirs = mine.with_extension("theirs");
    for dir in [&remote, &theirs] {
        let _ = std::fs::remove_dir_all(dir);
    }
    mine.siblings = vec![remote.clone(), theirs.clone()];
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
fn with_identity(dir: &Path) {
    for (key, value) in [
        ("user.name", "yked"),
        ("user.email", "yked@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        crate::git::run(dir, &["config", key, value]).unwrap();
    }
}

/// Row `y` of a drawn test screen, as text.
pub fn screen_row(screen: &ratatui::buffer::Buffer, y: u16) -> String {
    let area = screen.area;
    (area.x..area.right())
        .map(|x| screen[(x, y)].symbol())
        .collect()
}

/// Every row of a drawn test screen, as text.
pub fn screen_rows(screen: &ratatui::buffer::Buffer) -> Vec<String> {
    let area = screen.area;
    (area.y..area.bottom())
        .map(|y| screen_row(screen, y))
        .collect()
}
