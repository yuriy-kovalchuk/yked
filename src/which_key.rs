//! The leader key's guide, as LazyVim's which-key: after `<Space>` (or `Ctrl+W`, the window
//! keys) and a short pause, a small window lists the keys that can follow and what each does;
//! a group (`g` git) opens more.

use std::time::Duration;

use crate::input::{Key, Keymap};
use crate::vim::{LEADER, Mode};

/// How long the keys wait before the guide shows, so typing a whole sequence fast never
/// flashes it (LazyVim waits 200 ms too).
pub const DELAY: Duration = Duration::from_millis(200);

/// Short names for the leader's groups, by their keys.
const GROUPS: [(&str, &str); 8] = [
    ("<Space>b", "tabs"),
    ("<Space>f", "file/find"),
    ("<Space>g", "git"),
    ("<Space>gh", "hunks"),
    ("<Space>q", "quit"),
    ("<Space>s", "search"),
    ("<Space>u", "ui"),
    ("<Space>w", "windows"),
];

/// Short names for what each leader and window sequence does (the help says more).
const LABELS: [(&str, &str); 65] = [
    ("<Space><Space>", "Search Everywhere"),
    ("<Space>/", "Find in Files"),
    ("<Space>-", "Split Below"),
    ("<Space>|", "Split Right"),
    ("<Space>e", "Project Tree"),
    ("<Space>ff", "Find Files"),
    ("<Space>fr", "Recent Files"),
    ("<Space>fn", "New File"),
    ("<Space>,", "Switch Tab"),
    ("<Space>fb", "Open Files"),
    ("<Space>bd", "Close Tab"),
    ("<Space>bo", "Close Other Tabs"),
    ("<Space>qq", "Quit All"),
    ("<Space>ga", "Blame File"),
    ("<Space>gb", "Branches, Tags, Remotes"),
    ("<Space>gc", "Commit"),
    ("<Space>gd", "Diff File"),
    ("<Space>gf", "File History"),
    ("<Space>gg", "Git Panel"),
    ("<Space>gm", "Conflicts"),
    ("<Space>gp", "Push"),
    ("<Space>gt", "Push Tags"),
    ("<Space>gu", "Update Project"),
    ("<Space>ghb", "Blame Line"),
    ("<Space>ghB", "Blame File"),
    ("<Space>ghr", "Reset Change"),
    ("<Space>ghR", "Reset File"),
    ("<Space>ghp", "Preview Change"),
    ("<Space>sb", "Lines in File"),
    ("<Space>sc", "Command History"),
    ("<Space>sC", "Command Palette"),
    ("<Space>sg", "Find in Files"),
    ("<Space>sk", "Keys (help)"),
    ("<Space>sr", "Replace in Files"),
    ("<Space>sR", "Resume Search"),
    ("<Space>sw", "Word in Files"),
    ("<Space>uL", "Relative Numbers"),
    ("<Space>up", "Auto Pairs"),
    ("<Space>uW", "Whitespace"),
    ("<Space>us", "Settings"),
    ("<Space>wd", "Close Window"),
    ("Ctrl+W h", "Window Left"),
    ("Ctrl+W j", "Window Below"),
    ("Ctrl+W k", "Window Above"),
    ("Ctrl+W l", "Window Right"),
    ("Ctrl+W v", "Split Right"),
    ("Ctrl+W s", "Split Below"),
    ("Ctrl+W c", "Close Window"),
    ("Ctrl+W q", "Close Window"),
    ("Ctrl+W o", "Close Others"),
    ("Ctrl+W w", "Next Window"),
    ("Ctrl+W +", "Taller"),
    ("Ctrl+W -", "Shorter"),
    ("Ctrl+W >", "Wider"),
    ("Ctrl+W <lt>", "Narrower"),
    ("Ctrl+W =", "Equal Sizes"),
    ("Ctrl+W _", "Tallest"),
    ("Ctrl+W |", "Widest"),
    ("Ctrl+W x", "Swap With Next"),
    ("Ctrl+W r", "Rotate Down"),
    ("Ctrl+W R", "Rotate Up"),
    ("Ctrl+W H", "Move Far Left"),
    ("Ctrl+W J", "Move to Bottom"),
    ("Ctrl+W K", "Move to Top"),
    ("Ctrl+W L", "Move Far Right"),
];

/// The keys a guide shows what follows: the leader, and vim's window key.
fn has_guide(first: Key) -> bool {
    first == Key::char(LEADER) || first == Key::ctrl('w')
}

/// One key that can come next, and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: Key,
    pub label: &'static str,
    /// The key opens more keys rather than doing something.
    pub is_group: bool,
}

/// What the guide shows: the keys typed so far, then what can follow them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guide {
    pub typed: String,
    pub items: Vec<Item>,
}

/// The guide for `typed` in `mode`: only once it starts with the leader (or `Ctrl+W`) and
/// waits for more.
pub fn guide(keymap: &Keymap, mode: Mode, typed: &[Key]) -> Option<Guide> {
    if !typed.first().is_some_and(|&first| has_guide(first)) {
        return None;
    }
    let typed_notation = notation(typed);
    let mut items: Vec<Item> = keymap
        .next_keys(mode, typed)
        .into_iter()
        .map(|(key, is_group)| {
            let keys = notation(&[typed, &[key]].concat());
            let names: &[(&str, &str)] = if is_group { &GROUPS } else { &LABELS };
            let label = names
                .iter()
                .find(|(name_keys, _)| *name_keys == keys)
                .map_or("", |(_, label)| label);
            Item {
                key,
                label,
                is_group,
            }
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    // as which-key: letters in order, a lowercase one before its capital
    items.sort_by_key(|item| {
        let written = item.key.notation();
        let lower = written.to_lowercase();
        let is_capital = lower != written;
        (lower, is_capital)
    });
    Some(Guide {
        typed: typed_notation,
        items,
    })
}

fn notation(keys: &[Key]) -> String {
    Key::sequence_notation(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::keys;
    use crate::vim::default_keymap;

    #[test]
    fn every_leader_and_window_key_and_group_has_a_name() {
        let keymap = default_keymap();
        let mut missing = Vec::new();
        for (mode, sequence) in keymap.sequences() {
            if sequence.len() < 2 || !has_guide(sequence[0]) {
                continue;
            }
            for end in 1..sequence.len() {
                if let Some(guide) = guide(&keymap, mode, &sequence[..end]) {
                    for item in guide.items.iter().filter(|item| item.label.is_empty()) {
                        missing.push(format!("{}{}", guide.typed, item.key.notation()));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "name these in which_key.rs: {missing:?}"
        );
    }

    #[test]
    fn the_leader_lists_its_keys_and_groups_in_order() {
        let guide = guide(&default_keymap(), Mode::Normal, &keys(" ")).unwrap();
        assert_eq!(guide.typed, "<Space>");
        let git = guide.items.iter().find(|item| item.key == Key::char('g'));
        assert_eq!(
            git,
            Some(&Item {
                key: Key::char('g'),
                label: "git",
                is_group: true
            })
        );
        let written: Vec<String> = guide.items.iter().map(|item| item.key.notation()).collect();
        let mut sorted = written.clone();
        sorted.sort_by_key(|key| key.to_lowercase());
        assert_eq!(written, sorted);
    }

    #[test]
    fn a_group_lists_what_follows_it() {
        let keymap = default_keymap();
        let guide = guide(&keymap, Mode::Normal, &keys(" gh")).unwrap();
        let labels: Vec<&str> = guide.items.iter().map(|item| item.label).collect();
        assert_eq!(
            labels,
            [
                "Blame Line",
                "Blame File",
                "Preview Change",
                "Reset Change",
                "Reset File"
            ]
        );
        assert_eq!(guide.typed, "<Space>gh");
    }

    #[test]
    fn only_the_leader_and_the_window_key_have_a_guide() {
        let keymap = default_keymap();
        let windows = guide(&keymap, Mode::Normal, &keys("<C-w>")).unwrap();
        assert_eq!(windows.typed, "Ctrl+W");
        let wider = windows.items.iter().find(|item| item.key == Key::char('>'));
        assert_eq!(wider.map(|item| item.label), Some("Wider"));
        assert_eq!(guide(&keymap, Mode::Normal, &keys("g")), None);
        assert_eq!(guide(&keymap, Mode::Normal, &keys(" gg")), None, "finished");
        assert_eq!(guide(&keymap, Mode::Insert, &keys(" ")), None);
    }
}
