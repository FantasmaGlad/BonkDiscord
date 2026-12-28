// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bot_core::moment;
use bot_store::{Follow, Store};
use serde_json::{Value, json};

use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, announce, buttons};
use crate::world::World;

const PRIVATE: &str = "POST /channels/88/messages";

fn follow(store: &Store, member: u64, system: &str) {
    store.follow(&Follow {
        member,
        system: system.to_owned(),
        arch: None,
    });
    store.mark_told(member, 1);
}

fn told(calls: Vec<(String, Value)>) -> Vec<Value> {
    let told = calls.into_iter().filter(|(call, _)| call == PRIVATE);
    told.map(|(_, body)| body).collect()
}

#[tokio::test]
async fn a_system_with_several_names_has_one_button() -> Result<(), Fault> {
    let (world, service) = World::open("names").await?;
    let bot = &service.bot;
    let now = moment::now();
    let images = |version: &str| {
        let mut school = image(1, "debian", version, "aarch64");
        school["name"] = json!("Debian Edu");
        [school, image(2, "debian", version, "x86_64")]
    };
    bot.take_catalog(catalog(now - 60, &images("13")))?;
    follow(&bot.store, 11, "debian");
    bot.take_catalog(catalog(now + 1, &images("14")))?;
    announce(bot, 0).await;
    announce(bot, 0).await;
    let told = told(world.take());
    assert_eq!(told.len(), 1, "{told:?}");
    let shown = json!({"data": told[0]});
    assert_eq!(buttons(&shown), ["unfollow:debian", "unfollow:"]);
    let first = &told[0]["components"][0]["components"][0];
    assert_eq!(first["label"], "Stop Debian");
    Ok(())
}

#[tokio::test]
async fn a_member_discord_cannot_reach_is_forgotten() -> Result<(), Fault> {
    let (world, service) = World::open("nobody").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    bot.take_catalog(second)?;
    for (call, code) in [
        ("POST /users/@me/channels", 10_013),
        ("POST /users/@me/channels", 50_007),
        ("POST /users/@me/channels", 50_033),
        (PRIVATE, 10_013),
        (PRIVATE, 50_278),
    ] {
        follow(&bot.store, 11, "fedora");
        world.fail(call, 403, code);
        announce(bot, 0).await;
        assert!(bot.store.follows().is_empty(), "{call} {code}");
        world.repair(call);
    }
    Ok(())
}

#[tokio::test]
async fn a_message_discord_refuses_holds_back_no_other() -> Result<(), Fault> {
    let (world, service) = World::open("malformed").await?;
    let bot = &service.bot;
    let now = moment::now();
    let version = |sequence, number: usize| {
        let image = image(number, "fedora", &number.to_string(), "x86_64");
        catalog(sequence, &[image])
    };
    bot.take_catalog(version(now - 60, 43))?;
    follow(&bot.store, 11, "fedora");
    bot.take_catalog(version(now + 1, 44))?;
    world.fail(PRIVATE, 400, 50_035);
    announce(bot, 0).await;
    world.repair(PRIVATE);
    world.take();
    bot.take_catalog(version(now + 2, 45))?;
    announce(bot, 0).await;
    let told = told(world.take());
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].to_string().contains("fedora 45"));
    assert_eq!(bot.store.follows().len(), 1);
    Ok(())
}

fn nonces(told: &[Value]) -> BTreeSet<&str> {
    let nonces = told.iter().filter(|body| body["enforce_nonce"] == true);
    nonces.filter_map(|body| body["nonce"].as_str()).collect()
}

#[tokio::test]
async fn many_followers_are_told_side_by_side_within_a_bound() -> Result<(), Fault> {
    const FOLLOWERS: u64 = 60;
    let (world, service) = World::open("crowd").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    bot.take_catalog(second)?;
    for member in 1..=FOLLOWERS {
        follow(&bot.store, member, "fedora");
    }
    world.slow_messages(Duration::from_millis(50));
    let steps = AtomicU64::new(0);
    let step = || {
        steps.fetch_add(1, Ordering::Relaxed);
    };
    bot.tell_followers(step).await;
    let told = told(world.take());
    assert_eq!((told.len(), nonces(&told).len()), (60, 60));
    let busiest = world.busiest();
    assert!((2..=10).contains(&busiest), "{busiest} at once");
    assert!(
        steps.into_inner() >= FOLLOWERS,
        "the loop shows it is alive"
    );
    bot.tell_followers(|| {}).await;
    assert!(world.names().is_empty(), "told again");
    Ok(())
}

#[tokio::test]
async fn a_stop_loses_no_follower_and_tells_none_twice() -> Result<(), Fault> {
    let (world, service) = World::open("stop").await?;
    let (first, second) = two_publications();
    service.bot.take_catalog(first)?;
    service.bot.take_catalog(second)?;
    for member in 1..=30 {
        follow(&service.bot.store, member, "fedora");
    }
    world.slow_messages(Duration::from_millis(200));
    let telling = Arc::clone(&service.bot);
    let telling = tokio::spawn(async move { telling.tell_followers(|| {}).await });
    while world.busiest() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    telling.abort();
    service.bot.work.finish(Duration::from_secs(5)).await;
    let before = told(world.take());
    assert!(before.len() < 30, "the stop came in the middle");
    let again = Arc::new(world.restart("stop", &service.bot).await?);
    again.restore_catalog();
    again.tell_followers(|| {}).await;
    let mut all = told(world.take());
    all.extend(before);
    assert_eq!((all.len(), nonces(&all).len()), (30, 30));
    Ok(())
}
