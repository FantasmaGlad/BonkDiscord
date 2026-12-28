// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod assembly;
mod config;
mod faults;
mod pulse;
mod rehearsal;
mod serve;
mod supervisor;
mod upkeep;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "Usage: bonk-discord <serve | check | --version> [--config <FILE>]";
const CONFIG: &str = "/etc/bonk-discord/config.toml";

type Fault = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "stopped");
            ExitCode::FAILURE
        }
    }
}

async fn start() -> Result<(), Fault> {
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next().unwrap_or_default();
    let config = match (arguments.next().as_deref(), arguments.next()) {
        (None, None) => PathBuf::from(CONFIG),
        (Some("--config"), Some(path)) => PathBuf::from(path),
        _ => return Err(USAGE.into()),
    };
    match command.as_str() {
        "--version" => {
            println!("bonk-discord {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "serve" => serve::serve(config::Config::read(&config)?).await,
        "check" => rehearsal::check(config::Config::read(&config)?).await,
        _ => Err(USAGE.into()),
    }
}
