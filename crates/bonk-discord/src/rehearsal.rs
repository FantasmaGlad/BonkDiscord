// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_chat::{Knowledge, commands};
use bot_simulation::{Script, Simulator};
use bot_web::PublicKey;

use crate::Fault;
use crate::assembly;
use crate::config::Config;

const WRITE: &str = "write --simulate key.img linux.iso --yes\nverify --simulate key.img linux.iso";

pub(crate) async fn check(config: Config) -> Result<(), Fault> {
    PublicKey::parse(&config.public_key)?;
    let knowledge = assembly::knowledge(&config.paths).await?;
    let simulator = assembly::simulator(&config.paths)?;
    if simulator
        .machines()
        .find(&config.discord.default_machine)
        .is_none()
    {
        return Err(format!("unknown machine: {}", config.discord.default_machine).into());
    }
    let expected = commands(
        simulator.machines(),
        &knowledge.install,
        &config.discord.repositories,
    );
    if expected.len() < 10 {
        return Err("command definitions are missing".into());
    }
    machines(&simulator, &knowledge).await?;
    examples(&simulator, &knowledge).await?;
    println!(
        "bonk-discord {} with bonk {}: {} commands, {} machines, {} error codes",
        env!("CARGO_PKG_VERSION"),
        knowledge.version,
        expected.len(),
        simulator.machines().all().len(),
        knowledge.codes.all().len()
    );
    Ok(())
}

async fn machines(simulator: &Simulator, knowledge: &Knowledge) -> Result<(), Fault> {
    let list = Script::parse("list --all")?;
    let write = Script::parse(WRITE)?;
    let wrong = Script::parse("write nothing linux.iso --dry-run")?;
    for machine in simulator.machines().all() {
        for (script, code) in [(&list, 0), (&write, 0), (&wrong, 1)] {
            let outcome = simulator.run(Some(&machine.id), script).await?;
            let last = outcome.steps.last().ok_or("a simulation shows nothing")?;
            if last.1.code != Some(code) || outcome.steps.len() != script.lines().len() {
                return Err(format!("{}: {}\n{}", machine.id, last.0, last.1.output).into());
            }
            if code != 0 && knowledge.codes.named_in(&last.1.output).is_empty() {
                return Err(format!("{}: no known error code", last.0).into());
            }
        }
    }
    Ok(())
}

async fn examples(simulator: &Simulator, knowledge: &Knowledge) -> Result<(), Fault> {
    for example in knowledge.examples.all() {
        if knowledge.reference.find(&example.command).is_none() {
            return Err(format!("bonk has no command {}", example.command).into());
        }
        let script = Script::parse(&example.run)?;
        let outcome = simulator.run(Some(&example.machine), &script).await?;
        for (line, step) in &outcome.steps {
            if step.code != Some(0) {
                return Err(format!("the example {line} fails\n{}", step.output).into());
            }
        }
    }
    Ok(())
}
