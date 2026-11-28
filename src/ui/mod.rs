//! The presentation layer.
//!
//! The agent decides *what happened*; this module decides how it looks and how the
//! user's input is read. Swapping [`Ui`] replaces the whole front end without
//! touching the agent loop.

pub mod console;
mod prompt;
mod spinner;

use crate::{Json, Result};

pub use console::{Console, fmt_cost, fmt_tokens};
pub use spinner::Spinner;

/// What the message log shows, derived from the agent configuration.
pub struct MessageView {
    pub show_observations: bool,
    pub show_tool_calls: bool,
    pub preview_lines: usize,
}

/// One row of a numbered picker.
pub struct PickerRow {
    pub label: String,
    pub detail: Option<String>,
    pub current: bool,
}

/// Everything the status footer shows, unformatted.
pub struct Footer {
    pub label: String,
    pub step: u64,
    pub step_limit: u64,
    pub elapsed_seconds: u64,
    pub cost: f64,
    pub context_tokens: u64,
    pub context_window: u64,
    pub prompt_tokens: u64,
    pub cached_tokens: u64,
    pub cache_write_tokens: u64,
    pub messages: usize,
}

/// Screen tone for a one-line notice.
#[derive(Clone, Copy)]
pub enum Tone {
    Plain,
    Dim,
    Success,
    Warning,
    Error,
    Accent,
}

/// The front end the agent talks to.
pub trait Ui {
    /// Separator between steps.
    fn rule(&mut self);

    /// Render newly added conversation messages.
    fn messages(&mut self, messages: &[Json], view: &MessageView);

    /// Render the status footer, skipping repeats.
    fn footer(&mut self, footer: &Footer);

    /// A one-line notice.
    fn line(&mut self, tone: Tone, text: &str);

    /// Read one line. Ctrl+C interrupts the turn, Ctrl+D is end of input.
    fn read_line(&mut self, prompt: &str) -> Result<String>;

    /// Read until a single `.` line.
    fn read_multiline(&mut self, hint: &str) -> Result<String> {
        self.line(Tone::Dim, hint);
        let mut lines = Vec::new();
        loop {
            let line = self.read_line("")?;
            if line == "." {
                break;
            }
            lines.push(line);
        }
        Ok(lines.join("\n"))
    }

    /// Show numbered rows and return the raw answer, or `None` when it is empty.
    fn picker(&mut self, title: &str, rows: &[PickerRow], prompt: &str) -> Result<Option<String>>;

    /// Show the commands an action is about to run.
    fn actions(&mut self, commands: &[String]);

    /// Progress indicator for a blocking call.
    fn spinner(&self, label: &str) -> Spinner;
}
