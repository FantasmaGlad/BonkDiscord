// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bot_catalog::{SOURCE, published, read};
use bot_chat::Bot;
use bot_core::{Component, moment};
use bot_knowledge::{Bonk, ReadError};
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;

use crate::pulse::Pulse;

const GITHUB_PERIOD: Duration = Duration::from_secs(3600);
const GITHUB_RETRY: Duration = Duration::from_secs(300);
const CATALOG_PERIOD: Duration = Duration::from_secs(300);
const MINUTE: Duration = Duration::from_secs(60);
const SIMULATION_PERIOD: Duration = Duration::from_secs(300);
const DELIVERY_PERIOD: Duration = Duration::from_secs(20);
const TIDY_PERIOD: Duration = Duration::from_secs(900);
const FIRST_WAIT: Duration = Duration::from_secs(5);
const LONGEST_WAIT: Duration = Duration::from_secs(300);

pub(crate) fn start(
    tasks: &mut JoinSet<&'static str>,
    bot: &Arc<Bot>,
    bonk: Bonk,
    pulse: &Arc<Pulse>,
    copies: PathBuf,
) {
    let (bots, pulses) = (|| Arc::clone(bot), || Arc::clone(pulse));
    tasks.spawn(follow_catalog(bots(), bonk, pulses()));
    tasks.spawn(follow_github(bots(), pulses()));
    tasks.spawn(watch_simulation(bots(), pulses()));
    tasks.spawn(beat(bots(), pulses()));
    tasks.spawn(tidy(bots(), copies));
    tasks.spawn(deliver(bots(), pulses()));
}

pub(crate) async fn register(bot: Arc<Bot>) {
    let mut wait = FIRST_WAIT;
    while let Err(error) = bot.register_commands().await {
        tracing::warn!(%error, "the commands are not registered");
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(LONGEST_WAIT);
    }
    tracing::info!("commands registered");
}

async fn follow_catalog(bot: Arc<Bot>, bonk: Bonk, pulse: Arc<Pulse>) -> &'static str {
    let mut seen = None;
    loop {
        let read = refresh_catalog(&bot, &bonk, &mut seen).await;
        if let Err(error) = &read {
            tracing::warn!(%error, "the catalog is not read");
        }
        let now = moment::now();
        let works = read.is_ok() && bot.knowledge.catalog().expires() > now;
        bot.checks.note(Component::Catalog, works, now / 60);
        bot.announce_catalog().await;
        pulse.beat("catalog");
        tokio::select! {
            () = tokio::time::sleep(CATALOG_PERIOD) => {}
            () = bot.catalog_due.notified() => {}
        }
    }
}

async fn refresh_catalog(
    bot: &Bot,
    bonk: &Bonk,
    seen: &mut Option<String>,
) -> Result<(), ReadError> {
    let tag = published(SOURCE).await?;
    if tag.is_some() && tag == *seen {
        return Ok(());
    }
    let first = seen.is_none();
    let copy = read(bonk).await?;
    let taken = bot.take_catalog(copy.text)?;
    if copy.is_saved {
        return Err(ReadError::new(
            "the publication is not reached, and bonk reads its copy",
        ));
    }
    if taken || first {
        *seen = tag;
    }
    Ok(())
}

async fn follow_github(bot: Arc<Bot>, pulse: Arc<Pulse>) -> &'static str {
    loop {
        let reached = bot.refresh_release().await;
        bot.sync_forum().await;
        pulse.beat("github");
        let wait = if reached { GITHUB_PERIOD } else { GITHUB_RETRY };
        tokio::time::sleep(wait).await;
    }
}

async fn watch_simulation(bot: Arc<Bot>, pulse: Arc<Pulse>) -> &'static str {
    loop {
        bot.check_simulation(moment::now() / 60).await;
        pulse.beat("simulation");
        tokio::time::sleep(SIMULATION_PERIOD).await;
    }
}

async fn beat(bot: Arc<Bot>, pulse: Arc<Pulse>) -> &'static str {
    bot.resume_health(moment::now() / 60);
    if !bot.connects_within(MINUTE).await {
        tracing::warn!("Discord does not answer");
    }
    let mut ticks = tokio::time::interval(MINUTE);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        bot.beat(moment::now() / 60);
        bot.plan();
        pulse.beat("heartbeat");
    }
}

async fn tidy(bot: Arc<Bot>, copies: PathBuf) -> &'static str {
    loop {
        let minute = moment::now() / 60;
        if bot.store.is_untidy(minute) {
            bot.store.tidy(minute);
            bot.store.back_up(&copies, &moment::day(minute * 60));
        }
        tokio::time::sleep(TIDY_PERIOD).await;
    }
}

async fn deliver(bot: Arc<Bot>, pulse: Arc<Pulse>) -> &'static str {
    loop {
        let sent = bot.deliver(moment::now()).await;
        pulse.beat("delivery");
        if sent == 0 {
            tokio::select! {
                () = tokio::time::sleep(DELIVERY_PERIOD) => {}
                () = bot.mail.notified() => {}
            }
        }
    }
}
