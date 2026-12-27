// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_chat::moment;
use serde_json::{Value, json};

use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, click, command, is_private, text};
use crate::world::World;

#[tokio::test]
async fn a_publication_is_announced_once_with_its_hashes() -> Result<(), Fault> {
    let (world, service) = World::open("publication").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    assert!(bot.take_catalog(first.clone())?);
    bot.announce_catalog().await;
    assert!(world.names().is_empty(), "the first catalog is no news");
    assert!(bot.take_catalog(second.clone())?);
    assert!(!bot.take_catalog(second)? && !bot.take_catalog(first)?);
    bot.announce_catalog().await;
    bot.announce_catalog().await;
    let calls = world.take();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].0, "POST /channels/8/messages");
    let sent = calls[0].1.to_string();
    for expected in [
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
        (13, vec![("system", "fedora")]),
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
    world.fail("GET /guilds/200/members/13", 404, 10_007);
    world.take();
    bot.take_catalog(second)?;
    bot.announce_catalog().await;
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
    assert_eq!(left, [11, 12, 14], "the one who left is forgotten");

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
    service.bot.announce_catalog().await;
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
    let (channel, member, message) = (
        "POST /channels/8/messages",
        "GET /guilds/200/members/11",
        "POST /channels/88/messages",
    );
    bot.take_catalog(second)?;
    for refusal in [50_013, 40_001] {
        world.fail(message, 403, refusal);
        for (call, status, code) in [(channel, 500, 0), (member, 404, 0), (member, 404, 10_004)] {
            world.fail(call, status, code);
            bot.announce_catalog().await;
            assert_eq!(bot.store.follows().len(), 2, "{refusal} {call} {code}");
            world.repair(call);
        }
    }
    world.repair(message);
    let tried = world.names();
    let announced = tried.iter().filter(|made| *made == channel).count();
    assert_eq!(announced, 2, "refused once, then sent");
    world.take();
    bot.announce_catalog().await;
    bot.announce_catalog().await;
    let sent = |calls: &[String], call: &str| calls.iter().filter(|made| *made == call).count();
    let calls = world.names();
    assert_eq!(sent(&calls, channel), 0, "announced by the second pass");
    assert_eq!(sent(&calls, message), 2, "{calls:?}");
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
    service.bot.take_catalog(catalog(now, &new))?;
    service.bot.announce_catalog().await;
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
    bot.take_catalog(catalog(now, &down))?;
    bot.announce_catalog().await;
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
async fn the_kept_catalog_and_its_history_come_back() -> Result<(), Fault> {
    let (world, service) = World::open("kept").await?;
    let (first, second) = two_publications();
    service.bot.take_catalog(first)?;
    service.bot.take_catalog(second.clone())?;
    service.bot.announce_catalog().await;
    world.take();
    let again = world.restart("kept", &service).await?;
    again.restore_catalog();
    assert_eq!(again.knowledge.history().len(), 1);
    assert!(!again.take_catalog(second)?, "known already");
    again.announce_catalog().await;
    assert!(world.names().is_empty());
    Ok(())
}
