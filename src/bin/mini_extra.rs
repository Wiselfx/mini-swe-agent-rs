use clap::{Parser, Subcommand};
use mini_swe_agent::{
    Result,
    run::{global_config_file, init, load_global_config, utilities::config},
    style,
};
use std::{
    path::PathBuf,
    process::{Command, ExitCode},
};

/// Sub-commands surfaced by `mini-extra`; the first alias is the canonical one.
const SUBCOMMANDS: [(&str, &str, &str); 5] = [
    ("config", "config", "Manage the global config file"),
    (
        "inspector",
        "inspect or i or inspector",
        "Run inspector (browse trajectories)",
    ),
    ("swebench", "swebench", "Evaluate on SWE-bench (batch mode)"),
    (
        "swebench-single",
        "swebench-single",
        "Evaluate on SWE-bench (single instance)",
    ),
    (
        "programbench",
        "programbench",
        "Run on ProgramBench (batch mode)",
    ),
];

#[derive(Parser)]
#[command(name = "mini-extra", version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    Setup,
    Set {
        key: Option<String>,
        value: Option<String>,
    },
    Unset {
        key: Option<String>,
    },
    Edit,
}

fn main() -> ExitCode {
    init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        print_help();
        return ExitCode::SUCCESS;
    };
    if matches!(command.as_str(), "-h" | "--help" | "help") {
        print_help();
        return ExitCode::SUCCESS;
    }
    if command != "config" {
        if let Some(binary) = sibling_binary(command) {
            return run_sibling(&binary, &args[1..]);
        }
        print_help();
        return ExitCode::SUCCESS;
    }
    let args = Cli::parse_from(std::iter::once("mini-extra".to_owned()).chain(args));
    match execute(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            mini_swe_agent::run::report_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "This is the {} for all extra commands from mini-swe-agent.\n\nAvailable sub-commands:\n",
        style::yellow("central entry point")
    );
    for (_, aliases, description) in SUBCOMMANDS {
        let aliases = aliases
            .split(" or ")
            .map(style::bold_green)
            .collect::<Vec<_>>()
            .join(" or ");
        println!("  {aliases}: {description}");
    }
}

fn sibling_binary(command: &str) -> Option<PathBuf> {
    let (binary, _, _) = SUBCOMMANDS.iter().find(|(binary, aliases, _)| {
        *binary == command || aliases.split(" or ").any(|alias| alias == command)
    })?;
    let executable = std::env::current_exe()
        .ok()?
        .with_file_name(format!("{binary}{}", std::env::consts::EXE_SUFFIX));
    executable.is_file().then_some(executable)
}

fn run_sibling(binary: &PathBuf, args: &[String]) -> ExitCode {
    match Command::new(binary).args(args).status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!(
                "{}",
                style::bold_red(format!("Could not run {}: {error}", binary.display()))
            );
            ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli) -> Result<()> {
    let Commands::Config { command } = cli.command;
    match command {
        ConfigCommands::Setup => config::setup(),
        ConfigCommands::Set { key, value } => {
            let key = match key {
                Some(k) => k,
                None => config::prompt("Enter the key to set: ", "")?,
            };
            let value = match value {
                Some(v) => v,
                None => config::prompt(&format!("Enter the value for {key}: "), "")?,
            };
            config::set_key(&global_config_file(), &key, &value)?;
            load_global_config();
            Ok(())
        }
        ConfigCommands::Unset { key } => {
            let key = match key {
                Some(k) => k,
                None => config::prompt("Enter the key to unset: ", "")?,
            };
            config::unset_key(&global_config_file(), &key)
        }
        ConfigCommands::Edit => config::edit(),
    }
}
