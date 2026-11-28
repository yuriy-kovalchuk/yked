//! The system clipboard, through the platform's command-line tools (no extra dependencies).

use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::vim::register::Clipboard;

pub struct SystemClipboard;

impl Clipboard for SystemClipboard {
    fn get(&self) -> io::Result<String> {
        let (program, args) = paste_command();
        let output = Command::new(program)
            .args(args)
            .stderr(Stdio::null())
            .output()
            .map_err(|error| missing_tool(program, error))?;
        if !output.status.success() {
            return Err(io::Error::other(format!("{program} failed")));
        }
        String::from_utf8(output.stdout).map_err(io::Error::other)
    }

    fn set(&mut self, text: &str) -> io::Result<()> {
        let (program, args) = copy_command();
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| missing_tool(program, error))?;
        child
            .stdin
            .take()
            .expect("stdin is piped")
            .write_all(text.as_bytes())?;
        if !child.wait()?.success() {
            return Err(io::Error::other(format!("{program} failed")));
        }
        Ok(())
    }
}

fn missing_tool(program: &str, error: io::Error) -> io::Error {
    io::Error::other(format!("can't run {program}: {error}"))
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn copy_command() -> (&'static str, &'static [&'static str]) {
    if cfg!(target_os = "macos") {
        ("pbcopy", &[])
    } else if is_wayland() {
        ("wl-copy", &[])
    } else {
        ("xclip", &["-selection", "clipboard"])
    }
}

fn paste_command() -> (&'static str, &'static [&'static str]) {
    if cfg!(target_os = "macos") {
        ("pbpaste", &[])
    } else if is_wayland() {
        ("wl-paste", &["--no-newline"])
    } else {
        ("xclip", &["-selection", "clipboard", "-o"])
    }
}
