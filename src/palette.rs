//! The command palette (`Ctrl+P`, `Ctrl+Shift+P`, `<Space>sC`): what yked can do as one list
//! to search, each with its usual keys. `<CR>` runs the selected one; a toggle shows whether
//! it is on and leaves the list open. A new action worth finding by name goes in `ENTRIES`.

use std::cell::Cell;
use std::cmp::Reverse;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::action::{Action, FoldCommand, ProjectAction};
use crate::git::remote::Operation;
use crate::popup::QueryInput;
use crate::settings::Setting;
use crate::text::moved_within;
use crate::vim::ex::ExCommand;

/// How many of the entries run last come first until something is typed.
const RECENT: usize = 5;

/// One line of the palette.
#[derive(Debug)]
pub struct Entry {
    pub group: &'static str,
    pub name: &'static str,
    /// Other words that find it (`pull`).
    words: &'static str,
    pub run: Run,
    pub needs: Needs,
    /// Asked before it runs, for what can't be taken back.
    pub asks: Option<&'static str>,
    /// Where else it is, when no key in the text does it.
    pub elsewhere: &'static str,
}

/// What `<CR>` does.
#[derive(Debug)]
pub enum Run {
    Do(Action),
    Flip(Toggle),
    NewBranch,
    Merge,
    Rebase,
    UndoCommit,
    ChooseTheme,
    ChooseLanguage,
    Copy(PathPart),
    RevealFile,
    RenameFile,
    DeleteFile,
    SaveAndClose,
    /// The cursor's line, or the selection.
    ToggleComment,
}

/// What of the path of the tab's file is copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPart {
    Full,
    /// From the project's folder on.
    Relative,
    Name,
    /// `src/main.rs:12`, as compilers write a place.
    WithLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Setting(Setting),
    Tree,
    Preview,
    Blame,
}

/// What an entry can't do without; it is left out when that is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    Project,
    /// The tab's file has a name.
    File,
    /// The tab's file is there, in the project.
    FileInProject,
    /// The tab shows its text, not a page or a picture of it.
    Text,
    /// The tab's file has a page or a picture to show.
    Preview,
    Repository,
    /// A repository, and the tab's file has a name.
    FileInRepository,
    /// The same, and the tab shows its text.
    TextInRepository,
    /// A search to go back to.
    Search,
}

impl Entry {
    const fn needs(mut self, needs: Needs) -> Self {
        self.needs = needs;
        self
    }

    const fn asks(mut self, question: &'static str) -> Self {
        self.asks = Some(question);
        self
    }

    const fn elsewhere(mut self, keys: &'static str) -> Self {
        self.elsewhere = keys;
        self
    }

    /// The action whose keys are this entry's.
    pub fn action(&self) -> Option<Action> {
        Some(match &self.run {
            Run::Do(action) => action.clone(),
            Run::Flip(toggle) => match toggle {
                Toggle::Setting(Setting::RelativeNumbers) => Action::ToggleRelativeNumbers,
                Toggle::Setting(Setting::Whitespace) => Action::ToggleWhitespace,
                Toggle::Setting(Setting::AutoPairs) => Action::ToggleAutoPairs,
                Toggle::Setting(Setting::ShowsHidden) => {
                    Action::Project(ProjectAction::ToggleHidden)
                }
                Toggle::Setting(Setting::ShowsIgnored) => {
                    Action::Project(ProjectAction::ToggleIgnored)
                }
                Toggle::Tree => Action::ToggleProject,
                Toggle::Preview => Action::TogglePreview,
                Toggle::Blame => Action::Blame {
                    is_whole_file: true,
                },
            },
            Run::NewBranch
            | Run::Merge
            | Run::Rebase
            | Run::UndoCommit
            | Run::ChooseTheme
            | Run::ChooseLanguage
            | Run::Copy(_)
            | Run::RevealFile
            | Run::RenameFile
            | Run::DeleteFile
            | Run::SaveAndClose
            | Run::ToggleComment => return None,
        })
    }
}

const fn entry(group: &'static str, name: &'static str, words: &'static str, run: Run) -> Entry {
    Entry {
        group,
        name,
        words,
        run,
        needs: Needs::Nothing,
        asks: None,
        elsewhere: "",
    }
}

const fn toggle(name: &'static str, words: &'static str, toggle: Toggle) -> Entry {
    entry("Toggle", name, words, Run::Flip(toggle))
}

const fn git(name: &'static str, words: &'static str, run: Run) -> Entry {
    entry("Git", name, words, run).needs(Needs::Repository)
}

/// A command on the text at the cursor.
const fn text(group: &'static str, name: &'static str, words: &'static str, run: Run) -> Entry {
    entry(group, name, words, run).needs(Needs::Text)
}

/// Everything the palette lists, in this order until something is typed.
pub static ENTRIES: &[Entry] = &[
    toggle(
        "Relative line numbers",
        "",
        Toggle::Setting(Setting::RelativeNumbers),
    ),
    toggle(
        "Show whitespace",
        "dots spaces tabs indent",
        Toggle::Setting(Setting::Whitespace),
    ),
    toggle(
        "Auto-pairs",
        "brackets quotes",
        Toggle::Setting(Setting::AutoPairs),
    ),
    toggle(
        "Show hidden files",
        "dotfiles tree",
        Toggle::Setting(Setting::ShowsHidden),
    )
    .needs(Needs::Project)
    .elsewhere("H in the tree"),
    toggle(
        "Show ignored files",
        "gitignore tree",
        Toggle::Setting(Setting::ShowsIgnored),
    )
    .needs(Needs::Project)
    .elsewhere("I in the tree"),
    toggle("Project tree", "sidebar explorer files", Toggle::Tree),
    toggle("Preview", "markdown page svg picture", Toggle::Preview).needs(Needs::Preview),
    toggle("Blame column", "git annotate who", Toggle::Blame).needs(Needs::FileInRepository),
    git(
        "Update Project",
        "pull fetch sync",
        Run::Do(Action::Remote(Operation::Update)),
    ),
    git("Push", "send", Run::Do(Action::Remote(Operation::Push))),
    git("Fetch", "", Run::Do(Action::Remote(Operation::Fetch))),
    git(
        "Push Tags",
        "",
        Run::Do(Action::Remote(Operation::PushTags)),
    ),
    git("Commit…", "", Run::Do(Action::ToggleCommit)),
    git(
        "Switch branch…",
        "checkout branches tags remotes",
        Run::Do(Action::OpenBranches),
    ),
    git("New branch…", "create checkout", Run::NewBranch),
    git("Merge a branch…", "", Run::Merge),
    git("Rebase onto a branch…", "", Run::Rebase),
    git(
        "Git panel",
        "log history graph",
        Run::Do(Action::OpenGit {
            is_file_history: false,
        }),
    ),
    git(
        "Diff this file",
        "changes compare",
        Run::Do(Action::OpenDiff),
    )
    .needs(Needs::FileInRepository),
    git(
        "File history",
        "log commits",
        Run::Do(Action::OpenGit {
            is_file_history: true,
        }),
    )
    .needs(Needs::FileInRepository),
    git(
        "Blame this line",
        "annotate who commit",
        Run::Do(Action::Blame {
            is_whole_file: false,
        }),
    )
    .needs(Needs::FileInRepository),
    git(
        "Show this change",
        "diff hunk preview",
        Run::Do(Action::PreviewHunk),
    )
    .needs(Needs::FileInRepository),
    git(
        "Next change",
        "hunk go to",
        Run::Do(Action::NextHunk { forward: true }),
    )
    .needs(Needs::TextInRepository),
    git(
        "Previous change",
        "hunk go to",
        Run::Do(Action::NextHunk { forward: false }),
    )
    .needs(Needs::TextInRepository),
    git(
        "Resolve conflicts…",
        "merge",
        Run::Do(Action::OpenConflicts),
    ),
    git("Undo last commit", "uncommit reset", Run::UndoCommit)
        .asks("Undo the last commit? Its changes stay."),
    git(
        "Roll back file",
        "revert reset discard changes",
        Run::Do(Action::RollBack { whole_file: true }),
    )
    .needs(Needs::FileInRepository)
    .asks("Drop this file's changes?"),
    git(
        "Roll back this change",
        "revert reset hunk",
        Run::Do(Action::RollBack { whole_file: false }),
    )
    .needs(Needs::FileInRepository),
    git(
        "Force Push",
        "overwrite",
        Run::Do(Action::Remote(Operation::ForcePush)),
    )
    .asks("Overwrite the remote's new commits?"),
    entry("File", "Save", "write", Run::Do(Action::Save)),
    entry(
        "File",
        "Save all",
        "write",
        Run::Do(Action::Command(ExCommand::WriteAll)),
    )
    .elsewhere(":wa"),
    entry(
        "File",
        "New file",
        "create",
        Run::Do(Action::Command(ExCommand::NewFile)),
    ),
    entry("File", "Find file…", "open", Run::Do(Action::OpenSearch)),
    entry(
        "File",
        "Recent files…",
        "open",
        Run::Do(Action::OpenRecentFiles),
    ),
    entry(
        "File",
        "Switch tab…",
        "open files buffers",
        Run::Do(Action::OpenTabSwitcher),
    ),
    entry(
        "File",
        "Previous file",
        "alternate last back",
        Run::Do(Action::AlternateFile),
    ),
    entry("File", "Save and close tab", "write", Run::SaveAndClose),
    entry(
        "File",
        "Close tab without saving",
        "discard",
        Run::Do(Action::Command(ExCommand::CloseTab { force: true })),
    )
    .elsewhere(":bd!")
    .asks("Drop this tab's unsaved changes?"),
    entry(
        "File",
        "Close tab",
        "",
        Run::Do(Action::Command(ExCommand::CloseTab { force: false })),
    ),
    entry(
        "File",
        "Close other tabs",
        "",
        Run::Do(Action::CloseOtherTabs),
    ),
    entry(
        "File",
        "Reload from disk",
        "refresh",
        Run::Do(Action::Command(ExCommand::Edit {
            path: None,
            force: false,
        })),
    )
    .needs(Needs::File)
    .elsewhere(":e"),
    entry(
        "File",
        "Copy full path",
        "absolute",
        Run::Copy(PathPart::Full),
    )
    .needs(Needs::File),
    entry(
        "File",
        "Copy relative path",
        "project",
        Run::Copy(PathPart::Relative),
    )
    .needs(Needs::File),
    entry("File", "Copy file name", "", Run::Copy(PathPart::Name)).needs(Needs::File),
    entry(
        "File",
        "Copy path and line",
        "number position",
        Run::Copy(PathPart::WithLine),
    )
    .needs(Needs::File),
    entry(
        "File",
        "Reveal in the tree",
        "show locate project sidebar",
        Run::RevealFile,
    )
    .needs(Needs::FileInProject),
    entry("File", "Rename this file…", "move", Run::RenameFile).needs(Needs::FileInProject),
    entry("File", "Delete this file…", "remove", Run::DeleteFile).needs(Needs::FileInProject),
    text("Edit", "Undo edit", "", Run::Do(Action::Undo)),
    text("Edit", "Redo edit", "", Run::Do(Action::Redo)),
    text(
        "Edit",
        "Toggle comment",
        "uncomment line selection",
        Run::ToggleComment,
    )
    .elsewhere("gcc"),
    text(
        "Edit",
        "Trim trailing spaces",
        "whitespace strip",
        Run::Do(Action::TrimTrailingSpaces),
    ),
    text(
        "Edit",
        "Change language…",
        "syntax highlighting filetype colours colors",
        Run::ChooseLanguage,
    ),
    text("Go to", "Go back", "jump older", Run::Do(Action::JumpBack)),
    text(
        "Go to",
        "Go forward",
        "jump newer",
        Run::Do(Action::JumpForward),
    ),
    text(
        "Go to",
        "Last edit",
        "change jump",
        Run::Do(Action::ChangeListJump { older: true }),
    ),
    text(
        "Go to",
        "Open link under the cursor",
        "url web browser",
        Run::Do(Action::OpenUrlUnderCursor),
    ),
    text(
        "Go to",
        "Open file under the cursor",
        "path",
        Run::Do(Action::OpenFileUnderCursor),
    ),
    entry(
        "Search",
        "Find in files…",
        "grep text",
        Run::Do(Action::OpenFindInFiles),
    ),
    entry(
        "Search",
        "Replace in files…",
        "substitute",
        Run::Do(Action::OpenReplaceInFiles),
    ),
    entry(
        "Search",
        "Find the word under the cursor",
        "search selection files",
        Run::Do(Action::SearchWordInFiles),
    ),
    entry(
        "Search",
        "Search in this file…",
        "find lines",
        Run::Do(Action::SearchFileLines),
    ),
    entry(
        "Search",
        "Command history…",
        "earlier again",
        Run::Do(Action::OpenCommandHistory),
    ),
    entry(
        "Search",
        "Clear search highlight",
        "matches noh",
        Run::Do(Action::ClearSearchHighlight),
    ),
    entry(
        "Search",
        "Resume search",
        "last again",
        Run::Do(Action::ResumeSearch),
    )
    .needs(Needs::Search),
    entry(
        "View",
        "Change theme…",
        "colours colors dark light appearance",
        Run::ChooseTheme,
    ),
    entry(
        "View",
        "Settings…",
        "preferences options",
        Run::Do(Action::OpenSettings),
    ),
    entry(
        "View",
        "Split right",
        "window vertical",
        Run::Do(Action::SplitWindow { vertical: true }),
    ),
    entry(
        "View",
        "Split below",
        "window horizontal",
        Run::Do(Action::SplitWindow { vertical: false }),
    ),
    entry(
        "View",
        "Close this window",
        "split",
        Run::Do(Action::CloseWindow),
    ),
    entry(
        "View",
        "Close other windows",
        "splits only",
        Run::Do(Action::OnlyWindow),
    ),
    entry(
        "View",
        "Equal window sizes",
        "splits balance",
        Run::Do(Action::EqualizeWindows),
    ),
    entry(
        "View",
        "Widest window",
        "maximize split",
        Run::Do(Action::MaximizeWindow { vertical: true }),
    ),
    entry(
        "View",
        "Tallest window",
        "maximize split",
        Run::Do(Action::MaximizeWindow { vertical: false }),
    ),
    entry(
        "View",
        "Swap windows",
        "exchange splits",
        Run::Do(Action::ExchangeWindow),
    ),
    entry(
        "View",
        "Fold all",
        "collapse close",
        Run::Do(Action::Fold(FoldCommand::CloseAll)),
    ),
    entry(
        "View",
        "Unfold all",
        "expand open",
        Run::Do(Action::Fold(FoldCommand::OpenAll)),
    ),
    text(
        "View",
        "Fold or unfold here",
        "collapse expand toggle",
        Run::Do(Action::Fold(FoldCommand::Toggle)),
    ),
    entry(
        "Help",
        "All keys and commands",
        "shortcuts help",
        Run::Do(Action::OpenHelp),
    ),
    entry(
        "Help",
        "Quit all",
        "exit",
        Run::Do(Action::Command(ExCommand::QuitAll { force: false })),
    ),
];

/// An entry that can run now.
pub struct Item {
    pub entry: &'static Entry,
    /// The keys that do the same, as the help writes them.
    pub keys: String,
    /// A toggle's state.
    pub is_on: Option<bool>,
}

pub struct Palette {
    items: Vec<Item>,
    query: String,
    cursor: usize,
    /// Indexes into `items` of those that fit the query, each with the chars of its name the
    /// query matched.
    shown: Vec<(usize, Vec<usize>)>,
    selected: usize,
    /// Whether the selected entry's question waits for its answer.
    pub is_asking: bool,
    /// The first row shown; drawing moves it to keep the selection in sight.
    pub scroll: Cell<usize>,
    matcher: Matcher,
}

impl Palette {
    /// `history`: the names of the entries run before, oldest first.
    pub fn new(mut items: Vec<Item>, history: &[String]) -> Self {
        let recent: Vec<&str> = history
            .iter()
            .rev()
            .map(String::as_str)
            .filter(|name| items.iter().any(|item| item.entry.name == *name))
            .take(RECENT)
            .collect();
        // a stable sort: the others keep their order after them
        items.sort_by_key(|item| {
            let at = recent.iter().position(|name| *name == item.entry.name);
            at.unwrap_or(RECENT)
        });
        let mut palette = Self {
            items,
            query: String::new(),
            cursor: 0,
            shown: Vec::new(),
            selected: 0,
            is_asking: false,
            scroll: Cell::new(0),
            matcher: Matcher::new(Config::DEFAULT),
        };
        palette.narrow();
        palette
    }

    /// The entries that fit the query, the best first, with the chars of the name it matched.
    pub fn shown(&self) -> impl Iterator<Item = (&Item, &[usize])> {
        self.shown
            .iter()
            .map(|(index, matched)| (&self.items[*index], &matched[..]))
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The entry `<CR>` runs.
    pub fn chosen(&self) -> Option<&'static Entry> {
        let (index, _) = self.shown.get(self.selected)?;
        Some(self.items[*index].entry)
    }

    /// Reads every toggle's state again, after one was flipped.
    pub fn set_states(&mut self, states: impl Fn(&Entry) -> Option<bool>) {
        for item in &mut self.items {
            item.is_on = states(item.entry);
        }
    }

    pub fn move_by(&mut self, rows: isize) {
        self.selected = moved_within(self.selected, rows, self.shown.len());
    }

    pub fn select(&mut self, row: usize) {
        if row < self.shown.len() {
            self.selected = row;
        }
    }

    fn narrow(&mut self) {
        let pattern = Pattern::new(
            &self.query,
            CaseMatching::Smart,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut chars = Vec::new();
        let mut found = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            let Entry {
                name, group, words, ..
            } = item.entry;
            let mut matched = Vec::new();
            let text = format!("{name} {group} {words}");
            let text = Utf32Str::new(&text, &mut chars);
            let Some(score) = pattern.indices(text, &mut self.matcher, &mut matched) else {
                continue;
            };
            let length = name.chars().count();
            let matched = matched.into_iter().map(|at| at as usize);
            found.push((score, (index, matched.filter(|&at| at < length).collect())));
        }
        found.sort_by_key(|(score, _)| Reverse(*score));
        self.shown = found.into_iter().map(|(_, shown)| shown).collect();
        self.selected = 0;
        self.scroll.set(0);
    }
}

impl QueryInput for Palette {
    fn typed(&self) -> &str {
        &self.query
    }

    fn edit_query(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.narrow();
    }

    fn cursor(&self) -> usize {
        self.cursor
    }

    fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.query.chars().count());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_entry(history: &[&str]) -> Palette {
        let items = ENTRIES.iter().map(|entry| Item {
            entry,
            keys: String::new(),
            is_on: None,
        });
        let history: Vec<String> = history.iter().map(|name| name.to_string()).collect();
        Palette::new(items.collect(), &history)
    }

    #[test]
    fn an_entry_is_found_by_its_name_its_group_and_what_others_call_it() {
        for (query, name) in [
            ("pull", "Update Project"),
            ("push", "Push"),
            ("git push", "Push"),
            ("dark", "Change theme…"),
            ("checkout", "Switch branch…"),
            ("merge", "Merge a branch…"),
            ("rln", "Relative line numbers"),
            ("commit", "Commit…"),
            ("dots", "Show whitespace"),
            ("fold", "Fold all"),
        ] {
            let mut palette = every_entry(&[]);
            query.chars().for_each(|c| palette.type_char(c));
            assert_eq!(palette.chosen().unwrap().name, name, "{query}");
        }
    }

    #[test]
    fn the_ones_run_last_come_first_until_something_is_typed() {
        let mut palette = every_entry(&["Push", "gone", "Fold all"]);
        let names = |palette: &Palette| -> Vec<_> {
            let shown = palette.shown();
            shown.map(|(item, _)| item.entry.name).take(3).collect()
        };
        assert_eq!(
            names(&palette),
            ["Fold all", "Push", "Relative line numbers"]
        );
        assert_eq!(palette.shown_count(), ENTRIES.len());
        "quit".chars().for_each(|c| palette.type_char(c));
        assert_eq!(names(&palette)[0], "Quit all");
    }

    #[test]
    fn names_are_told_apart() {
        let mut names: Vec<_> = ENTRIES.iter().map(|entry| entry.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ENTRIES.len());
    }
}
