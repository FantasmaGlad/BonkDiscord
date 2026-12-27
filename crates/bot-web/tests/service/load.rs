// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::{Duration, Instant};

use bot_simulation::Script;

use crate::shelf::{catalog, image};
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
            let mut request = command(member, "run", &[("command", &line)]);
            request["guild_id"] = (1000 + member % 100).to_string().into();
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
        while !service.bot.simulator.is_cached(MACHINE, &script) {
            assert!(started.elapsed() <= ALL_DONE, "{member} is not finished");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    println!("every simulation finished in {:?}", started.elapsed());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures time: run alone, on a release build"]
async fn many_servers_in_both_languages_wait_the_same() -> Result<(), Fault> {
    const SERVERS: u64 = 1000;
    const ROUNDS: u64 = 20;
    let service = Arc::new(service("languages").await?);
    let images: Vec<_> = (0..700)
        .map(|n| image(n, "debian", &n.to_string(), "x86_64"))
        .collect();
    let now = bot_core::moment::now();
    service.bot.take_catalog(catalog(now, &images))?;
    let hash = format!("{:064x}", 4);
    let started = Instant::now();
    let mut tasks: JoinSet<Result<(bool, Duration), Fault>> = JoinSet::new();
    for number in 0..SERVERS * ROUNDS {
        let (service, hash) = (Arc::clone(&service), hash.clone());
        tasks.spawn(async move {
            let french = number % 2 == 0;
            let (name, options) = match number % 5 {
                0 => ("find", vec![("system", "debian")]),
                1 => ("hash", vec![("sha256", hash.as_str())]),
                2 => ("image", vec![("name", "debian 42")]),
                3 => ("explain", vec![("code", "E1003")]),
                _ => ("help", vec![]),
            };
            let mut asked = command(number + 1, name, &options);
            asked["guild_id"] = (1000 + number % SERVERS).to_string().into();
            asked["locale"] = if french { "fr" } else { "en-US" }.into();
            let sent = Instant::now();
            let answer = service.interact(&asked).await?;
            if text(&answer).is_empty() {
                return Err(format!("{name}: {answer}").into());
            }
            Ok((french, sent.elapsed()))
        });
    }
    let mut delays = [Vec::new(), Vec::new()];
    while let Some(done) = tasks.join_next().await {
        let (french, delay) = done??;
        delays[usize::from(french)].push(delay);
    }
    let all = started.elapsed();
    for (language, delays) in ["english", "french"].iter().zip(&mut delays) {
        delays.sort();
        println!(
            "{language}: {} answers, p50 {:?}, p99 {:?}, longest {:?}",
            delays.len(),
            share(delays, 50),
            share(delays, 99),
            share(delays, 100)
        );
        assert!(share(delays, 99) < FIRST_ANSWER);
    }
    println!(
        "{} answers for {SERVERS} servers in {all:?}",
        SERVERS * ROUNDS
    );
    let gap = share(&delays[0], 50).abs_diff(share(&delays[1], 50));
    assert!(
        gap < Duration::from_millis(100),
        "one language waits: {gap:?}"
    );
    Ok(())
}
