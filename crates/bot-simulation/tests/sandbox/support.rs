// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::{Path, PathBuf};

use bot_simulation::{Capacity, Machines, Outcome, Sandbox, Script, Simulator};

pub type Fault = Box<dyn Error>;
pub type Checked = Result<(), Fault>;

const CAPACITY: Capacity = Capacity {
    parallel: 2,
    waiting: 8,
    cached: 16,
};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(name)
}

fn program(variable: &str) -> Result<PathBuf, Fault> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| format!("{variable} names no program: see .github/scripts/tools.sh").into())
}

pub fn simulator(name: &str) -> Result<Simulator, Fault> {
    simulator_of(&program("BONK")?, name)
}

pub fn simulator_of(bonk: &Path, name: &str) -> Result<Simulator, Fault> {
    let captures = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let machines = Machines::load(&data("machines"))?;
    let runner = program("BOT_RUNNER")?;
    let sandbox = Sandbox::prepare(bonk, &runner, &data("samples"), &captures, &machines)?;
    Ok(Simulator::new(machines, sandbox, CAPACITY))
}

pub async fn run(
    simulator: &Simulator,
    machine: &str,
    text: &str,
) -> Result<(String, Option<i32>), Fault> {
    let outcome = simulator.run(machine, &Script::parse(text)?).await?;
    Ok(last(&outcome))
}

pub fn last(outcome: &Outcome) -> (String, Option<i32>) {
    outcome
        .steps
        .last()
        .map(|(_, step)| (step.output.clone(), step.code))
        .unwrap_or_default()
}
