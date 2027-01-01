//! Documents, the windows (splits) showing them and each window's tabs: opening, closing,
//! switching and splitting. The active tab's document and view are checked out into the
//! editor's `doc` and `view`; everything here keeps that true.

use std::path::{Path, PathBuf};

use super::Editor;
use super::document::{Document, View};
use super::folds::Folds;
use super::jumps::JumpList;
use super::layout::{Area, Direction, Layout, WindowId};
use crate::text::counted;
use crate::text::{Buffer, Position};
use crate::vim::Mode;

pub type DocumentId = usize;

/// One tab: which document, and where in it.
pub struct Tab {
    pub doc: DocumentId,
    pub view: View,
}

/// A split: its tabs and which one shows.
pub struct Window {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// Where `Ctrl+O` goes back to.
    pub(super) jumps: JumpList,
    /// The file shown before the current one, for `Ctrl+^`.
    pub(super) alternate: Option<DocumentId>,
    /// The file shown when the window was last checked in.
    pub(super) left: Option<DocumentId>,
}

/// What a window shows, for drawing it.
pub struct WindowContent<'a> {
    pub tabs: Vec<&'a Document>,
    pub active_tab: usize,
    pub document: &'a Document,
    pub view: &'a View,
}

/// The windows' area until they are first drawn: a usual terminal's, less the status lines.
pub(super) const FIRST_AREA: Area = Area {
    x: 0,
    y: 0,
    width: 80,
    height: 22,
};

/// The space directions are judged in; only the windows' proportions matter.
const LAYOUT_AREA: Area = Area {
    x: 0,
    y: 0,
    width: 1000,
    height: 500,
};

impl Editor {
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn active_window(&self) -> WindowId {
        self.active_window
    }

    /// A drag of the edge before `window` (its left divider when `vertical`, otherwise its
    /// top) to column or row `to`.
    pub fn drag_window_edge(&mut self, window: WindowId, vertical: bool, to: u16) {
        let area = self.windows_area.get();
        self.layout.drag_edge(window, vertical, to, area);
    }

    /// Every tab's document in the active window, and which is active.
    #[cfg(test)]
    pub fn tabs(&self) -> (Vec<&Document>, usize) {
        let content = self.window(self.active_window);
        (content.tabs, content.active_tab)
    }

    pub fn window(&self, id: WindowId) -> WindowContent<'_> {
        let window = &self.windows[&id];
        let is_active = id == self.active_window;
        let tab = &window.tabs[window.active];
        WindowContent {
            tabs: window
                .tabs
                .iter()
                .map(|tab| self.document_by_id(tab.doc))
                .collect(),
            active_tab: window.active,
            document: if is_active {
                &self.doc
            } else {
                self.document_by_id(tab.doc)
            },
            view: if is_active { &self.view } else { &tab.view },
        }
    }

    fn document_by_id(&self, id: DocumentId) -> &Document {
        if id == self.doc_id {
            &self.doc
        } else {
            &self.docs[&id]
        }
    }

    pub(super) fn documents(&self) -> impl Iterator<Item = (DocumentId, &Document)> {
        std::iter::once((self.doc_id, &self.doc))
            .chain(self.docs.iter().map(|(id, doc)| (*id, doc)))
    }

    /// The path of every open file.
    pub fn open_files(&self) -> Vec<PathBuf> {
        self.documents()
            .filter_map(|(_, doc)| doc.buffer().path().map(Path::to_path_buf))
            .collect()
    }

    /// The text of every open file with unsaved changes, by full path, for searching.
    pub fn unsaved_texts(&self) -> crate::find_in_files::OpenTexts {
        self.documents()
            .filter(|(_, doc)| doc.buffer().is_dirty())
            .filter_map(|(_, doc)| {
                let full = doc.buffer().path()?.canonicalize().ok()?;
                Some((full, doc.buffer().text()))
            })
            .collect()
    }

    /// The open document for `path`.
    pub fn open_document(&self, path: &Path) -> Option<&Document> {
        self.documents()
            .map(|(_, doc)| doc)
            .find(|doc| doc.is_file(path))
    }

    /// The open files at `path` or inside it (a folder), each as it was opened and its full
    /// path; asked before the file is moved or deleted, while the full path can be found.
    pub fn open_files_under(&self, path: &Path) -> Vec<(PathBuf, PathBuf)> {
        self.documents()
            .filter_map(|(_, doc)| {
                let own = doc.buffer.path()?;
                let full = own.canonicalize().unwrap_or_else(|_| own.to_path_buf());
                full.starts_with(path).then(|| (own.to_path_buf(), full))
            })
            .collect()
    }

    /// The open file `from` (as opened) was moved to `to`; its tabs follow, unsaved changes
    /// and all, coloured for its new name.
    pub fn rename_open_file(&mut self, from: &Path, to: &Path) {
        let documents = std::iter::once(&mut self.doc).chain(self.docs.values_mut());
        for doc in documents.filter(|doc| doc.buffer.path() == Some(from)) {
            let mut buffer = std::mem::take(&mut doc.buffer);
            buffer.set_path(to.to_path_buf());
            *doc = Document::new(buffer).0;
        }
    }

    /// The open file `path` (as opened) was deleted: its tabs close, unsaved changes and all.
    /// Focus stays where it was, unless that tab closed.
    pub fn close_open_file(&mut self, path: &Path) {
        let (window, doc) = (self.active_window, self.doc_id);
        while let Some((id, index)) = self.windows.iter().find_map(|(&id, window)| {
            let index = window
                .tabs
                .iter()
                .position(|tab| self.document_by_id(tab.doc).buffer.path() == Some(path))?;
            Some((id, index))
        }) {
            self.activate(id, index);
            self.close_tab(true);
        }
        let tab = self
            .windows
            .get(&window)
            .and_then(|window| window.tabs.iter().position(|tab| tab.doc == doc));
        if let Some(index) = tab {
            self.activate(window, index);
        }
    }

    /// Puts `changes` (line, new text) into the open document for `path` as one undo step,
    /// leaving it unsaved; false when `path` isn't open.
    pub fn replace_lines(&mut self, path: &Path, changes: &[(usize, String)]) -> bool {
        let is_active = self.doc.is_file(path);
        let doc = if is_active {
            &mut self.doc
        } else {
            match self.docs.values_mut().find(|doc| doc.is_file(path)) {
                Some(doc) => doc,
                None => return false,
            }
        };
        let line_count = doc.buffer.line_count();
        for (line, text) in changes.iter().filter(|(line, _)| *line < line_count) {
            let end = Position::new(*line, doc.buffer.line_len(*line));
            doc.buffer.remove(Position::new(*line, 0), end);
            doc.buffer.insert(Position::new(*line, 0), text);
        }
        let first = changes.first().map_or(0, |(line, _)| *line);
        doc.buffer.commit_change(Position::new(first, 0));
        doc.sync_syntax();
        if is_active {
            self.place_cursor(self.view.cursor.pos);
        }
        true
    }

    /// Files changed on disk (a checkout, a pull) come back in;
    /// those with unsaved edits are left alone. Returns how many came back.
    pub fn reload_changed_files(&mut self) -> usize {
        let active = self.doc.buffer.revision();
        let folder = self.undo_folder.clone();
        let mut read_again = Vec::new();
        let documents = std::iter::once((self.doc_id, &mut self.doc))
            .chain(self.docs.iter_mut().map(|(id, doc)| (*id, doc)));
        for (id, doc) in documents.filter(|(_, doc)| !doc.buffer.is_dirty()) {
            let Some(mut fresh) = doc.buffer.path().and_then(|path| Buffer::open(path).ok()) else {
                continue;
            };
            // the text of a file that went stays, to be saved again
            if !fresh.is_on_disk() {
                continue;
            }
            if let Some(folder) = &folder {
                fresh.keep_undo_in(folder);
            }
            if fresh.text() != doc.buffer.text() {
                *doc = Document::new(fresh).0;
                read_again.push(id);
            } else {
                doc.buffer.take_ending_of(fresh);
            }
        }
        // folds cover lines of the text that went, in every window
        for window in self.windows.values_mut() {
            for tab in &mut window.tabs {
                if read_again.contains(&tab.doc) {
                    tab.view.folds = Folds::default();
                }
            }
        }
        if self.doc.buffer.revision() != active {
            self.confirm_substitute = None;
            self.keep_view_on_text();
        }
        read_again.len()
    }

    /// Opens `buffer` in a new tab after the active one (or in place of a blank first buffer).
    pub fn open(&mut self, mut buffer: Buffer) {
        self.keep_undo(&mut buffer);
        let offer = self.recovery_offer_for(&buffer);
        let (doc, error) = Document::new(buffer);
        self.status = error;
        self.set_mode(Mode::Normal);
        let is_only_tab = self.windows[&self.active_window].tabs.len() == 1;
        if self.doc.is_blank() && is_only_tab && self.tab_count(self.doc_id) == 1 {
            self.doc = doc;
        } else {
            let id = self.new_id();
            self.docs.insert(id, doc);
            self.add_tab(id);
        }
        if let Some(path) = offer
            && !self.recovery_offers.contains(&path)
        {
            self.recovery_offers.push(path);
        }
    }

    /// `:e path`: the file's tab if the window has one, otherwise a new tab with it (sharing
    /// the document if another window has it open).
    pub fn open_file(&mut self, path: &Path) {
        let open = self
            .documents()
            .find(|(_, doc)| doc.is_file(path))
            .map(|(id, _)| id);
        if let Some(id) = open {
            if id != self.doc_id {
                self.record_jump();
            }
            self.show_document(id);
            return;
        }
        match Buffer::open(path) {
            Ok(buffer) => {
                let lines = counted(buffer.line_count(), "line");
                self.record_jump();
                self.open(buffer);
                self.status = self
                    .status
                    .take()
                    .or(Some(format!("\"{}\" {lines}", path.display())));
            }
            Err(error) => self.status = Some(format!("\"{}\": {error}", path.display())),
        }
    }

    /// The window's tab on document `id`, or a new tab on it when the window has none.
    pub(super) fn show_document(&mut self, id: DocumentId) {
        let window = &self.windows[&self.active_window];
        match window.tabs.iter().position(|tab| tab.doc == id) {
            Some(index) => self.activate(self.active_window, index),
            None => self.add_tab(id),
        }
    }

    /// Makes the tab at `index` (in tab order) the active one.
    pub fn switch_tab(&mut self, index: usize) {
        self.activate(self.active_window, index);
    }

    /// Shows tab `tab` of window `window`, and puts the cursor there.
    pub fn activate(&mut self, window: WindowId, tab: usize) {
        let Some(target) = self.windows.get(&window) else {
            return;
        };
        if tab >= target.tabs.len() || (window == self.active_window && tab == target.active) {
            return;
        }
        self.set_mode(Mode::Normal);
        self.check_in();
        self.active_window = window;
        self.windows.get_mut(&window).expect("checked above").active = tab;
        self.check_out();
    }

    /// Puts the focus on window `id`, as it was left.
    pub fn focus_window_id(&mut self, id: WindowId) {
        if let Some(window) = self.windows.get(&id) {
            self.activate(id, window.active);
        }
    }

    /// The next or previous tab of the active window, wrapping around.
    pub(super) fn cycle_tab(&mut self, forward: bool) {
        let window = &self.windows[&self.active_window];
        let count = window.tabs.len();
        let index = if forward {
            (window.active + 1) % count
        } else {
            (window.active + count - 1) % count
        };
        if index != window.active {
            self.record_jump();
        }
        self.switch_tab(index);
    }

    /// `<leader>bo`: closes every other tab of the window; those whose file has unsaved
    /// changes (and shows nowhere else) stay open.
    pub(super) fn close_other_tabs(&mut self) {
        let keep = self.doc_id;
        let (mut index, mut kept) = (0, 0);
        while let Some(tab) = self.windows[&self.active_window].tabs.get(index) {
            if tab.doc == keep {
                index += 1;
                continue;
            }
            self.switch_tab(index);
            let before = self.windows[&self.active_window].tabs.len();
            self.close_tab(false);
            if self.windows[&self.active_window].tabs.len() == before {
                kept += 1;
                index += 1;
            }
        }
        let tabs = &self.windows[&self.active_window].tabs;
        if let Some(at) = tabs.iter().position(|tab| tab.doc == keep) {
            self.switch_tab(at);
        }
        self.status =
            (kept > 0).then(|| format!("{} with unsaved changes kept open", counted(kept, "tab")));
    }

    /// `:bd`: closes the active tab; the tab to its right (or left) becomes active. A window
    /// left with no tabs closes, and the last tab of the last window leaves an empty buffer.
    pub(super) fn close_tab(&mut self, force: bool) {
        let id = self.doc_id;
        let is_last_view = self.tab_count(id) == 1;
        if is_last_view && self.doc.buffer.is_dirty() && !force {
            self.status = Some(format!(
                "E89: No write since last change for buffer \"{}\" (add ! to override)",
                self.doc.name()
            ));
            return;
        }
        self.set_mode(Mode::Normal);
        self.check_in();
        if is_last_view {
            self.docs.remove(&id);
        }
        let window = self.windows.get_mut(&self.active_window).expect("active");
        window.tabs.remove(window.active);
        window.active = window.active.min(window.tabs.len().saturating_sub(1));
        if window.tabs.is_empty() {
            if self.windows.len() > 1 {
                self.remove_active_window();
            } else {
                let blank = self.new_id();
                self.docs.insert(blank, Document::empty());
                let window = self.windows.get_mut(&self.active_window).expect("active");
                window.tabs.push(Tab {
                    doc: blank,
                    view: View::default(),
                });
                self.closed_last_tab = true;
            }
        }
        self.check_out();
    }

    /// `:vsplit` / `:split`: a new window beside (or below) this one, on the same file.
    pub(super) fn split(&mut self, vertical: bool) {
        self.set_mode(Mode::Normal);
        self.check_in();
        let window = &self.windows[&self.active_window];
        let tab = &window.tabs[window.active];
        let copy = Tab {
            doc: tab.doc,
            view: tab.view.clone(),
        };
        // the new window starts with this one's jumps, as in vim
        let jumps = window.jumps.clone();
        let id = self.new_id();
        self.windows.insert(
            id,
            Window {
                tabs: vec![copy],
                active: 0,
                jumps,
                alternate: None,
                left: None,
            },
        );
        self.layout.split(self.active_window, id, vertical);
        self.active_window = id;
        self.check_out();
    }

    /// `:vs path` / `:sp path`: a new window showing only that file, beside (or below).
    pub fn split_open(&mut self, vertical: bool, path: &Path) {
        self.split(vertical);
        let split_from = self.doc_id;
        self.open_file(path);
        if self.doc_id == split_from {
            return;
        }
        // the split's copy of the old tab goes; that file is still shown where it was
        let window = self.windows.get_mut(&self.active_window).expect("active");
        if let Some(index) = window.tabs.iter().position(|tab| tab.doc == split_from) {
            window.tabs.remove(index);
            if index < window.active {
                window.active -= 1;
            }
        }
    }

    /// `:close`: this window goes, its tabs moving to the window that takes focus, so
    /// no open file is lost. The last window stays.
    pub(super) fn close_window(&mut self) {
        if self.windows.len() == 1 {
            self.status = Some("E444: Cannot close last window".to_string());
            return;
        }
        self.set_mode(Mode::Normal);
        self.check_in();
        self.remove_active_window();
        self.check_out();
    }

    /// `:only`: every other window closes, their tabs joining this one's.
    pub(super) fn only(&mut self) {
        self.set_mode(Mode::Normal);
        self.check_in();
        let others: Vec<WindowId> = self
            .layout
            .windows()
            .into_iter()
            .filter(|&id| id != self.active_window)
            .collect();
        for id in others {
            let closing = self.windows.remove(&id).expect("in the layout");
            self.layout.remove(id);
            self.merge_tabs(closing);
        }
        self.check_out();
    }

    /// `<C-w>l`, `<C-l>` ...: the window in `direction`; false when there is none.
    pub fn focus_window(&mut self, direction: Direction) -> bool {
        let Some(id) = self
            .layout
            .neighbour(self.active_window, direction, LAYOUT_AREA)
        else {
            return false;
        };
        self.focus_window_id(id);
        true
    }

    /// `<C-w>x`: this window trades places with the next one; the focus stays where it was
    /// on screen, as in vim, so on the other window.
    pub(super) fn exchange_window(&mut self) {
        if self.windows.len() == 1 {
            return;
        }
        match self.layout.exchange(self.active_window) {
            Some(other) => self.focus_window_id(other),
            None => {
                self.status = Some("E443: Cannot exchange with a window that is split".to_string())
            }
        }
    }

    /// `<C-w>w`: the next window in layout order, wrapping around.
    pub(super) fn next_window(&mut self) {
        let order = self.layout.windows();
        let here = order
            .iter()
            .position(|&id| id == self.active_window)
            .unwrap_or(0);
        let next = order[(here + 1) % order.len()];
        self.focus_window_id(next);
    }

    /// `:wa`: every changed file that has a name.
    pub fn save_all(&mut self) {
        self.doc.buffer.commit_change(self.view.change_start);
        let mut failures = Vec::new();
        let mut written = 0;
        let documents = std::iter::once(&mut self.doc).chain(self.docs.values_mut());
        for doc in documents.filter(|doc| doc.buffer.is_dirty()) {
            match doc.save(false) {
                Ok(()) => written += 1,
                Err(error) => failures.push(format!("{}: {error}", doc.name())),
            }
        }
        self.status = Some(if failures.is_empty() {
            format!("{written} written")
        } else {
            format!("save failed: {}", failures.join(", "))
        });
    }

    /// Saves the open file `path` if it has unsaved changes, before git works on it; other
    /// files are left as they are. `force` writes over what another program changed.
    pub fn save_file(&mut self, path: &Path, force: bool) {
        if self.doc.is_file(path) {
            self.doc.buffer.commit_change(self.view.change_start);
        }
        let mut failures = Vec::new();
        let documents = std::iter::once(&mut self.doc).chain(self.docs.values_mut());
        for doc in documents.filter(|doc| doc.buffer.is_dirty() && doc.is_file(path)) {
            if let Err(error) = doc.save(force) {
                failures.push(format!("{}: {error}", doc.name()));
            }
        }
        if !failures.is_empty() {
            self.status = Some(format!("save failed: {}", failures.join(", ")));
        }
    }

    /// `:q`: closes this window while there are others (its tabs move on), else closes this
    /// file, so the editor stays open; only an empty editor quits. `force` drops changes.
    pub(super) fn quit(&mut self, force: bool) {
        let is_last_tab = self.windows[&self.active_window].tabs.len() == 1;
        if self.windows.len() > 1 {
            self.close_window();
        } else if is_last_tab && self.doc.is_blank() {
            self.quit_all(force);
        } else if self.doc.buffer.is_dirty() && self.tab_count(self.doc_id) == 1 && !force {
            self.status = Some("E37: No write since last change (add ! to override)".to_string());
        } else {
            self.close_tab(true);
        }
    }

    /// `:qa`: quits, unless a file has unsaved changes and `force` isn't given.
    pub(super) fn quit_all(&mut self, force: bool) {
        let unsaved = self.documents().find(|(_, doc)| doc.buffer.is_dirty());
        match unsaved {
            Some(_) if force => self.should_quit = true,
            Some((id, _)) if id == self.doc_id => {
                self.status =
                    Some("E37: No write since last change (add ! to override)".to_string());
            }
            Some((_, doc)) => {
                self.status = Some(format!(
                    "E162: No write since last change for buffer \"{}\"",
                    doc.name()
                ));
            }
            None => self.should_quit = true,
        }
    }

    /// `Ctrl+^`: the file this window showed before, in its tab (or a new one).
    pub(super) fn alternate_file(&mut self) {
        let alternate = self.windows[&self.active_window].alternate;
        match alternate.filter(|id| self.docs.contains_key(id)) {
            Some(id) => {
                self.record_jump();
                self.show_document(id);
            }
            None => self.status = Some("E23: No alternate file".to_string()),
        }
    }

    /// Puts the active document and view back with their window.
    fn check_in(&mut self) {
        // what was being changed is one change of this document, whichever comes next
        self.stop_asking();
        self.doc.buffer.commit_change(self.view.change_start);
        let edits = self.doc.sync_syntax();
        self.follow_edits(&edits);
        let window = self.windows.get_mut(&self.active_window).expect("active");
        window.left = Some(self.doc_id);
        window.tabs[window.active].view = self.view.clone();
        let doc = std::mem::replace(&mut self.doc, Document::empty());
        self.docs.insert(self.doc_id, doc);
    }

    /// Takes out the active window's active tab's document and view.
    fn check_out(&mut self) {
        let window = self.windows.get_mut(&self.active_window).expect("active");
        let shown = window.tabs[window.active].doc;
        if let Some(left) = window.left.take()
            && left != shown
        {
            window.alternate = Some(left);
        }
        let window = &self.windows[&self.active_window];
        let tab = &window.tabs[window.active];
        self.doc_id = tab.doc;
        self.view = tab.view.clone();
        self.doc = self
            .docs
            .remove(&tab.doc)
            .expect("every tab's document is open");
        // another window may have shortened the text since this view last looked
        self.place_cursor(self.view.cursor.pos);
    }

    /// A new tab after the active one in the active window, showing `doc`.
    fn add_tab(&mut self, doc: DocumentId) {
        self.check_in();
        let window = self.windows.get_mut(&self.active_window).expect("active");
        window.active += 1;
        window.tabs.insert(
            window.active,
            Tab {
                doc,
                view: View::default(),
            },
        );
        self.check_out();
    }

    /// Takes the active window out (checked in), focusing the one before it (or after).
    fn remove_active_window(&mut self) {
        let order = self.layout.windows();
        let here = order
            .iter()
            .position(|&id| id == self.active_window)
            .unwrap_or(0);
        let next = if here > 0 { order[here - 1] } else { order[1] };
        let closing = self.windows.remove(&self.active_window).expect("active");
        self.layout.remove(self.active_window);
        self.active_window = next;
        self.merge_tabs(closing);
    }

    /// `closing`'s tabs join the active window's, except for files it already shows.
    fn merge_tabs(&mut self, closing: Window) {
        let window = self.windows.get_mut(&self.active_window).expect("active");
        for tab in closing.tabs {
            if !window.tabs.iter().any(|kept| kept.doc == tab.doc) {
                window.tabs.push(tab);
            }
        }
    }

    /// How many tabs, in all windows, show document `id`.
    fn tab_count(&self, id: DocumentId) -> usize {
        self.windows
            .values()
            .flat_map(|window| &window.tabs)
            .filter(|tab| tab.doc == id)
            .count()
    }

    fn new_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::editor_after;

    fn names(window: &WindowContent) -> Vec<String> {
        window.tabs.iter().map(|doc| doc.name()).collect()
    }

    /// The windows left to right (top to bottom), and which one has focus.
    fn windows(editor: &Editor) -> (Vec<WindowId>, usize) {
        let order = editor.layout().windows();
        let focused = order
            .iter()
            .position(|&id| id == editor.active_window())
            .unwrap();
        (order, focused)
    }

    #[test]
    fn a_split_shows_the_same_text_in_both_windows() {
        let editor = editor_after(Buffer::from_text("one\ntwo"), "<C-w>vjx");
        let (order, focused) = windows(&editor);
        assert_eq!((order.len(), focused), (2, 1));
        assert!(matches!(
            editor.layout(),
            Layout::Split { vertical: true, .. }
        ));
        let left = editor.window(order[0]);
        assert_eq!(left.document.buffer().line(1).to_string(), "wo");
        assert_eq!(left.view.cursor(), Position::new(0, 0));

        let editor = editor_after(Buffer::from_text("a"), " -");
        assert!(matches!(
            editor.layout(),
            Layout::Split {
                vertical: false,
                ..
            }
        ));
        let editor = editor_after(Buffer::from_text("a"), ":vs<CR> |:sp<CR>");
        assert_eq!(editor.layout().windows().len(), 4);
    }

    #[test]
    fn focus_moves_between_windows_by_direction_and_in_turn() {
        for (keys, expected) in [
            ("<C-w>v", 1),
            ("<C-w>v<C-h>", 0),
            ("<C-w>v<C-w>h<C-l>", 1),
            ("<C-w>v<C-l>", 1),
            ("<C-w>v<C-w>w", 0),
            ("<C-w>s<C-k>", 0),
            ("<C-w>s<C-k><C-w>j", 1),
        ] {
            let editor = editor_after(Buffer::from_text("a"), keys);
            assert_eq!(windows(&editor).1, expected, "{keys}");
        }
    }

    #[test]
    fn closing_windows_and_quitting() {
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>c");
        assert_eq!(editor.layout().windows().len(), 1);
        let editor = editor_after(Buffer::from_text("a"), ":close<CR>");
        assert_eq!(editor.status(), Some("E444: Cannot close last window"));

        // :q closes a window while there are others; :qa quits
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v:q<CR>");
        assert_eq!(editor.layout().windows().len(), 1);
        assert!(!editor.should_quit());
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>v:qa<CR>");
        assert!(editor.should_quit());
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>v<C-w>o");
        assert_eq!(editor.layout().windows().len(), 1);
    }

    #[test]
    fn a_closed_window_hands_its_tabs_to_the_focused_one() {
        let dir = crate::testing::TempDir::new("unsplit");
        for name in ["a", "b", "c"] {
            std::fs::write(dir.join(name), format!("{name}\n")).unwrap();
        }
        let file = |name: &str| dir.join(name).display().to_string();
        // a | b, then c joins the left window
        let split = format!(":vs {}<CR><C-h>:e {}<CR>", file("b"), file("c"));
        let open = || Buffer::open(&dir.join("a")).unwrap();

        let editor = editor_after(open(), &split);
        let (order, _) = windows(&editor);
        assert_eq!(names(&editor.window(order[0])), ["a", "c"]);
        assert_eq!(names(&editor.window(order[1])), ["b"]);

        let editor = editor_after(open(), &format!("{split}<C-l> wd"));
        let (order, _) = windows(&editor);
        assert_eq!(order.len(), 1);
        assert_eq!(names(&editor.window(order[0])), ["a", "c", "b"]);
        assert_eq!(editor.document().name(), "c");

        let editor = editor_after(open(), &format!("{split}:only<CR>"));
        assert_eq!(editor.tabs().0.len(), 3);

        // splitting to the file already shown keeps it
        let editor = editor_after(open(), &format!(":vs {}<CR>", file("a")));
        assert_eq!(names(&editor.window(editor.active_window())), ["a"]);
    }

    #[test]
    fn window_sizes_change_by_keys_and_counts() {
        // 80 by 22 until drawn; the new window is the focused one, below or right
        let sizes = |editor: &Editor, vertical: bool| -> Vec<u16> {
            let arranged = editor.layout().arrange(editor.windows_area.get());
            let size = |area: Area| if vertical { area.width } else { area.height };
            arranged.iter().map(|&(_, area)| size(area)).collect()
        };
        for (keys, heights) in [
            ("<C-w>s3<C-w>+", [8, 14]),
            ("<C-w>s<C-w>-", [12, 10]),
            ("<C-w>s<C-Up>", [9, 13]),
            ("<C-w>s<C-Down>", [13, 9]),
            ("<C-w>s3<C-w>+<C-w>=", [11, 11]),
        ] {
            let editor = editor_after(Buffer::from_text("a"), keys);
            assert_eq!(sizes(&editor, false), heights, "{keys}");
        }
        for (keys, widths) in [
            ("<C-w>v<C-w>>", [39, 40]),
            ("<C-w>v2<C-w><lt>", [42, 37]),
            ("<C-w>v<C-Right>", [38, 41]),
            ("<C-w>v<C-Left>", [42, 37]),
        ] {
            let editor = editor_after(Buffer::from_text("a"), keys);
            assert_eq!(sizes(&editor, true), widths, "{keys}");
        }
        // one window: nothing to resize
        let editor = editor_after(Buffer::from_text("a"), "<C-w>+<C-Left>");
        assert_eq!(sizes(&editor, false), [22]);
    }

    #[test]
    fn window_keys_exchange_rotate_move_and_maximize_windows() {
        // two windows side by side, the focus on the right one
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>x");
        let (order, active) = windows(&editor);
        assert_eq!(order.len(), 2);
        assert_eq!(active, 1, "the focus stays on the right");
        let before = windows(&editor_after(Buffer::from_text("a"), "<C-w>v")).0;
        assert_eq!(order, [before[1], before[0]]);
        let rotated = windows(&editor_after(Buffer::from_text("a"), "<C-w>v<C-w>r")).0;
        assert_eq!(rotated, [before[1], before[0]]);
        let back = windows(&editor_after(Buffer::from_text("a"), "<C-w>v<C-w>r<C-w>R")).0;
        assert_eq!(back, before);
        // the window on the right goes to the top, as wide as all
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>v<C-w>K");
        let arranged = editor.layout().arrange(FIRST_AREA);
        assert_eq!(arranged[0].0, editor.active_window());
        assert_eq!(arranged[0].1.width, FIRST_AREA.width);
        // as tall as it can be: the others keep their least height
        let editor = editor_after(Buffer::from_text("a"), "<C-w>s<C-w>_");
        let arranged = editor.layout().arrange(FIRST_AREA);
        let active = arranged
            .iter()
            .find(|(id, _)| *id == editor.active_window());
        assert_eq!(active.unwrap().1.height, FIRST_AREA.height - 2);
        let editor = editor_after(Buffer::from_text("a"), "<C-w>v<C-w>s<C-w>h<C-w>x");
        assert!(editor.status().unwrap().starts_with("E443"));
    }

    #[test]
    fn ctrl_caret_goes_back_to_the_file_shown_before() {
        let dir = crate::testing::TempDir::new("alternate");
        for name in ["a", "b", "c"] {
            std::fs::write(dir.join(name), format!("{name}\n")).unwrap();
        }
        let open = |keys: &str| {
            let keys = keys.replace("DIR", &dir.display().to_string());
            editor_after(Buffer::open(&dir.join("a")).unwrap(), &keys)
        };
        let name = |editor: &Editor| editor.document().name();
        assert_eq!(name(&open(":e DIR/b<CR><C-^>")), "a");
        assert_eq!(name(&open(":e DIR/b<CR><C-^><C-^>")), "b");
        assert_eq!(name(&open(":e DIR/b<CR>:e DIR/c<CR>H<C-6>")), "c");
        let editor = open("<C-^>");
        assert_eq!(editor.status(), Some("E23: No alternate file"));
        let editor = open(":e DIR/b<CR>H:bd<CR><C-^>");
        assert_eq!(editor.status(), Some("E23: No alternate file"));
    }

    #[test]
    fn leader_bo_closes_the_other_tabs_but_not_unsaved_ones() {
        let dir = crate::testing::TempDir::new("close-others");
        for name in ["a", "b", "c"] {
            std::fs::write(dir.join(name), format!("{name}\n")).unwrap();
        }
        let keys = |keys: &str| keys.replace("DIR", &dir.display().to_string());
        let open = || Buffer::open(&dir.join("a")).unwrap();
        let editor = editor_after(open(), &keys(":e DIR/b<CR>:e DIR/c<CR>H bo"));
        let (order, _) = windows(&editor);
        assert_eq!(names(&editor.window(order[0])), ["b"]);
        assert_eq!(editor.status(), None);

        let editor = editor_after(open(), &keys("x:e! DIR/b<CR>:e DIR/c<CR> bo"));
        let (order, _) = windows(&editor);
        assert_eq!(names(&editor.window(order[0])), ["a", "c"]);
        assert_eq!(editor.document().name(), "c");
        assert_eq!(
            editor.status(),
            Some("1 tab with unsaved changes kept open")
        );
    }

    #[test]
    fn leader_bd_closes_the_tab_leader_fn_opens_a_new_file_and_leader_qq_quits() {
        let editor = editor_after(Buffer::from_text("a"), " fn");
        let (order, _) = windows(&editor);
        assert_eq!(editor.window(order[0]).tabs.len(), 2);
        assert_eq!(editor.buffer().text(), "");
        let editor = editor_after(Buffer::from_text("a"), " fn bd");
        let (order, _) = windows(&editor);
        assert_eq!(editor.window(order[0]).tabs.len(), 1);
        assert_eq!(editor.buffer().text(), "a");
        assert!(editor_after(Buffer::from_text("a"), " qq").should_quit());
        assert!(!editor_after(Buffer::from_text("a"), "x qq").should_quit());
    }

    #[test]
    fn a_file_shown_in_another_window_closes_without_asking() {
        let editor = editor_after(Buffer::from_text("a"), "x<C-w>v:bd<CR>");
        assert_eq!(editor.status(), None);
        assert_eq!(editor.layout().windows().len(), 1);
        assert!(editor.buffer().is_dirty());
    }

    #[test]
    fn the_cursor_stays_in_text_another_window_shortened() {
        let editor = editor_after(Buffer::from_text("a\nb\nc"), "G<C-w>vggdG<C-h>");
        assert_eq!(editor.cursor().pos, Position::new(0, 0));
    }

    #[test]
    fn another_tab_ends_an_insert_session_as_one_change() {
        let mut editor = editor_after(Buffer::from_text("one"), ":enew<CR>ib<Esc>H");
        let mut editor = {
            editor.set_mode(Mode::Insert);
            editor.apply(&crate::action::Action::InsertChar('x'));
            editor
        };
        editor.switch_tab(1);
        assert!(
            !editor
                .docs
                .values()
                .any(|doc| doc.buffer.has_uncommitted_edits())
        );
        editor.switch_tab(0);
        editor.apply(&crate::action::Action::Undo);
        assert_eq!(editor.buffer().text(), "one");
    }

    #[test]
    fn another_tab_ends_a_substitute_that_asks() {
        let mut editor = editor_after(
            Buffer::from_text("a\na\na a"),
            ":enew<CR>ib<Esc>H:%s/a/x/gc<CR>y",
        );
        assert!(editor.is_confirming_substitute());
        editor.switch_tab(1);
        assert!(!editor.is_confirming_substitute());
        assert_eq!(editor.buffer().text(), "b");
        editor.switch_tab(0);
        assert_eq!(editor.buffer().text(), "x\na\na a");
        editor.apply(&crate::action::Action::Undo);
        assert_eq!(editor.buffer().text(), "a\na\na a");
    }

    #[test]
    fn a_file_read_again_opens_its_folds_in_every_window() {
        let dir = crate::testing::TempDir::new("reload-folds");
        let file = dir.join("a.txt");
        std::fs::write(&file, "a\n  b\n  c\nd\n").unwrap();
        let mut editor = editor_after(Buffer::open(&file).unwrap(), "<C-w>vzM<C-h>");
        let folded = |editor: &Editor| {
            editor
                .windows
                .values()
                .flat_map(|window| &window.tabs)
                .any(|tab| tab.view.folds != crate::editor::Folds::default())
        };
        assert!(folded(&editor));
        std::fs::write(&file, "x\n").unwrap();
        assert_eq!(editor.reload_changed_files(), 1);
        assert!(!folded(&editor));
    }

    #[test]
    fn a_file_read_again_ends_a_substitute_that_asks() {
        let dir = crate::testing::TempDir::new("reload-asking");
        let file = dir.join("a.txt");
        std::fs::write(&file, "b\nb\na\n").unwrap();
        let mut editor = editor_after(Buffer::open(&file).unwrap(), ":%s/a/x/c<CR>");
        std::fs::write(&file, "x\n").unwrap();
        editor.reload_changed_files();
        assert!(!editor.is_confirming_substitute());
    }
}
