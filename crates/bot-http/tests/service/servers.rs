// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use bot_core::moment;
use bot_store::Subscription;
use twilight_model::id::Id;

use crate::setup::{change, open, press};
use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, announce, fresh, text};
use crate::world::World;

#[tokio::test]
async fn a_closed_channel_pauses_and_says_why() -> Result<(), Fault> {
    let (world, service) = World::open("paused").await?;
    let bot = &service.bot;
    let now = moment::now();
    bot.take_catalog(two_publications().0)?;
    bot.store.set_server_language(300, "fr");
    let mut ids = Vec::new();
    for channel in [60, 61] {
        ids.push(bot.store.save_subscription(
            Subscription {
                server: 300,
                channel,
                topic: "catalog".to_owned(),
                since: now - 90,
                ..Subscription::default()
            },
            now,
        ));
    }
    world.fail("POST /channels/60/messages", 403, 50_001);
    world.fail("POST /channels/61/messages", 404, 10_003);
    bot.take_catalog(two_publications().1)?;
    let state = |id: u64| bot.store.subscription(id).and_then(|known| known.paused);
    announce(bot, 0).await;
    assert_eq!(
        (state(ids[0]), state(ids[1])),
        (None, Some("channel".to_owned()))
    );
    announce(bot, 3600).await;
    announce(bot, 7200).await;
    assert_eq!(state(ids[0]).as_deref(), Some("access"));
    world.take();
    announce(bot, 86_400).await;
    assert!(
        !world
            .names()
            .iter()
            .any(|call| call.contains("/channels/6")),
        "no more refusals"
    );
    let screen = open(&service).await?;
    assert!(
        text(&screen).contains("le salon n'existe plus")
            && text(&screen).contains("ne peut pas y écrire")
    );
    Ok(())
}

#[tokio::test]
async fn presence_follows_the_gateway() -> Result<(), Fault> {
    let (world, service) = World::open("presence").await?;
    let bot = &service.bot;
    bot.store.set_server_language(300, "fr");
    bot.meet(&[Id::new(200), Id::new(300), Id::new(666)]).await;
    assert_eq!(bot.servers(), 3);
    assert_eq!(world.names(), ["DELETE /users/@me/guilds/666"]);
    bot.leave(Id::new(300));
    assert_eq!(bot.servers(), 2);
    let (_, badge) = service.get("/badge/servers.svg").await?;
    assert!(badge.contains("aria-label=\"Servers: 2\""), "{badge}");
    bot.store.save_subscription(
        Subscription {
            server: 300,
            topic: "incident".to_owned(),
            ..Subscription::default()
        },
        moment::now(),
    );
    assert!(bot.store.listeners("incident").is_empty(), "it left");
    bot.enter(Id::new(300)).await;
    assert_eq!(bot.store.listeners("incident").len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_thousand_servers_hear_once_each_across_a_cut() -> Result<(), Fault> {
    const SERVERS: u64 = 1000;
    let (world, service) = World::open("thousand").await?;
    let bot = &service.bot;
    let now = moment::now();
    let old = [
        image(1, "debian", "13", "aarch64"),
        image(2, "fedora", "43", "x86_64"),
    ];
    let new = [
        image(1, "debian", "13", "aarch64"),
        image(3, "fedora", "44", "x86_64"),
    ];
    bot.take_catalog(catalog(now - 60, &old))?;
    for server in 1000..1000 + SERVERS {
        let language = if server % 2 == 0 { "fr" } else { "en" };
        bot.store.set_server_language(server, language);
        let wants_fedora = server % 5 != 0;
        bot.store.save_subscription(
            Subscription {
                server,
                channel: server * 10,
                topic: "catalog".to_owned(),
                filter: if wants_fedora { "fedora" } else { "debian" }.to_owned(),
                since: now - 60,
                ..Subscription::default()
            },
            now,
        );
    }
    let started = Instant::now();
    bot.take_catalog(catalog(now + 1, &new))?;
    bot.plan();
    assert_eq!(bot.store.waiting(), 801, "with the home server");
    bot.deliver(moment::now()).await;
    bot.deliver(moment::now()).await;
    let again = Arc::new(world.restart("thousand", &service.bot).await?);
    again.restore_catalog();
    again.plan();
    while again.deliver(moment::now()).await > 0 {}
    let mut heard: BTreeMap<String, u32> = BTreeMap::new();
    for (call, _) in world.take() {
        if call.starts_with("POST /channels/") {
            *heard.entry(call).or_default() += 1;
        }
    }
    assert_eq!(heard.len(), 801, "none is lost");
    assert!(heard.values().all(|times| *times == 1), "none hears twice");
    assert!(
        !heard.contains_key("POST /channels/10000/messages"),
        "not concerned"
    );
    println!("{} announcements in {:?}", heard.len(), started.elapsed());
    Ok(())
}

#[tokio::test]
async fn a_new_announcement_does_not_tell_the_past() -> Result<(), Fault> {
    let (world, service) = World::open("past").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    bot.take_catalog(second)?;
    bot.store.set_server_language(300, "en");
    bot.store.save_subscription(
        Subscription {
            server: 300,
            channel: 60,
            topic: "catalog".to_owned(),
            since: moment::now() + 10,
            ..Subscription::default()
        },
        moment::now(),
    );
    announce(bot, 0).await;
    assert_eq!(world.names(), ["POST /channels/8/messages"]);
    Ok(())
}

async fn a_repaired_announcement(name: &str, opened_before: bool) -> Result<(), Fault> {
    let (world, service) = World::open(name).await?;
    let bot = &service.bot;
    let now = moment::now();
    let versions = |number: usize| [image(number, "fedora", &number.to_string(), "x86_64")];
    bot.take_catalog(catalog(now - 60, &versions(43)))?;
    bot.store.set_server_language(300, "fr");
    let id = bot.store.save_subscription(
        Subscription {
            server: 300,
            channel: 60,
            role: Some(302),
            topic: "catalog".to_owned(),
            since: now - 90,
            ..Subscription::default()
        },
        now,
    );
    let before = change(&service, id).await?;
    let message = "POST /channels/60/messages";
    world.fail(message, 404, 10_003);
    bot.take_catalog(catalog(now - 1, &versions(44)))?;
    announce(bot, 0).await;
    assert_eq!(bot.store.waiting(), 1, "it is paused");
    bot.take_catalog(catalog(now, &versions(45)))?;
    announce(bot, 0).await;
    world.repair(message);
    let screen = if opened_before {
        before
    } else {
        change(&service, id).await?
    };
    let saved = press(&service, &screen, "save", &[]).await?;
    assert!(text(&saved).contains("est enregistrée"), "{saved}");
    world.take();
    announce(bot, 30 * 86_400).await;
    assert!(world.names().is_empty(), "the past is not told");
    assert_eq!(bot.store.waiting(), 0);
    bot.take_catalog(catalog(now + 60, &versions(46)))?;
    announce(bot, 0).await;
    let calls = world.names();
    let sent = calls.iter().filter(|call| *call == message).count();
    assert_eq!(sent, 1, "{calls:?}");
    Ok(())
}

#[tokio::test]
async fn a_repaired_announcement_tells_what_comes_next_only() -> Result<(), Fault> {
    a_repaired_announcement("repaired", false).await?;
    a_repaired_announcement("stale-draft", true).await
}

#[tokio::test]
async fn the_home_server_is_set_up_once() -> Result<(), Fault> {
    let (world, service) = World::open("home").await?;
    let home = 200;
    assert_eq!(service.bot.store.subscriptions(home).len(), 2);
    service.bot.store.erase_server(home);
    let again = world.restart("home", &service.bot).await?;
    again.settle_home();
    assert!(again.store.subscriptions(home).is_empty() && again.store.known_servers().is_empty());

    fresh("home-before")?;
    let before = world.restart("home-before", &again).await?;
    before.store.set_server_language(home, "fr");
    before.settle_home();
    assert_eq!(before.store.server_language(home).as_deref(), Some("fr"));
    assert!(
        before.store.subscriptions(home).is_empty(),
        "set up already"
    );
    before.store.erase_server(home);
    let after = world.restart("home-before", &before).await?;
    after.settle_home();
    assert!(after.store.known_servers().is_empty());
    Ok(())
}
