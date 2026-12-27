// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::support::{Fault, command, service, text};
use tokio::task::JoinSet;

const MEMBERS: u64 = 2000;
const FRESH: u64 = 200;
const REPEATED_P99: Duration = Duration::from_millis(250);
const FRESH_P99: Duration = Duration::from_millis(1900);

async fn storm(name: &str, members: u64, line: impl Fn(u64) -> String) -> Result<Duration, Fault> {
    let service = Arc::new(service(name).await?);
    let started = Instant::now();
    let mut tasks: JoinSet<Result<Duration, Fault>> = JoinSet::new();
    for member in 1..=members {
        let service = Arc::clone(&service);
        let line = line(member);
        tasks.spawn(async move {
            let request = command(member, "run", &[("command", &line)]);
            let sent = Instant::now();
            let answer = service.interact(&request).await?;
            if !text(&answer).contains("Exit code") {
                return Err(format!("{line}: {answer}").into());
            }
            Ok(sent.elapsed())
        });
    }
    let mut delays = Vec::new();
    while let Some(done) = tasks.join_next().await {
        delays.push(done??);
    }
    delays.sort();
    let at = |share: usize| delays[(delays.len() - 1) * share / 100];
    let rate = f64::from(u32::try_from(members)?) / started.elapsed().as_secs_f64();
    println!(
        "{name}: {members} at once, p50 {:?}, p99 {:?}, {rate:.0} per second",
        at(50),
        at(99)
    );
    Ok(at(99))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time: run alone, on a release build"]
async fn a_storm_of_the_same_command_is_answered_from_memory() -> Result<(), Fault> {
    let p99 = storm("repeated", MEMBERS, |_| "list --all".to_owned()).await?;
    assert!(p99 <= REPEATED_P99, "{p99:?}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time: run alone, on a release build"]
async fn a_storm_of_new_commands_is_answered_in_time() -> Result<(), Fault> {
    let p99 = storm("fresh", FRESH, |member| {
        format!("write --simulate key{member}.img linux.iso --yes")
    })
    .await?;
    assert!(p99 <= FRESH_P99, "{p99:?}");
    Ok(())
}
