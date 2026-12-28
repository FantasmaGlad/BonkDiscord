// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

use bot_simulation::{Ending, Script, SimulatorError};

use crate::support::{Checked, Fault, simulator_of};

fn built() -> Result<PathBuf, Fault> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("probe");
    let status = Command::new(env!("CARGO"))
        .args(["rustc", "--quiet", "--locked", "--package", "bot-runner"])
        .args(["--example", "probe", "--target-dir"])
        .arg(&folder)
        .args(["--", "-C", "target-feature=+crt-static"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()?;
    if !status.success() {
        return Err("the probe is not built".into());
    }
    Ok(folder.join("debug/examples/probe"))
}

#[tokio::test]
async fn a_program_reaches_no_network_and_ends_with_its_time() -> Checked {
    let simulator = simulator_of(&built()?, "probe")?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let script = Script::parse(&format!("hash {}\nlist", listener.local_addr()?))?;
    let result = simulator.run("linux-laptop", &script).await;
    assert!(listener.accept().is_err(), "{result:?}");
    let Err(SimulatorError::TimedOut(outcome)) = result else {
        return Err(format!("the time limit is not reached: {result:?}").into());
    };
    assert_eq!(outcome.steps.len(), 1, "{outcome:?}");
    let shown = &outcome.steps[0].1.output;
    assert!(shown.starts_with("not reached: "), "{shown}");
    assert_eq!(outcome.ending(), Ending::Time);
    Ok(())
}
