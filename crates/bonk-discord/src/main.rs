// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod arguments;
mod assembly;
mod config;
mod faults;
mod panics;
mod pulse;
mod rehearsal;
mod serve;
mod supervisor;
mod upkeep;

use std::process::ExitCode;

use arguments::{Action, Arguments};
use config::Config;

const USAGE: &str = "Usage: bonk-discord <serve | addresses | --version> [--config <FILE>]
       bonk-discord check [--config <FILE>] [--tree <UNPACKED PACKAGE>] [--scratch <FOLDER>]";

type Fault = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    panics::keep_their_text_out();
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "stopped");
            ExitCode::FAILURE
        }
    }
}

async fn start() -> Result<(), Fault> {
    let arguments = Arguments::parse(std::env::args().skip(1)).ok_or(USAGE)?;
    let read = || Config::read(&arguments.config);
    match arguments.action {
        Action::Version => println!("bonk-discord {}", env!("CARGO_PKG_VERSION")),
        Action::Addresses => print!("{}", read()?.addresses()),
        Action::Serve => {
            let config = read()?;
            config.warn_of_what_is_missing();
            serve::serve(config).await?;
        }
        Action::Check => {
            let mut config = read()?;
            config.paths.replace(arguments.tree, arguments.scratch);
            rehearsal::check(config).await?;
        }
    }
    Ok(())
}
