// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::{Duration, Instant};

use bot_simulation::Script;

use crate::support::{Fault, Service, command, service, text};
use tokio::task::JoinSet;

const MEMBERS: u64 = 2000;
const FRESH: u64 = 200;
const REPEATED_P99: Duration = Duration::from_millis(500);
const FIRST_ANSWER: Duration = Duration::from_millis(2500);
const ALL_DONE: Duration = Duration::from_secs(15);
const MACHINE: &str = "linux-laptop";

async fn storm(
    service: &Arc<Service>,
    members: u64,
    line: fn(u64) -> String,
) -> Result<Vec<Duration>, Fault> {
    let started = Instant::now();
    let mut tasks: JoinSet<Result<(Duration, bool), Fault>> = JoinSet::new();
    for member in 1..=members {
        let service = Arc::clone(service);
        let line = line(member);
        tasks.spawn(async move {
            let request = command(member, "run", &[("command", &line)]);
            let sent = Instant::now();
            let answer = service.interact(&request).await?;
            let delay = sent.elapsed();
            let later = answer["type"] == 5;
            if !later && !text(&answer).contains("Exit code") {
                return Err(format!("{line}: {answer}").into());
            }
            Ok((delay, later))
        });
    }
    let mut delays = Vec::new();
    let mut deferred = 0;
    while let Some(done) = tasks.join_next().await {
        let (delay, later) = done??;
        delays.push(delay);
        deferred += u32::from(later);
    }
    delays.sort();
    println!(
        "{members} at once: p50 {:?}, p99 {:?}, longest {:?}, {deferred} answered later, {:?} in all",
        share(&delays, 50),
        share(&delays, 99),
        share(&delays, 100),
        started.elapsed()
    );
    Ok(delays)
}

fn share(delays: &[Duration], percent: usize) -> Duration {
    delays[(delays.len() - 1) * percent / 100]
}

fn repeated(_: u64) -> String {
    "list --all".to_owned()
}

fn fresh(member: u64) -> String {
    format!("write --simulate key{member}.img linux.iso --yes")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time: run alone, on a release build"]
async fn a_storm_of_the_same_command_is_answered_from_memory() -> Result<(), Fault> {
    let service = Arc::new(service("repeated").await?);
    let delays = storm(&service, MEMBERS, repeated).await?;
    assert!(share(&delays, 99) <= REPEATED_P99);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time: run alone, on a release build"]
async fn a_storm_of_new_commands_is_answered_in_time_and_finished() -> Result<(), Fault> {
    let service = Arc::new(service("fresh").await?);
    let started = Instant::now();
    let delays = storm(&service, FRESH, fresh).await?;
    assert!(share(&delays, 100) <= FIRST_ANSWER);
    for member in 1..=FRESH {
        let script = Script::parse(&fresh(member))?;
        while !service.bot.simulator.is_cached(Some(MACHINE), &script) {
            assert!(started.elapsed() <= ALL_DONE, "{member} is not finished");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    println!("every simulation finished in {:?}", started.elapsed());
    Ok(())
}
