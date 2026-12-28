// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_simulation::{Script, SimulatorError};

use crate::support::{Checked, run, simulator};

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
        .run("linux-laptop", &Script::parse(script)?)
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
async fn an_unknown_machine_is_refused() -> Checked {
    let simulator = simulator("unknown")?;
    let result = simulator.run("../secret", &Script::parse("list")?).await;
    assert!(matches!(result, Err(SimulatorError::UnknownMachine(_))));
    Ok(())
}

#[tokio::test]
async fn a_repeated_script_runs_once() -> Checked {
    let simulator = simulator("cache")?;
    let script = Script::parse("list")?;
    assert!(!simulator.is_cached("linux-laptop", &script));
    simulator.run("linux-laptop", &script).await?;
    assert!(simulator.is_cached("linux-laptop", &script));
    Ok(())
}
