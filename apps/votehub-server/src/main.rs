//! `votehub-server`: the embedded (desktop) shape of VoteHub.
//!
//! One process links the platform gears and, as they are written, the VoteHub gears
//! (ADR-0015). Which gears start, and how, is set by the configuration file
//! (`config/<env>.yaml`); the gears linked into the binary are listed in
//! `registered_gears.rs`.

// Unoptimized, the linked gears carry more unwind data (`__eh_frame`) than Apple's linker
// can index (16 MB), and it warns on every link. Only the speed of unwinding suffers.
#![cfg_attr(
    all(target_os = "macos", debug_assertions),
    allow(
        linker_messages,
        reason = "ld: __eh_frame section too large; harmless in debug builds"
    )
)]

mod registered_gears;

use std::collections::hash_map::Entry;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use mimalloc::MiMalloc;
use serde_json::Value;
use toolkit::bootstrap::{AppConfig, list_gear_names, run_migrate, run_server};

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// VoteHub server: elections and polls for organizations, on Gears Platform 1.0.
#[derive(Parser)]
#[command(name = "votehub-server", version)]
struct Cli {
    /// Path to the configuration file (YAML).
    #[arg(short, long, env = "VOTEHUB_CONFIG")]
    config: Option<PathBuf>,

    /// Port of the HTTP API (overrides `api-gateway.config.bind_addr`).
    #[arg(short, long)]
    port: Option<u16>,

    /// Print the effective configuration (YAML) and exit.
    #[arg(long)]
    print_config: bool,

    /// List the configured gears and exit.
    #[arg(long)]
    list_gears: bool,

    /// Log verbosity (-v debug, -vv trace).
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the server (default).
    Run,
    /// Load and validate the configuration, then exit.
    Check,
    /// Run database migrations and exit.
    Migrate,
}

/// Replaces the port of `api-gateway.config.bind_addr`, keeping its host.
fn apply_port_override(config: &mut AppConfig, port: u16) -> Result<()> {
    let gear = match config.gears.entry("api-gateway".to_owned()) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => entry.insert(serde_json::json!({ "config": {} })),
    };
    let config_obj = gear
        .as_object_mut()
        .context("api-gateway must be a map")?
        .entry("config".to_owned())
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .context("api-gateway.config must be a map")?;
    let host = config_obj
        .get("bind_addr")
        .and_then(Value::as_str)
        .and_then(|addr| addr.rsplit_once(':').map(|(host, _)| host.to_owned()))
        .unwrap_or_else(|| "127.0.0.1".to_owned());
    if host.is_empty() {
        bail!("api-gateway.config.bind_addr has an empty host");
    }
    config_obj.insert(
        "bind_addr".to_owned(),
        Value::String(format!("{host}:{port}")),
    );
    Ok(())
}

/// Loads the configuration: defaults, then the YAML file, then the environment
/// (`APP__*`), then the command line.
fn load_config(cli: &Cli) -> Result<AppConfig> {
    let mut config = AppConfig::load_or_default(cli.config.as_ref())?;
    config.apply_cli_overrides(cli.verbose);
    if let Some(port) = cli.port {
        apply_port_override(&mut config, port)?;
    }
    Ok(config)
}

/// What a command line asks for once the configuration is loaded.
enum Action {
    /// Print this text and exit.
    Print(String),
    Serve(AppConfig),
    Migrate(AppConfig),
    Exit,
}

/// Decides what to do; everything except starting gears happens here.
fn plan(cli: Cli) -> Result<Action> {
    let config = load_config(&cli)?;
    if cli.print_config {
        return Ok(Action::Print(config.to_yaml()?));
    }
    if cli.list_gears {
        return Ok(Action::Print(list_gear_names(&config).join("\n")));
    }
    Ok(match cli.command.unwrap_or(Command::Run) {
        Command::Run => Action::Serve(config),
        Command::Check => Action::Exit,
        Command::Migrate => Action::Migrate(config),
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    match plan(Cli::parse())? {
        Action::Print(text) => println!("{text}"),
        Action::Serve(config) => run_server(config).await?,
        Action::Migrate(config) => run_migrate(config).await?,
        Action::Exit => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
