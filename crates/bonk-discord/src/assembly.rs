// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fs;
use std::num::NonZero;

use bot_core::Knowledge;
use bot_knowledge::{Bonk, Codes, Examples, Guides, Reference, Setup};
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
    let read = |name: &str| fs::read_to_string(paths.data.join(name));
    let setup = Setup::parse(&read("packages.toml")?, &read("downloads.toml")?)?;
    let examples = Examples::parse(&read("examples.toml")?)?;
    let guides = Guides::parse(&read("guides.toml")?)?;
    Ok(Knowledge::new(
        bonk.version().await?,
        Codes::read(&bonk).await?.graded(&read("severity.toml")?)?,
        Reference::read(&bonk, &commands).await?,
        setup,
        examples,
        guides,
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
