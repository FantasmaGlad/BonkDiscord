// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use bot_core::moment;
use bot_github::Event;
use bot_store::Subscription;
use serde_json::{Value, json};

use crate::support::{Fault, command, text};
use crate::world::World;

const LATEST: &str = "repos/nobody/Bonk/releases/latest";

fn release(tag: &str, published: u64) -> Value {
    json!({"tag_name": tag, "published_at": moment::iso(published), "name": format!("Bonk {tag}"), "html_url": "https://example.org/r",
        "body": "## Changed\n\nFaster.\n\n## Provenance and hashes\n\nSHA256SUMS"})
}

#[tokio::test]
async fn a_release_is_announced_once_and_never_the_one_already_there() -> Result<(), Fault> {
    let (world, service) = World::open("release").await?;
    let bot = &service.bot;
    let now = moment::now();
    let release = |tag: &str| release(tag, now + 1);
    world.github(LATEST, self::release("v1.0.0", now - 60));
    bot.refresh_release().await;
    bot.deliver(moment::now()).await;
    assert!(world.names().is_empty(), "the release of the first start");
    let answer = service.interact(&command(1, "release", &[])).await?;
    assert!(text(&answer).contains("Faster.") && !text(&answer).contains("SHA256SUMS"));

    let publish = |release: Value| {
        let body =
            json!({"action": "published", "repository": {"name": "Bonk"}, "release": release});
        Event::parse("release", body.to_string().as_bytes())
    };
    let published = publish(release("v1.1.0"))?;
    world.github(LATEST, release("v1.1.0"));
    world.fail("POST /channels/1/messages", 500, 0);
    bot.github_event(published.clone()).await;
    bot.deliver(moment::now()).await;
    world.repair("POST /channels/1/messages");
    world.take();
    bot.github_event(published.clone()).await;
    bot.deliver(now + 60).await;
    let calls = world.take();
    assert_eq!(calls[0].0, "POST /channels/1/messages");
    assert_eq!(
        calls[0].1["allowed_mentions"],
        json!({"parse": [], "roles": ["7"]})
    );
    bot.github_event(published).await;
    bot.refresh_release().await;
    bot.deliver(now + 7200).await;
    assert!(world.names().is_empty(), "announced twice");

    let mut early = release("v2.0.0-rc.1");
    early["prerelease"] = json!(true);
    for other in [release("v1.0.1"), early] {
        bot.github_event(publish(other)?).await;
        assert_eq!(
            world.names(),
            ["POST /channels/2/messages"],
            "the feed only"
        );
    }
    world.github(LATEST, json!({"message": "error"}));
    let mut early = release("v2.0.0-rc.2");
    early["prerelease"] = json!(true);
    bot.github_event(publish(early)?).await;
    assert_eq!(world.names().len(), 1, "GitHub has no say in it");
    let known = bot.knowledge.release().ok_or("no release")?;
    assert_eq!(known.tag_name, "v1.1.0");
    Ok(())
}

#[tokio::test]
async fn a_release_waits_until_github_is_read_then_goes_once() -> Result<(), Fault> {
    let (world, service) = World::open("unread").await?;
    let now = moment::now();
    world.github(LATEST, release("v1.1.0", now + 1));
    service.bot.refresh_release().await;
    let bot = Arc::new(world.restart("unread", &service.bot).await?);
    for later in [0, 60, 3600] {
        assert_eq!(bot.deliver(now + later).await, 0, "nothing can leave");
    }
    assert!(world.names().is_empty());
    assert_eq!(bot.store.waiting(), 1, "it is kept");
    bot.refresh_release().await;
    bot.deliver(now + 3600).await;
    bot.deliver(now + 7200).await;
    let calls = world.take();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].0, "POST /channels/1/messages");
    assert!(calls[0].1.to_string().contains("Bonk v1.1.0"));
    Ok(())
}

#[tokio::test]
async fn a_replaced_release_is_never_announced() -> Result<(), Fault> {
    let (world, service) = World::open("replaced").await?;
    let now = moment::now();
    world.github(LATEST, release("v1.1.0", now + 1));
    service.bot.refresh_release().await;
    let bot = Arc::new(world.restart("replaced", &service.bot).await?);
    world.github(LATEST, release("v1.2.0", now + 2));
    bot.refresh_release().await;
    bot.deliver(moment::now()).await;
    let calls = world.take();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].1.to_string().contains("Bonk v1.2.0"));
    assert_eq!(bot.store.waiting(), 0);
    Ok(())
}

#[tokio::test]
async fn a_release_of_the_week_is_told_once_across_a_cleanup() -> Result<(), Fault> {
    let (world, service) = World::open("week").await?;
    let bot = &service.bot;
    let now = moment::now();
    let published = now - 7 * 86_400 + 600;
    bot.store.set_server_language(300, "en");
    let known = Subscription {
        server: 300,
        channel: 60,
        topic: "release".to_owned(),
        since: published - 60,
        ..Subscription::default()
    };
    let id = bot.store.save_subscription(known, now);
    world.github(LATEST, release("v1.1.0", published));
    assert!(bot.store.enqueue("release v1.1.0", id, published));
    bot.refresh_release().await;
    bot.deliver(published).await;
    assert_eq!(world.names(), ["POST /channels/60/messages"]);
    bot.store.tidy(now / 60);
    bot.plan();
    bot.deliver(moment::now()).await;
    assert!(world.names().is_empty(), "told again");
    Ok(())
}
