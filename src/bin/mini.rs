use clap::Parser;
use mini_swe_agent::{
    Json, Map, Result,
    agents::get_agent,
    config::{get_config_from_spec, recursive_merge},
    content::get_content_string,
    environments::get_environment,
    models::get_model,
    run::{
        init,
        utilities::{
            config::configure_if_first_time,
            sessions::{cwd_dir, new_session_path},
        },
    },
    style,
};
use serde_json::{Value, json};
use std::{collections::HashMap, io::IsTerminal, path::PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "mini",
    about = "Run mini-SWE-agent in your local environment.",
    after_help = "More information:\n  https://mini-swe-agent.com/latest/usage/mini/\n\nExamples:\n  mini -t \"Fix the failing tests in this repository\"\n  mini -y -t \"Explain what this repository does\"\n  mini -c mini.yaml -c model.model_kwargs.temperature=0\n  mini -r",
    version
)]
struct Args {
    /// Model to use, e.g. anthropic/claude-sonnet-4-5-20250929
    #[arg(short = 'm', long)]
    model: Option<String>,
    /// Model class to use (e.g. 'litellm')
    #[arg(long)]
    model_class: Option<String>,
    /// Agent class to use (e.g. 'interactive')
    #[arg(long)]
    agent_class: Option<String>,
    /// Environment class to use (e.g. 'local')
    #[arg(long)]
    environment_class: Option<String>,
    /// Task/problem statement
    #[arg(short = 't', long)]
    task: Option<String>,
    /// Run without confirmation
    #[arg(short = 'y', long)]
    yolo: bool,
    /// Cost limit in dollars. Set to 0 to disable
    #[arg(short = 'l', long)]
    cost_limit: Option<f64>,
    /// Config files, filenames, or key=value pairs; merged left to right.
    /// Setting this replaces the default mini.yaml
    #[arg(short = 'c', long = "config", default_values_t = [default_config()])]
    config: Vec<String>,
    /// Trajectory file (default: a new session file). With -r: the session to resume
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,
    /// Exit as soon as the agent wants to finish instead of prompting
    #[arg(long)]
    exit_immediately: bool,
    /// Resume a session: pick one, or pass its file with -o
    #[arg(short = 'r', long)]
    resume: bool,
}

fn default_config() -> String {
    std::env::var("MSWEA_MINI_CONFIG_PATH").unwrap_or_else(|_| "mini.yaml".into())
}

fn main() {
    init();
    if let Err(error) = execute(Args::parse()) {
        mini_swe_agent::run::report_error(&error);
        std::process::exit(1);
    }
}

fn execute(args: Args) -> Result<()> {
    configure_if_first_time()?;
    println!(
        "Building agent config from specs: {}",
        style::bold_green(format!(
            "[{}]",
            args.config
                .iter()
                .map(|spec| format!("'{spec}'"))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    );
    let mut configs = args
        .config
        .iter()
        .map(|s| get_config_from_spec(s))
        .collect::<Result<Vec<_>>>()?;
    let mut saved = None;
    let mut output = args.output;
    if args.resume {
        if output.is_none() && !std::io::stdin().is_terminal() {
            return Err(mini_swe_agent::error::value_error(
                "Without a terminal, pass the session file to resume with -o.",
            ));
        }
        let path = match output.clone() {
            Some(path) => path,
            None => mini_swe_agent::run::utilities::sessions::pick_session()?,
        };
        let data: Json = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let model = data
            .pointer("/info/config/model")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let model_type = data
            .pointer("/info/config/model_type")
            .cloned()
            .unwrap_or(Value::Null);
        let mut model = model.as_object().cloned().unwrap_or_default();
        if !model_type.is_null() {
            model.insert("model_class".into(), model_type);
        }
        configs.push(json!({"model":model}));
        println!("Resuming {}", style::bold_green(path.display()));
        let sessions_root = cwd_dir().parent().map(ToOwned::to_owned);
        if path.parent().and_then(|parent| parent.parent()) == sessions_root.as_deref()
            && path.parent() != Some(cwd_dir().as_path())
        {
            println!(
                "{}",
                style::bold_yellow(format!(
                    "This session ran in another directory ({}).",
                    path.parent()
                        .and_then(|parent| parent.file_name())
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default()
                ))
            );
        }
        saved = Some(data);
        output = Some(path);
    }
    let mut overrides = Map::new();
    if args.task.is_some() {
        overrides.insert("task".into(), json!(args.task));
    }
    let mut agent = Map::new();
    if args.agent_class.is_some() {
        agent.insert("agent_class".into(), json!(args.agent_class));
    }
    if args.yolo {
        agent.insert("mode".into(), json!("yolo"));
    }
    if let Some(limit) = args.cost_limit {
        agent.insert("cost_limit".into(), json!(limit));
    }
    if args.exit_immediately || !std::io::stdin().is_terminal() {
        agent.insert("confirm_exit".into(), json!(false));
    }
    if let Some(path) = &output {
        agent.insert("output_path".into(), json!(path.to_string_lossy()));
    }
    let mut model = Map::new();
    if args.model_class.is_some() {
        model.insert("model_class".into(), json!(args.model_class));
    }
    if args.model.is_some() {
        model.insert("model_name".into(), json!(args.model));
    }
    let mut environment = Map::new();
    if args.environment_class.is_some() {
        environment.insert("environment_class".into(), json!(args.environment_class));
    }
    configs.push(json!({"run":overrides,"agent":agent,"model":model,"environment":environment}));
    let config = recursive_merge(configs);
    let model = get_model(
        config
            .get("model")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    )?;
    let env = get_environment(
        config
            .get("environment")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        "local",
    )?;
    let mut agent = get_agent(
        model,
        env,
        config
            .get("agent")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        "interactive",
    )?;
    let mut messages = None;
    if let Some(saved) = saved {
        agent.cost = saved
            .pointer("/info/model_stats/instance_cost")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        agent.n_calls = saved
            .pointer("/info/model_stats/api_calls")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        agent.compacted_history = saved
            .get("compacted_history")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        messages = saved.get("messages").and_then(Value::as_array).cloned();
        if let Some(last) = messages.as_ref().and_then(|m| {
            m.iter().rev().find(|m| {
                m.get("role").and_then(Value::as_str) == Some("assistant")
                    && !get_content_string(m).trim().is_empty()
            })
        }) {
            let text = get_content_string(last);
            println!(
                "{}:\n{}",
                style::bold("Last reply"),
                text.chars()
                    .rev()
                    .take(2000)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            );
        }
    }
    let task = match config
        .get("run")
        .and_then(|r| r.get("task"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        Some(task) => task.to_owned(),
        None => {
            if agent.interactive && std::io::stdin().is_terminal() && messages.is_none() {
                agent.preflight()?;
            }
            println!("{}", style::bold_yellow("What do you want to do?"));
            let task = agent
                .ui
                .read_multiline("Enter your task. Finish with a single '.' on its own line.")?;
            println!("{}", style::bold_green("Got that, thanks!"));
            task
        }
    };
    if agent.output_path().is_none() {
        agent.set_output_path(Some(new_session_path(&task)));
    }
    let steps = if agent.step_limit() > 0 {
        agent.step_limit().to_string()
    } else {
        "unlimited".to_owned()
    };
    let budget = if agent.cost_limit() > 0.0 {
        format!("${:.2}", agent.cost_limit())
    } else {
        "none".to_owned()
    };
    println!(
        "{}  │  {}  │  steps {steps}  │  budget {budget}",
        style::bold_green(agent.current_model_name()),
        style::bold_yellow(agent.mode()),
    );
    agent.run(task, messages, Map::new())?;
    if let Some(path) = agent.output_path() {
        println!(
            "Saved trajectory to {}",
            style::bold_green(format!("'{}'", path.display()))
        );
    }
    Ok(())
}

#[allow(dead_code)]
fn _types(_: Option<HashMap<String, String>>) {}
