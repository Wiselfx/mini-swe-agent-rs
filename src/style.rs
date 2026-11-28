//! ANSI styling for the interactive terminal, mirroring the Python port's Rich output.

use std::{
    fmt::Display,
    io::{IsTerminal, Write},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("NO_COLOR").map_or(true, |v| v.is_empty())
            && std::env::var("TERM").map_or(true, |v| v != "dumb")
            && std::io::stdout().is_terminal()
    })
}

pub fn paint(text: impl Display, codes: &str) -> String {
    if enabled() {
        format!("\x1b[{codes}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

pub fn bold(text: impl Display) -> String {
    paint(text, "1")
}
pub fn dim(text: impl Display) -> String {
    paint(text, "2")
}
pub fn italic(text: impl Display) -> String {
    paint(text, "3")
}
pub fn dim_italic(text: impl Display) -> String {
    paint(text, "2;3")
}
pub fn red(text: impl Display) -> String {
    paint(text, "31")
}
pub fn green(text: impl Display) -> String {
    paint(text, "32")
}
pub fn yellow(text: impl Display) -> String {
    paint(text, "33")
}
pub fn cyan(text: impl Display) -> String {
    paint(text, "36")
}
pub fn bold_red(text: impl Display) -> String {
    paint(text, "1;31")
}
pub fn bold_green(text: impl Display) -> String {
    paint(text, "1;32")
}
pub fn bold_yellow(text: impl Display) -> String {
    paint(text, "1;33")
}

/// Terminal width in columns, following the Python port's fallback for redirected output.
pub fn width() -> usize {
    match crossterm::terminal::size() {
        Ok((width, _)) if width >= 20 => width as usize,
        _ => 80,
    }
}

pub fn rule() -> String {
    dim("─".repeat(width()))
}

/// Whether progress lines can repaint in place on a terminal.
pub fn supports_progress() -> bool {
    enabled()
}

/// Indent every line of a multi-line block, for command previews.
pub fn indent(text: &str, prefix: &str) -> String {
    text.lines()
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Spinner on stdout while waiting for a model reply. A no-op without a terminal.
pub struct Spinner {
    stop: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    pub fn start(label: &str) -> Self {
        if !enabled() {
            return Self {
                stop: None,
                handle: None,
            };
        }
        const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let label = label.to_owned();
        let handle = thread::spawn(move || {
            let mut frame = 0;
            while !flag.load(Ordering::Relaxed) {
                let mut out = std::io::stdout();
                let _ = write!(
                    out,
                    "\r\x1b[2K{} {}",
                    dim(FRAMES[frame % FRAMES.len()]),
                    dim(&label)
                );
                let _ = out.flush();
                frame += 1;
                thread::sleep(Duration::from_millis(90));
            }
            let mut out = std::io::stdout();
            let _ = write!(out, "\r\x1b[2K\r");
            let _ = out.flush();
        });
        Self {
            stop: Some(stop),
            handle: Some(handle),
        }
    }

    pub fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.stop();
    }
}
