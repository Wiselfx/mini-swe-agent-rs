use crate::style;
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Spinner on stdout while waiting for a model reply. A no-op without a terminal.
pub struct Spinner {
    stop: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    pub fn start(label: &str) -> Self {
        if !style::supports_progress() {
            return Self::noop();
        }
        const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let label = label.to_owned();
        let handle = thread::spawn(move || {
            let started = Instant::now();
            let mut frame = 0;
            while !flag.load(Ordering::Relaxed) {
                let seconds = started.elapsed().as_secs();
                let mut out = std::io::stdout();
                let _ = write!(
                    out,
                    "\r\x1b[2K{} {}",
                    style::dim(FRAMES[frame % FRAMES.len()]),
                    style::dim(&label)
                );
                if seconds > 0 {
                    let _ = write!(out, " {}", style::dim(format!("({seconds}s)")));
                }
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

    pub fn noop() -> Self {
        Self {
            stop: None,
            handle: None,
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
