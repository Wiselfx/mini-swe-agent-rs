use super::prompt::LineEditor;
use super::{Footer, MessageView, PickerRow, Spinner, Tone, Ui};
use crate::{
    Json, Result,
    content::{get_content_string, message_extra, message_role},
    style,
};
use serde_json::Value;

/// Terminal front end: ANSI output plus a line editor with history.
pub struct Console {
    editor: LineEditor,
    last_footer: Option<(Vec<String>, usize)>,
}

impl Console {
    pub fn new() -> Self {
        Self {
            editor: LineEditor::new(),
            last_footer: None,
        }
    }
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui for Console {
    fn rule(&mut self) {
        println!("{}", style::rule());
    }

    fn messages(&mut self, messages: &[Json], view: &MessageView) {
        for message in messages {
            let role = message_role(message);
            let content = get_content_string(message);
            match role {
                "tool" => {
                    if view.show_observations {
                        print!("\n{}:\n", style::bold_green("Tool"));
                        if !content.trim().is_empty() {
                            println!("{content}");
                        }
                    } else {
                        observation(message, view.preview_lines);
                    }
                }
                "assistant" => {
                    print!("\n{}:\n", style::bold_red("mini-swe-agent"));
                    let reasoning = message_reasoning(message);
                    if !reasoning.is_empty() {
                        println!("{}", style::dim_italic(reasoning));
                    }
                    if !view.show_observations {
                        // Reply text, then an explicit "tool + command" line instead of the raw block
                        let text = message_text(message);
                        if !text.is_empty() {
                            println!("{text}");
                        }
                        if view.show_tool_calls {
                            tool_calls(message);
                        }
                        continue;
                    }
                    if !content.trim().is_empty() {
                        println!("{content}");
                    }
                }
                _ => {
                    print!("\n{}:\n", style::bold_green(capitalize(role)));
                    if !content.trim().is_empty() {
                        println!("{content}");
                    }
                }
            }
        }
    }

    fn footer(&mut self, footer: &Footer) {
        let step = if footer.step_limit > 0 {
            format!("step {}/{}", footer.step, footer.step_limit)
        } else {
            format!("step {}", footer.step)
        };
        let mut segments = vec![footer.label.clone(), step, fmt_cost(footer.cost)];
        if footer.elapsed_seconds > 0 {
            segments.push(fmt_duration(footer.elapsed_seconds));
        }
        if footer.context_tokens > 0 {
            segments.push(if footer.context_window > 0 {
                format!(
                    "ctx {}/{} {:.0}%",
                    fmt_tokens(footer.context_tokens as usize),
                    fmt_tokens(footer.context_window as usize),
                    100.0 * footer.context_tokens as f64 / footer.context_window as f64
                )
            } else {
                format!("ctx {}", fmt_tokens(footer.context_tokens as usize))
            });
        }
        if footer.prompt_tokens > 0 {
            // reads and writes are one fact, and wrapping between them leaves an
            // orphaned "400 written" on its own line
            let mut cache = format!(
                "cache {} read, {:.0}% hit",
                fmt_tokens(footer.cached_tokens as usize),
                100.0 * footer.cached_tokens as f64 / footer.prompt_tokens as f64
            );
            if footer.cache_write_tokens > 0 {
                cache.push_str(&format!(
                    ", {} written",
                    fmt_tokens(footer.cache_write_tokens as usize)
                ));
            }
            segments.push(cache);
        }
        let signature = (segments.clone(), footer.messages);
        if self.last_footer.as_ref() == Some(&signature) {
            return;
        }
        self.last_footer = Some(signature);
        for line in wrap_segments(&segments, style::width()) {
            println!("{}", style::dim(line));
        }
    }

    fn line(&mut self, tone: Tone, text: &str) {
        for line in wrap(text, style::width().saturating_sub(1)) {
            println!("{}", tone.paint(&line));
        }
    }

    fn read_line(&mut self, prompt: &str) -> Result<String> {
        self.editor.read(prompt)
    }

    fn picker(&mut self, title: &str, rows: &[PickerRow], prompt: &str) -> Result<Option<String>> {
        let column = rows
            .iter()
            .filter(|row| row.detail.is_some())
            .map(|row| row.label.chars().count())
            .max()
            .unwrap_or(0)
            + 2;
        let room = style::width().saturating_sub(column + 12).max(16);
        println!("{title}");
        for (index, row) in rows.iter().enumerate() {
            let detail = row
                .detail
                .as_deref()
                .filter(|detail| !detail.trim().is_empty())
                .map(|detail| format!(" {}", style::dim(shorten(detail, room))))
                .unwrap_or_default();
            let label = if row.current {
                style::bold(&row.label)
            } else {
                row.label.clone()
            };
            let padding = if detail.is_empty() {
                String::new()
            } else {
                " ".repeat(column.saturating_sub(row.label.chars().count()))
            };
            let current = if row.current {
                format!(" {}", style::dim("(current)"))
            } else {
                String::new()
            };
            println!(
                "{}. {label}{padding}{detail}{current}",
                style::dim(index + 1)
            );
        }
        let answer = self.editor.read(prompt)?;
        Ok(Some(answer).filter(|answer| !answer.trim().is_empty()))
    }

    fn actions(&mut self, commands: &[String]) {
        let noun = if commands.len() == 1 {
            "action"
        } else {
            "actions"
        };
        println!(
            "\n{}",
            style::bold_yellow(format!("Agent wants to run {} {noun}:", commands.len()))
        );
        for command in commands {
            if command.trim().contains('\n') {
                println!("{}", style::cyan(style::indent(command.trim_end(), "  ")));
            } else {
                println!("  {}", style::cyan(command));
            }
        }
    }

    fn spinner(&self, label: &str) -> Spinner {
        Spinner::start(label)
    }
}

impl Tone {
    fn paint(self, text: &str) -> String {
        match self {
            Tone::Plain => text.to_owned(),
            Tone::Dim => style::dim(text),
            Tone::Success => style::bold_green(text),
            Tone::Warning => style::bold_yellow(text),
            Tone::Error => style::bold_red(text),
            Tone::Accent => style::cyan(text),
        }
    }
}

/// The reply text alone, without tool calls folded in (unlike `get_content_string`).
fn message_text(message: &Json) -> String {
    match message.get("content") {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Array(items)) => items
            .iter()
            .filter(|item| {
                item.get("type")
                    .and_then(Value::as_str)
                    .is_none_or(|kind| kind == "text")
            })
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
            .trim()
            .to_owned(),
        _ => String::new(),
    }
}

/// The model's thinking, from whichever field the provider used.
fn message_reasoning(message: &Json) -> String {
    for key in ["reasoning_content", "reasoning", "thinking"] {
        let text = match message.get(key) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| {
                    item.get("thinking")
                        .or_else(|| item.get("text"))
                        .and_then(Value::as_str)
                })
                .collect::<String>(),
            Some(Value::Object(object)) => object
                .get("text")
                .or_else(|| object.get("content"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            _ => String::new(),
        };
        if !text.trim().is_empty() {
            return text.trim().to_owned();
        }
    }
    String::new()
}

fn tool_calls(message: &Json) {
    for action in message
        .pointer("/extra/actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let command = action.get("command").and_then(Value::as_str).unwrap_or("");
        if command.trim().contains('\n') {
            println!("{} {}", style::cyan("bash"), style::dim("($)"));
            println!("{}", style::dim(style::indent(command.trim_end(), "  ")));
        } else {
            println!("{} {} {command}", style::cyan("bash"), style::dim("($)"));
        }
    }
}

fn observation(message: &Json, preview_lines: usize) {
    let extra = message_extra(message);
    match extra.get("returncode").and_then(Value::as_i64) {
        Some(0) => println!("{}", style::dim("↳ exit 0")),
        Some(code) if code != -1 => {
            println!("{}{}", style::dim("↳ "), style::red(format!("exit {code}")))
        }
        _ => println!("{}", style::dim("↳ not executed")),
    }
    let output = extra
        .get("raw_output")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| get_content_string(message));
    if output.trim().is_empty() {
        return;
    }
    let limit = preview_lines.max(1);
    let width = style::width().saturating_sub(2).clamp(20, 200);
    let lines = output
        .trim_matches('\n')
        .lines()
        .map(|line| shorten(line, width))
        .collect::<Vec<_>>();
    if lines.len() <= 2 * limit {
        for line in &lines {
            println!("  {line}");
        }
        return;
    }
    for line in &lines[..limit] {
        println!("  {line}");
    }
    println!(
        "{}",
        style::dim(format!("  … {} lines elided …", lines.len() - 2 * limit))
    );
    for line in &lines[lines.len() - limit..] {
        println!("  {line}");
    }
}

/// Break on separators rather than mid-phrase, so a narrow terminal gets extra
/// footer lines instead of a ragged wrap.
fn wrap_segments(segments: &[String], width: usize) -> Vec<String> {
    const SEPARATOR: &str = "  │  ";
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for segment in segments {
        let width_of = |text: &str| text.chars().count();
        if current.is_empty() {
            current = shorten(segment, width);
        } else if width_of(&current) + SEPARATOR.len() + width_of(segment) <= width {
            current.push_str(SEPARATOR);
            current.push_str(segment);
        } else {
            lines.push(std::mem::take(&mut current));
            current = shorten(segment, width);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Word wrap with a hanging indent, so long notices read as blocks instead of
/// running off the edge of the terminal.
fn wrap(text: &str, width: usize) -> Vec<String> {
    const INDENT: usize = 2;
    let width = width.max(INDENT + 20);
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let mut current = String::new();
        for word in line.split_whitespace() {
            let step = word.chars().count() + usize::from(!current.is_empty());
            if !current.is_empty() && INDENT + current.chars().count() + step > width {
                lines.push(current.clone());
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push(current);
    }
    lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            if index == 0 || line.is_empty() {
                line
            } else {
                format!("{}{line}", " ".repeat(INDENT))
            }
        })
        .collect()
}

/// Keep one pathological line (a minified bundle, a huge JSON blob) from filling the screen.
fn shorten(line: &str, limit: usize) -> String {
    if line.chars().count() <= limit {
        return line.to_owned();
    }
    let mut short = line
        .chars()
        .take(limit.saturating_sub(1))
        .collect::<String>();
    short.push('…');
    short
}

/// `role.capitalize()`, as the Python port prints it.
fn capitalize(role: &str) -> String {
    let mut chars = role.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub fn fmt_cost(cost: f64) -> String {
    if cost == 0.0 {
        "$0.00".into()
    } else if cost < 0.01 {
        format!("${cost:.6}")
    } else if cost < 1.0 {
        format!("${cost:.4}")
    } else {
        format!("${cost:.2}")
    }
}

pub fn fmt_duration(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m{:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h{:02}m", seconds / 3600, seconds / 60 % 60)
    }
}

pub fn fmt_tokens(count: usize) -> String {
    if count >= 1_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else if count >= 1_000 {
        format!("{:.1}k", count as f64 / 1000.0)
    } else {
        count.to_string()
    }
}
