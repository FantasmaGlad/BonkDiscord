// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use bot_core::moment;
use serde_json::{Value, json};

use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, announce, click, command, is_private, text};
use crate::world::World;

#[tokio::test]
async fn a_publication_is_announced_once_with_its_hashes() -> Result<(), Fault> {
    let (world, service) = World::open("publication").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    assert!(bot.take_catalog(first.clone())?);
    announce(bot, 0).await;
    assert!(world.names().is_empty(), "the first catalog is no news");
    assert!(bot.take_catalog(second.clone())?);
    assert!(!bot.take_catalog(second)? && !bot.take_catalog(first)?);
    announce(bot, 0).await;
    announce(bot, 0).await;
    let calls = world.take();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].0, "POST /channels/8/messages");
    let sent = calls[0].1.to_string();
    let sequence = bot.knowledge.catalog().sequence();
    for expected in [
        &format!("<https://example.org/catalog/?at={sequence}>"),
        "New versions",
        "fedora 44",
        "after 43",
        "<@&9>",
        "SHA256SUMS.txt",
        &format!("{:064x}", 3),
    ] {
        assert!(sent.contains(expected), "{expected}: {sent}");
    }
    Ok(())
}

#[tokio::test]
async fn a_follower_is_told_of_their_system_only_and_can_stop() -> Result<(), Fault> {
    let (world, service) = World::open("followers").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    for (member, options) in [
        (11, vec![("system", "Fedora"), ("arch", "x86_64")]),
        (12, vec![("system", "debian")]),
        (14, vec![("system", "fedora")]),
    ] {
        let answer = service
            .interact(&command(member, "follow", &options))
            .await?;
        assert!(text(&answer).contains("You follow **") && is_private(&answer));
    }
    let wrong = [("system", "debian"), ("arch", "x86_64")];
    let answer = service.interact(&command(11, "follow", &wrong)).await?;
    assert!(text(&answer).contains("has no `x86_64` image"));
    world.take();
    bot.take_catalog(second)?;
    announce(bot, 0).await;
    let calls = world.take();
    let told: Vec<&Value> = calls
        .iter()
        .filter(|(name, _)| name == "POST /channels/88/messages")
        .map(|(_, body)| body)
        .collect();
    assert_eq!(told.len(), 2, "{calls:?}");
    assert!(
        told[0]["content"]
            .as_str()
            .is_some_and(|c| c.contains("fedora 44"))
    );
    let left: Vec<u64> = bot
        .store
        .follows()
        .iter()
        .map(|follow| follow.member)
        .collect();
    assert_eq!(left, [11, 12, 14]);

    let mut stop = click(11, "unfollow:fedora", &[]);
    let member = stop["member"].take();
    stop["user"] = member["user"].clone();
    for field in ["member", "guild_id"] {
        stop.as_object_mut().ok_or("no interaction")?.remove(field);
    }
    let answer = service.interact(&stop).await?;
    assert!(text(&answer).contains("no longer follow"), "{answer}");
    let list = service.interact(&command(12, "follow", &[])).await?;
    assert!(text(&list).contains("Debian, every architecture"));
    service.interact(&command(12, "unfollow", &[])).await?;
    assert_eq!(bot.store.follows().len(), 1);
    Ok(())
}

#[tokio::test]
async fn closed_messages_end_the_follow() -> Result<(), Fault> {
    let (world, service) = World::open("closed").await?;
    let (first, second) = two_publications();
    service.bot.take_catalog(first)?;
    service
        .interact(&command(11, "follow", &[("system", "fedora")]))
        .await?;
    world.fail("POST /channels/88/messages", 403, 50_278);
    service.bot.take_catalog(second)?;
    announce(&service.bot, 0).await;
    assert!(service.bot.store.follows().is_empty());
    Ok(())
}

#[tokio::test]
async fn an_outage_of_discord_delays_a_publication_and_forgets_no_follower() -> Result<(), Fault> {
    let (world, service) = World::open("delayed").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    for member in [11, 12] {
        let system = [("system", "fedora")];
        service
            .interact(&command(member, "follow", &system))
            .await?;
    }
    let (channel, message) = ("POST /channels/8/messages", "POST /channels/88/messages");
    bot.take_catalog(second)?;
    let codes = [50_013, 40_001, 10_004];
    for (pass, (status, code)) in (0_u64..).zip([500, 403, 404].into_iter().zip(codes)) {
        world.fail(message, status, code);
        world.fail(channel, 500, 0);
        announce(bot, pass * 3600).await;
        assert_eq!(bot.store.follows().len(), 2, "{status} {code}");
    }
    world.repair(message);
    world.repair(channel);
    world.take();
    announce(bot, 9 * 3600).await;
    announce(bot, 18 * 3600).await;
    let calls = world.names();
    let sent = |call: &str| calls.iter().filter(|made| *made == call).count();
    assert_eq!((sent(channel), sent(message)), (1, 2), "{calls:?}");
    Ok(())
}

#[tokio::test]
async fn a_follower_of_an_architecture_hears_of_no_other() -> Result<(), Fault> {
    let (world, service) = World::open("architecture").await?;
    let now = moment::now();
    let arm = image(1, "fedora", "43", "aarch64");
    let old = [arm.clone(), image(2, "fedora", "43", "x86_64")];
    let new = [arm, image(3, "fedora", "44", "x86_64")];
    service.bot.take_catalog(catalog(now - 60, &old))?;
    let options = [("system", "fedora"), ("arch", "aarch64")];
    service.interact(&command(11, "follow", &options)).await?;
    service.bot.take_catalog(catalog(now + 1, &new))?;
    announce(&service.bot, 0).await;
    assert_eq!(world.names(), ["POST /channels/8/messages"]);
    Ok(())
}

#[tokio::test]
async fn a_link_calls_no_role_and_an_old_publication_nobody() -> Result<(), Fault> {
    let (world, service) = World::open("quiet").await?;
    let bot = &service.bot;
    let now = moment::now();
    let day = 24 * 3600;
    let versions = |n: usize| [image(n, "fedora", &n.to_string(), "x86_64")];
    bot.take_catalog(catalog(now - 3 * day, &versions(1)))?;
    bot.take_catalog(catalog(now - 2 * day, &versions(2)))?;
    let mut down = versions(2);
    down[0]["status"] = json!("stale");
    bot.take_catalog(catalog(now + 1, &down))?;
    announce(bot, 0).await;
    let calls = world.take();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let sent = calls[0].1.to_string();
    assert!(
        sent.contains("stopped answering") && !sent.contains("<@&"),
        "{sent}"
    );
    Ok(())
}

#[tokio::test]
async fn a_filter_changed_after_the_plan_sends_no_empty_message() -> Result<(), Fault> {
    let (world, service) = World::open("changed-filter").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    bot.take_catalog(second)?;
    bot.plan();
    assert_eq!(bot.store.waiting(), 1);
    let mut own = bot.store.listeners("catalog").remove(0);
    own.filter = "debian".to_owned();
    bot.store.save_subscription(own, moment::now());
    bot.deliver(moment::now()).await;
    assert!(world.names().is_empty(), "nothing concerns it any more");
    assert_eq!(bot.store.waiting(), 0);
    Ok(())
}

#[tokio::test]
async fn the_kept_catalog_and_its_history_come_back() -> Result<(), Fault> {
    let (world, service) = World::open("kept").await?;
    let (first, second) = two_publications();
    service.bot.take_catalog(first)?;
    service.bot.take_catalog(second.clone())?;
    announce(&service.bot, 0).await;
    world.take();
    let again = world.restart("kept", &service.bot).await?;
    again.restore_catalog();
    assert_eq!(again.knowledge.history().len(), 1);
    assert!(!again.take_catalog(second)?, "known already");
    announce(&Arc::new(again), 0).await;
    assert!(world.names().is_empty());
    Ok(())
}
