// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use bot_simulation::{Outcome, Script, Simulator};

use crate::support::{Checked, Fault, last, run, simulator};

#[tokio::test]
async fn the_sandbox_holds_nothing_of_the_host() -> Checked {
    let simulator = simulator("closed")?;
    for path in ["/etc/hostname", "/proc/self/environ", "/home", "/usr"] {
        let (output, code) = run(&simulator, "linux-laptop", &format!("hash {path}")).await?;
        assert_ne!(code, Some(0), "{path}: {output}");
    }
    let script = Script::parse("write --simulate /work/linux.iso notes.txt --mode raw --yes")?;
    let outcome = simulator.run("linux-laptop", &script).await?;
    assert_ne!(last(&outcome).1, Some(0));
    Ok(())
}

async fn copy(simulator: &Simulator, size: u64, folder: &str) -> Result<Arc<Outcome>, Fault> {
    let script = format!(
        "write --simulate key.img linux.iso --size {size} --yes\nbackup --simulate key.img {folder}/copy.img"
    );
    let outcome = simulator
        .run("linux-laptop", &Script::parse(&script)?)
        .await?;
    assert_eq!(outcome.steps.len(), 2, "{folder}: {outcome:?}");
    Ok(outcome)
}

#[tokio::test]
async fn only_the_work_and_temporary_folders_take_a_file() -> Checked {
    let simulator = simulator("places")?;
    for folder in ["/work", "/tmp"] {
        let outcome = copy(&simulator, 8_000_000, folder).await?;
        assert!(outcome.works(), "{folder}: {outcome:?}");
    }
    for folder in [
        "",
        "/app",
        "/dev",
        "/dev/mqueue",
        "/dev/pts",
        "/dev/shm",
        "/proc",
        "/proc/self",
        "/run",
        "/run/udev",
        "/run/udev/data",
        "/sys",
        "/sys/block",
    ] {
        let outcome = copy(&simulator, 8_000_000, folder).await?;
        assert!(!outcome.works(), "{folder}: {outcome:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_folder_that_takes_a_file_is_bounded() -> Checked {
    let simulator = simulator("bounds")?;
    for (folder, size) in [("/work", 68_000_000), ("/tmp", 17_000_000)] {
        let (output, _) = last(&*copy(&simulator, size, folder).await?);
        assert!(output.contains("No space left"), "{folder}: {output}");
    }
    Ok(())
}
