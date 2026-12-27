// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::{Path, PathBuf};

use bot_simulation::{Capacity, Machines, Outcome, Sandbox, Script, Simulator, SimulatorError};

type Checked = Result<(), Box<dyn Error>>;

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

fn simulator(name: &str) -> Result<Simulator, Box<dyn Error>> {
    let program = |variable: &str| {
        std::env::var_os(variable)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{variable} names no program: see .github/scripts/tools.sh"))
    };
    let captures = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let machines = Machines::load(&data("machines"))?;
    let sandbox = Sandbox::prepare(
        &program("BONK")?,
        &program("BOT_RUNNER")?,
        &data("samples"),
        &captures,
        &machines,
    )?;
    Ok(Simulator::new(machines, sandbox, CAPACITY))
}

async fn run(
    simulator: &Simulator,
    machine: &str,
    text: &str,
) -> Result<(String, Option<i32>), Box<dyn Error>> {
    let outcome = simulator.run(Some(machine), &Script::parse(text)?).await?;
    Ok(last(&outcome))
}

fn last(outcome: &Outcome) -> (String, Option<i32>) {
    outcome
        .steps
        .last()
        .map(|(_, step)| (step.output.clone(), step.code))
        .unwrap_or_default()
}

#[tokio::test]
async fn every_machine_lists_a_system_disk_that_bonk_refuses() -> Checked {
    let simulator = simulator("machines")?;
    for machine in simulator.machines().all() {
        let (output, code) = run(&simulator, &machine.id, "bonk list --all").await?;
        assert_eq!(code, Some(0), "{}: {output}", machine.id);
        assert!(output.contains("system volume"), "{}: {output}", machine.id);
        assert!(output.contains("usb"), "{}: {output}", machine.id);
        assert!(output.starts_with("ID"), "{}: {output}", machine.id);
    }
    Ok(())
}

#[tokio::test]
async fn an_image_is_written_and_read_back() -> Checked {
    let simulator = simulator("write")?;
    let script = "```sh\n$ bonk write --simulate key.img linux.iso --yes\n$ bonk verify --simulate key.img linux.iso\n```";
    let outcome = simulator
        .run(Some("linux-laptop"), &Script::parse(script)?)
        .await?;
    assert_eq!(outcome.steps.len(), 2);
    assert!(outcome.steps[0].1.output.contains("Verification: passed"));
    assert_eq!(outcome.steps[1].1.code, Some(0), "{outcome:?}");
    Ok(())
}

#[tokio::test]
async fn errors_keep_their_code() -> Checked {
    let simulator = simulator("errors")?;
    for (text, error, exit) in [
        ("write --simulate key.img disc-only.iso --yes", "E3006", 6),
        ("write nothing linux.iso --dry-run", "E1003", 1),
        (
            "write usb-SanDisk_Ultra_4C530001-0:0 linux.iso --yes",
            "E5005",
            2,
        ),
    ] {
        let (output, code) = run(&simulator, "linux-laptop", text).await?;
        assert!(output.contains(error), "{text}: {output}");
        assert_eq!(code, Some(exit), "{text}: {output}");
    }
    Ok(())
}

#[tokio::test]
async fn the_sandbox_holds_nothing_of_the_host() -> Checked {
    let simulator = simulator("closed")?;
    for path in ["/etc/hostname", "/proc/self/environ", "/home", "/usr"] {
        let (output, code) = run(&simulator, "linux-laptop", &format!("hash {path}")).await?;
        assert_ne!(code, Some(0), "{path}: {output}");
    }
    let script = Script::parse("write --simulate /work/linux.iso notes.txt --mode raw --yes")?;
    let outcome = simulator.run(Some("linux-laptop"), &script).await?;
    assert_ne!(last(&outcome).1, Some(0));
    Ok(())
}

#[tokio::test]
async fn an_unknown_machine_is_refused() -> Checked {
    let simulator = simulator("unknown")?;
    let result = simulator
        .run(Some("../secret"), &Script::parse("list")?)
        .await;
    assert!(matches!(result, Err(SimulatorError::UnknownMachine(_))));
    Ok(())
}

#[tokio::test]
async fn a_repeated_script_runs_once() -> Checked {
    let simulator = simulator("cache")?;
    let script = Script::parse("list")?;
    assert!(!simulator.is_cached(Some("linux-laptop"), &script));
    simulator.run(Some("linux-laptop"), &script).await?;
    assert!(simulator.is_cached(Some("linux-laptop"), &script));
    Ok(())
}
