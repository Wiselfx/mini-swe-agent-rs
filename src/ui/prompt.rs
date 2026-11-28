use crate::{
    Result,
    error::{ErrorKind, MiniError, value_error},
    run::global_config_dir,
};
use rustyline::{
    Editor, Helper,
    completion::{Completer, Pair},
    error::ReadlineError,
    highlight::Highlighter,
    hint::Hinter,
    history::FileHistory,
    validate::Validator,
};
use serde_json::json;
use std::{io::IsTerminal, path::PathBuf};

/// Slash commands offered on Tab, with the short description shown next to them.
const COMMANDS: [(&str, &str); 8] = [
    ("/h", "show available commands"),
    ("/m", "multiline comment"),
    ("/e", "cycle or set the thinking level"),
    ("/model", "pick another model profile"),
    ("/compact", "compact before the next model call"),
    ("/y", "yolo mode: run commands without confirmation"),
    ("/c", "confirmation mode"),
    ("/u", "human mode: type the commands yourself"),
];

type LineEditorImpl = Editor<SlashCompleter, FileHistory>;

/// Tab completion and inline hints for the interactive commands.
struct SlashCompleter;

impl Completer for SlashCompleter {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        _pos: usize,
        _ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Self::Candidate>)> {
        if !line.starts_with('/') {
            return Ok((0, Vec::new()));
        }
        let matches = COMMANDS
            .iter()
            .filter(|(command, _)| command.starts_with(line))
            .map(|(command, help)| Pair {
                display: format!("{command}  {help}"),
                replacement: (*command).to_owned(),
            })
            .collect();
        Ok((0, matches))
    }
}

impl Hinter for SlashCompleter {
    type Hint = String;
}

impl Highlighter for SlashCompleter {}
impl Validator for SlashCompleter {}
impl Helper for SlashCompleter {}

/// Line editor with persistent history, falling back to plain stdin without a terminal.
pub struct LineEditor {
    editor: Option<LineEditorImpl>,
    history: PathBuf,
    enabled: bool,
    failed: bool,
}

impl LineEditor {
    pub fn new() -> Self {
        Self {
            editor: None,
            history: global_config_dir().join("interactive_history.txt"),
            enabled: std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
            failed: false,
        }
    }

    pub fn read(&mut self, prompt: &str) -> Result<String> {
        let history = self.history.clone();
        if let Some(editor) = self.editor() {
            let line = match editor.readline(prompt) {
                Ok(line) => line,
                Err(ReadlineError::Interrupted) => return Err(interrupted()),
                Err(ReadlineError::Eof) => return Err(value_error("EOF while reading input")),
                Err(error) => return Err(value_error(error)),
            };
            let _ = editor.save_history(&history);
            return Ok(line);
        }
        self.read_plain(prompt)
    }

    fn editor(&mut self) -> Option<&mut LineEditorImpl> {
        if !self.enabled || self.failed {
            return None;
        }
        if self.editor.is_none() {
            let config = rustyline::Config::builder().auto_add_history(true).build();
            match LineEditorImpl::with_history(config, FileHistory::new()) {
                Ok(mut editor) => {
                    editor.set_helper(Some(SlashCompleter));
                    let _ = editor.load_history(&self.history);
                    self.editor = Some(editor);
                }
                Err(_) => self.failed = true,
            }
        }
        self.editor.as_mut()
    }

    fn read_plain(&mut self, prompt: &str) -> Result<String> {
        print!("{prompt}");
        std::io::Write::flush(&mut std::io::stdout())?;
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line)? == 0 {
            return Err(value_error("EOF while reading input"));
        }
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }
}

impl Default for LineEditor {
    fn default() -> Self {
        Self::new()
    }
}

/// Ctrl+C hands the turn back to the user instead of killing the run.
fn interrupted() -> MiniError {
    MiniError::new(
        ErrorKind::UserInterruption,
        json!({
            "role": "user",
            "content": "Interrupted by user: Temporary interruption caught.",
            "extra": {"interrupt_type": "UserInterruption"}
        }),
    )
}
