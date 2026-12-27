// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_chat::moment;
use bot_github::Event;
use serde_json::{Value, json};

use crate::support::{
    Fault, Service, buttons, click, command, interaction, is_private, service, text,
};
use crate::world::World;

fn image(id: usize, family: &str, version: &str, arch: &str) -> Value {
    json!({"id": format!("{family}-{version}-{arch}"), "family": family, "name": family, "version": version,
        "arch": arch, "channel": "stable", "homepage": "https://example.org/", "kind": "live", "status": "online",
        "url": format!("https://example.org/{family}-{version}-{arch}.iso"), "sha256": format!("{id:064x}"), "size_bytes": 2_000_000_000u64})
}

fn catalog(sequence: u64, images: &[Value]) -> String {
    json!({"sequence": sequence, "expires_unix": sequence + 1000, "images": images,
        "families": [{"id": "debian", "name": "Debian", "uses": ["server"]}, {"id": "fedora", "name": "Fedora", "uses": ["server", "beginner"]}],
        "taxonomy": {"uses": [{"id": "server", "en": "Servers"}]}})
    .to_string()
}

fn two_publications() -> (String, String) {
    let now = moment::now();
    let kept = image(1, "debian", "13", "aarch64");
    let first = catalog(
        now - 60,
        &[kept.clone(), image(2, "fedora", "43", "x86_64")],
    );
    let second = catalog(now, &[kept, image(3, "fedora", "44", "x86_64")]);
    (first, second)
}

async fn loaded(name: &str) -> Result<Service, Fault> {
    let service = service(name).await?;
    let images: Vec<Value> = (0..20)
        .map(|n| {
            image(
                n,
                if n % 2 == 0 { "debian" } else { "fedora" },
                &n.to_string(),
                "x86_64",
            )
        })
        .collect();
    assert!(service.bot.take_catalog(catalog(1000, &images))?);
    Ok(service)
}

#[tokio::test]
async fn a_search_turns_its_pages_and_shows_an_image() -> Result<(), Fault> {
    let service = loaded("find").await?;
    let answer = service
        .interact(&command(1, "find", &[("system", "Debian")]))
        .await?;
    assert!(
        text(&answer).starts_with("**10 images**, page 1 of 2"),
        "{answer}"
    );
    let known = buttons(&answer);
    assert_eq!(known, ["image:", "find:1:Debian||||||"]);
    let next = service.interact(&click(2, &known[1], &[])).await?;
    assert_eq!(next["type"], 7);
    assert!(text(&next).contains("page 2 of 2"), "{next}");
    let shown = service
        .interact(&click(2, "image:", &["debian-4-x86_64"]))
        .await?;
    assert!(text(&shown).contains("**debian 4 x86_64**") && is_private(&shown));
    let none = service
        .interact(&command(1, "find", &[("arch", "riscv64")]))
        .await?;
    assert!(text(&none).contains("Remove a filter") && is_private(&none));
    let wrong = service.interact(&click(1, "find:x", &[])).await?;
    assert!(text(&wrong).contains("not readable"));
    Ok(())
}

#[tokio::test]
async fn filters_complete_from_the_catalog() -> Result<(), Fault> {
    let service = loaded("complete").await?;
    let ask = |command: &str, option: &str, typed: &str| {
        let options = json!([{"name": option, "type": 3, "value": typed, "focused": true}]);
        interaction(
            1,
            4,
            "0",
            json!({"id": "1", "type": 1, "name": command, "options": options}),
        )
    };
    let first = |answer: &Value| answer["data"]["choices"][0]["value"].clone();
    for (command, option, typed, expected) in [
        ("find", "system", "fed", json!("fedora")),
        ("find", "arch", "", json!("x86_64")),
        ("find", "use", "serv", json!("server")),
        ("compare", "first", "debian 4", json!("debian-4-x86_64")),
        ("unfollow", "system", "", Value::Null),
    ] {
        let answer = service.interact(&ask(command, option, typed)).await?;
        assert_eq!(first(&answer), expected, "{command} {option}");
    }
    Ok(())
}

#[tokio::test]
async fn hashes_are_checked_from_a_text_and_a_message() -> Result<(), Fault> {
    let service = loaded("hashes").await?;
    let known = format!("{:064x}", 4);
    let answer = service
        .interact(&command(1, "hash", &[("sha256", &known)]))
        .await?;
    assert!(
        text(&answer).contains("OK: **debian 4 x86_64**"),
        "{answer}"
    );
    let two = format!("{}  debian-4-x86_64.iso {:064x}", "ab".repeat(32), 5);
    let answer = service
        .interact(&command(1, "hash", &[("sha256", &two)]))
        .await?;
    assert!(
        text(&answer).contains("2 hashes: 1 official, 0 replaced, 0 different, 1 unknown."),
        "{answer}"
    );
    let wrong = format!("{}  debian-4-x86_64.iso", "ab".repeat(32));
    let answer = service
        .interact(&command(1, "hash", &[("sha256", &wrong)]))
        .await?;
    assert!(text(&answer).contains("DIFFERENT") && text(&answer).contains("do not write it"));
    let answer = service
        .interact(&command(1, "hash", &[("sha256", "abc")]))
        .await?;
    assert!(text(&answer).contains("No SHA-256 hash") && is_private(&answer));
    Ok(())
}

#[tokio::test]
async fn two_images_are_compared() -> Result<(), Fault> {
    let service = loaded("compare").await?;
    let pair = [("first", "debian-4-x86_64"), ("second", "fedora 5")];
    let answer = service.interact(&command(1, "compare", &pair)).await?;
    assert!(
        text(&answer).contains("Version       4                          5\n"),
        "{answer}"
    );
    let same = [("first", "debian-4-x86_64"), ("second", "debian-4-x86_64")];
    assert!(is_private(
        &service.interact(&command(1, "compare", &same)).await?
    ));
    Ok(())
}

#[tokio::test]
async fn four_answers_lead_to_systems() -> Result<(), Fault> {
    let service = loaded("recommend").await?;
    let start = service.interact(&command(1, "recommend", &[])).await?;
    assert!(is_private(&start) && buttons(&start) == ["pick:"]);
    let mut answer = service.interact(&click(1, "pick:", &["server"])).await?;
    for expected in [
        "pick:server|x86_64",
        "pick:server|x86_64|4",
        "pick:server|x86_64|4|y",
    ] {
        assert!(
            buttons(&answer).iter().any(|id| id == expected),
            "{expected}: {answer}"
        );
        answer = service.interact(&click(1, expected, &[])).await?;
        assert_eq!(answer["type"], 7);
    }
    let shown = text(&answer);
    let (fedora, debian) = (shown.find("fedora"), shown.find("debian"));
    assert!(
        fedora.is_some() && fedora < debian,
        "the easiest first: {shown}"
    );
    Ok(())
}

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
    world.lose("GET /guilds/200/members/13");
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
    world.refuse("POST /channels/88/messages");
    service.bot.take_catalog(second)?;
    service.bot.announce_catalog().await;
    assert!(service.bot.store.follows().is_empty());
    Ok(())
}

#[tokio::test]
async fn the_workflow_of_the_catalog_wakes_the_reader() -> Result<(), Fault> {
    let service = service("signal").await?;
    let event = |repository: &str, conclusion: &str| {
        let run = json!({"action": "completed", "repository": {"name": repository},
            "workflow_run": {"name": "publish", "conclusion": conclusion}});
        Event::parse("workflow_run", run.to_string().as_bytes())
    };
    let wait = std::time::Duration::from_millis(50);
    for (event, wakes) in [
        (event("Bonk", "success")?, false),
        (event("bonk-catalog", "failure")?, false),
        (event("bonk-catalog", "success")?, true),
    ] {
        service.bot.github_event(event).await;
        let woken = tokio::time::timeout(wait, service.bot.catalog_due.notified()).await;
        assert_eq!(woken.is_ok(), wakes);
    }
    Ok(())
}

#[tokio::test]
async fn an_outage_becomes_an_incident_after_two_minutes() -> Result<(), Fault> {
    let service = service("outage").await?;
    let bot = &service.bot;
    bot.check_simulation(100).await;
    for minute in 100..104 {
        bot.beat(minute);
    }
    let health = bot.store.health();
    let open = health.open("discord").ok_or("no incident")?;
    assert_eq!(open.started, 100);
    assert!(health.open("simulation").is_none());
    assert_eq!(health.availability(103), Some(0));
    bot.resume_health(200);
    assert_eq!(bot.store.health().incidents().len(), 2);
    Ok(())
}

#[tokio::test]
async fn the_first_heartbeat_waits_for_discord() -> Result<(), Fault> {
    let service = service("greeting").await?;
    let bot = std::sync::Arc::clone(&service.bot);
    let wait = std::time::Duration::from_millis(50);
    assert!(!bot.connects_within(wait).await);
    let later = tokio::spawn(async move { bot.connects_within(wait * 100).await });
    service.bot.set_connected(true);
    assert!(later.await?);
    assert!(service.bot.connects_within(wait).await);
    Ok(())
}
