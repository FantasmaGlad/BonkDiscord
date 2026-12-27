// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::Duration;

use bot_catalog::{SOURCE, published, read};
use bot_chat::{Bot, Component, moment};
use bot_knowledge::{Bonk, ReadError};
use tokio::task::JoinHandle;

use crate::supervisor::{notify, watchdog};

const GITHUB_PERIOD: Duration = Duration::from_secs(3600);
const GITHUB_RETRY: Duration = Duration::from_secs(300);
const CATALOG_PERIOD: Duration = Duration::from_secs(300);
const MINUTE: Duration = Duration::from_secs(60);
const SIMULATION_MINUTES: u64 = 5;
const DAY_MINUTES: u64 = 24 * 60;

pub(crate) fn start(bot: &Arc<Bot>, bonk: Bonk) -> [JoinHandle<()>; 4] {
    [
        tokio::spawn(follow_catalog(Arc::clone(bot), bonk)),
        tokio::spawn(follow_github(Arc::clone(bot))),
        tokio::spawn(watch_health(Arc::clone(bot))),
        tokio::spawn(keep_alive()),
    ]
}

async fn keep_alive() {
    let Some(period) = watchdog() else {
        return;
    };
    loop {
        notify("WATCHDOG=1");
        tokio::time::sleep(period).await;
    }
}

async fn follow_catalog(bot: Arc<Bot>, bonk: Bonk) {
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
    if bot.take_catalog(read(bonk).await?)? || first {
        *seen = tag;
    }
    Ok(())
}

async fn follow_github(bot: Arc<Bot>) {
    loop {
        let reached = bot.refresh_release().await;
        bot.sync_forum().await;
        let wait = if reached { GITHUB_PERIOD } else { GITHUB_RETRY };
        tokio::time::sleep(wait).await;
    }
}

async fn watch_health(bot: Arc<Bot>) {
    bot.resume_health(moment::now() / 60);
    if !bot.connects_within(MINUTE).await {
        tracing::warn!("Discord does not answer yet");
    }
    let mut ticks = tokio::time::interval(MINUTE);
    let mut tick = 0_u64;
    loop {
        ticks.tick().await;
        let minute = moment::now() / 60;
        if tick.is_multiple_of(SIMULATION_MINUTES) {
            bot.check_simulation(minute).await;
        }
        bot.beat(minute);
        if tick % DAY_MINUTES == DAY_MINUTES - 1 {
            bot.forget_departed().await;
        }
        tick += 1;
    }
}
