use super::config;
use crate::Result;
use crate::run::global_config_dir;
use crate::style;
use std::path::{Path, PathBuf};

pub fn cwd_dir() -> PathBuf {
    let slug = std::env::current_dir()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    global_config_dir().join("sessions").join(slug)
}

pub fn list_sessions() -> Vec<PathBuf> {
    let root = global_config_dir().join("sessions");
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let here = cwd_dir();
    let mut paths = entries
        .filter_map(|e| e.ok())
        .flat_map(|e| {
            std::fs::read_dir(e.path())
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
        })
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some("json")
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(".traj.json"))
        })
        .collect::<Vec<_>>();
    // Current directory first, each group most recently active first
    let key = |path: &PathBuf| {
        (
            path.parent() != Some(here.as_path()),
            std::cmp::Reverse(modified(path)),
        )
    };
    paths.sort_by_key(key);
    paths
}

fn modified(path: &Path) -> i64 {
    path.metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

fn ago(path: &Path) -> String {
    let seconds = chrono::Utc::now().timestamp() - modified(path);
    for (unit, size) in [("d", 86_400), ("h", 3_600), ("m", 60)] {
        if seconds >= size {
            return format!("{} {unit} ago", seconds / size);
        }
    }
    "just now".to_owned()
}

fn session_name(path: &Path) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    file.trim_end_matches(".traj.json").to_owned()
}

pub fn pick_session() -> Result<PathBuf> {
    let sessions = list_sessions();
    if sessions.is_empty() {
        return Err(crate::error::value_error(format!(
            "No sessions found in {}",
            global_config_dir().join("sessions").display()
        )));
    }
    let here = cwd_dir();
    let local = sessions
        .iter()
        .filter(|path| path.parent() == Some(here.as_path()))
        .count();
    println!(
        "{} sessions ({local} in this directory). Type a number or part of a name, {} to resume the most recent.",
        sessions.len(),
        style::bold("Enter")
    );
    let shown = 20;
    for (index, path) in sessions.iter().take(shown).enumerate() {
        let name = if path.parent() == Some(here.as_path()) {
            session_name(path)
        } else {
            format!(
                "{}/{}",
                path.parent()
                    .and_then(|parent| parent.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                session_name(path)
            )
        };
        println!(
            "{:>2}. {} {}",
            style::bold_green(index + 1),
            name,
            style::dim(ago(path))
        );
    }
    if sessions.len() > shown {
        println!(
            "    {}",
            style::dim(format!("… {} more", sessions.len() - shown))
        );
    }
    let answer = config::prompt(&style::bold_yellow("resume> "), "")?;
    if answer.is_empty() {
        return Ok(sessions[0].clone());
    }
    if let Ok(index) = answer.parse::<usize>() {
        if index > 0 && index <= sessions.len() {
            return Ok(sessions[index - 1].clone());
        }
    }
    sessions
        .into_iter()
        .find(|p| p.to_string_lossy().contains(&answer))
        .ok_or_else(|| crate::error::value_error(format!("No session matches {answer:?}")))
}

pub fn new_session_path(task: &str) -> PathBuf {
    let first = task.trim().lines().next().unwrap_or("").to_lowercase();
    let slug: String = first
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(40)
        .collect::<String>()
        .trim_matches('-')
        .to_owned();
    let now = chrono::Local::now().format("%Y%m%d-%H%M%S");
    cwd_dir().join(format!(
        "{now}-{}.traj.json",
        if slug.is_empty() { "session" } else { &slug }
    ))
}
