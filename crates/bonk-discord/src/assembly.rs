// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fs;
use std::num::NonZero;

use bot_chat::Knowledge;
use bot_knowledge::{Bonk, Codes, Examples, Install, Reference};
use bot_simulation::{COMMANDS, Capacity, Machines, Sandbox, Simulator};

use crate::Fault;
use crate::config::Paths;

const WAITING: usize = 64;
const CACHED: usize = 1024;

pub(crate) fn bonk(paths: &Paths) -> Bonk {
    Bonk::new(&paths.programs.join("bonk"), &paths.state)
}

pub(crate) async fn knowledge(paths: &Paths) -> Result<Knowledge, Fault> {
    let bonk = bonk(paths);
    let commands: Vec<&str> = COMMANDS
        .iter()
        .filter(|rule| rule.refused.is_none() && rule.name != "help")
        .map(|rule| rule.name)
        .collect();
    let install = fs::read_to_string(paths.data.join("install.toml"))?;
    let examples = fs::read_to_string(paths.data.join("examples.toml"))?;
    Ok(Knowledge::new(
        bonk.version().await?,
        Codes::read(&bonk).await?,
        Reference::read(&bonk, &commands).await?,
        Install::parse(&install)?,
        Examples::parse(&examples)?,
    ))
}

pub(crate) fn simulator(paths: &Paths) -> Result<Simulator, Fault> {
    let machines = Machines::load(&paths.data.join("machines"))?;
    let sandbox = Sandbox::prepare(
        &paths.programs.join("bonk"),
        &paths.programs.join("bot-runner"),
        &paths.data.join("samples"),
        &paths.runtime.join("captures"),
        &machines,
    )?;
    let capacity = Capacity {
        parallel: std::thread::available_parallelism().map_or(2, NonZero::get),
        waiting: WAITING,
        cached: CACHED,
    };
    Ok(Simulator::new(machines, sandbox, capacity))
}
