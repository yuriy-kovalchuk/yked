//! Following links: a page, a file, the web.

use std::path::{Path, PathBuf};

use super::Session;

impl Session {
    /// The link at a Markdown preview's cursor: a heading on the page (`#usage`), a web
    /// page (opened in the browser), or a file beside this one (opened in a tab). `is_asked`:
    /// typed as `gx`, so having no link there is worth saying.
    pub(super) fn follow_link(&mut self, is_asked: bool) {
        let Some(target) = self.editor.preview_link() else {
            if is_asked {
                self.editor
                    .show_message("No link at the cursor".to_string());
            }
            return;
        };
        if let Some(anchor) = target.strip_prefix('#') {
            if !self.editor.preview_go_to_anchor(anchor) {
                self.editor
                    .show_message(format!("No heading #{anchor} on this page"));
            }
            return;
        }
        if target.contains("://") || target.contains(':') && !target.contains('/') {
            // only web pages and mail go to the system; other schemes start other programs
            let lower = target.to_lowercase();
            let is_web = ["http://", "https://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme));
            if !is_web {
                self.editor.show_message(format!(
                    "Not opened: {target} (only http, https and mailto links open)"
                ));
                return;
            }
            self.ask_to_open(target);
            return;
        }
        // a file, from this one's folder; what follows # is a heading in it; a wikilink
        // (`[[Other Page]]`) names a Markdown file without its extension
        let (file, heading) = match target.split_once('#') {
            Some((file, heading)) => (file, Some(heading)),
            None => (target.as_str(), None),
        };
        let folder = self
            .editor
            .buffer()
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mut path = folder.join(file);
        if !path.is_file() && path.extension().is_none() {
            path.as_mut_os_string().push(".md");
        }
        if !path.is_file() {
            self.editor.show_message(format!("No file {file}"));
            return;
        }
        // a link can name any path (`/etc/passwd`, `../../x`): only the project's files open
        let root = self.project_root().canonicalize();
        let inside = path
            .canonicalize()
            .ok()
            .filter(|full| root.as_ref().is_ok_and(|root| full.starts_with(root)));
        let Some(full) = inside else {
            self.editor
                .show_message(format!("Not opened: {file} is outside the project"));
            return;
        };
        self.editor.open_file(&full);
        if let Some(heading) = heading {
            self.editor.preview_at_anchor(heading);
        }
    }

    /// `gx`: the web address under the cursor, in the browser.
    pub(super) fn open_url_under_cursor(&mut self) {
        let word = self.editor.text_under_cursor(|c| !c.is_whitespace());
        let url = word.as_deref().map(|word| {
            word.trim_start_matches(['(', '[', '<', '{', '"', '\'', '`'])
                .trim_end_matches([')', ']', '>', '}', '"', '\'', '`', '.', ',', ';', ':'])
        });
        let is_web = |url: &str| {
            let lower = url.to_lowercase();
            ["http://", "https://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme))
        };
        let Some(url) = url.filter(|url| is_web(url)) else {
            self.editor
                .show_message("No web address under the cursor".to_string());
            return;
        };
        self.ask_to_open(url.to_string());
    }

    /// Asks before a link leaves yked for the browser: the next key `y` opens it.
    fn ask_to_open(&mut self, url: String) {
        self.pending_url = Some(url.clone());
        self.editor
            .show_message(format!("Open {url}? (y or n, any other key declines)"));
    }

    /// `gf`: the file named under the cursor, found from this file's folder or the
    /// project's, as vim's 'path' (`.,,`) does.
    pub(super) fn open_file_under_cursor(&mut self) {
        // vim's 'isfname'
        let is_part = |c: char| c.is_alphanumeric() || "/.-_+,#$%~=".contains(c);
        let Some(name) = self.editor.text_under_cursor(is_part) else {
            self.editor
                .show_message("E446: No file name under cursor".to_string());
            return;
        };
        let name = name.trim_end_matches(['.', ',']);
        let named = match name.strip_prefix("~/") {
            Some(rest) => std::env::var_os("HOME").map_or_else(
                || PathBuf::from(name),
                |home| PathBuf::from(home).join(rest),
            ),
            None => PathBuf::from(name),
        };
        let folder = self
            .editor
            .buffer()
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let found = folder
            .into_iter()
            .chain([self.project_root()])
            .map(|folder| folder.join(&named))
            .find(|path| path.is_file());
        match found {
            Some(path) => self.editor.open_file(&path),
            None => self
                .editor
                .show_message(format!("E447: Can't find file \"{name}\" in path")),
        }
    }
}

/// Opens `url` with the system's opener (`open` on macOS, `xdg-open` elsewhere), without
/// waiting for it.
pub(super) fn open_in_browser(url: &str) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(program)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    // reaped when it ends, so it doesn't linger
    std::thread::spawn(move || child.wait());
    Ok(())
}
