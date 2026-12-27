// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use bot_github::Event;
use serde_json::{Value, json};

use crate::support::{Fault, command, text};
use crate::world::World;

const OPEN: &str = "repos/nobody/Bonk/issues";
const LATEST: &str = "repos/nobody/Bonk/releases/latest";

fn issue(title: &str, state: &str) -> Value {
    json!({"number": 7, "title": title, "body": "Sleep stops the write. @everyone", "html_url": "https://example.org/7",
        "user": {"login": "ada", "type": "User"}, "labels": [{"name": "help wanted"}], "state": state})
}

fn event(action: &str, kind: &str, topic: &Value) -> Result<Event, Fault> {
    let mut body = json!({"action": action, "repository": {"name": "Bonk"}});
    body[kind] = topic.clone();
    let name = if kind == "issue" { "issues" } else { kind };
    Ok(Event::parse(name, body.to_string().as_bytes())?)
}

#[tokio::test]
async fn a_post_follows_its_issue_until_it_closes() -> Result<(), Fault> {
    let (world, service) = World::open("post").await?;
    let bot = &service.bot;
    bot.github_event(event("opened", "issue", &issue("Keep awake", "open"))?)
        .await;
    let calls = world.take();
    let (call, post) = calls.last().ok_or("no post")?;
    assert_eq!(call, "POST /channels/3/threads");
    assert_eq!(post["name"], "Bonk #7: Keep awake");
    assert_eq!(post["applied_tags"], json!(["31", "34", "33"]));
    assert_eq!(post["message"]["allowed_mentions"], json!({"parse": []}));

    bot.github_event(event("edited", "issue", &issue("Keep awake", "open"))?)
        .await;
    assert!(world.names().is_empty(), "nothing changed");
    bot.github_event(event(
        "edited",
        "issue",
        &issue("Keep the host awake", "open"),
    )?)
    .await;
    let calls = world.names();
    assert!(
        calls.contains(&"PATCH /channels/77".to_owned()),
        "{calls:?}"
    );
    assert!(calls.contains(&"PATCH /channels/77/messages/77".to_owned()));

    world.fail("PATCH /channels/77", 500, 0);
    let closed = event("closed", "issue", &issue("Keep awake", "closed"))?;
    bot.github_event(closed.clone()).await;
    world.repair("PATCH /channels/77");
    bot.github_event(closed).await;
    let mut calls = world.take();
    assert_eq!(calls.len(), 3, "told once, archived twice: {calls:?}");
    calls.remove(1);
    assert_eq!(calls[0].1["content"], "Closed on GitHub.");
    assert_eq!(calls[1].1, json!({"archived": true, "locked": true}));
    assert!(bot.store.posts().is_empty());
    Ok(())
}

#[tokio::test]
async fn the_hourly_pass_opens_and_closes_what_was_missed() -> Result<(), Fault> {
    let (world, service) = World::open("pass").await?;
    world.github(OPEN, json!([issue("Keep awake", "open")]));
    service.bot.sync_forum().await;
    assert!(
        world
            .names()
            .contains(&"POST /channels/3/threads".to_owned())
    );
    world.github(OPEN, json!([]));
    world.github(&format!("{OPEN}/7"), issue("Keep awake", "closed"));
    service.bot.sync_forum().await;
    assert!(world.names().contains(&"PATCH /channels/77".to_owned()));
    assert!(service.bot.store.posts().is_empty());
    Ok(())
}

#[tokio::test]
async fn an_unreachable_github_closes_nothing() -> Result<(), Fault> {
    let (world, service) = World::open("unreachable").await?;
    world.github(OPEN, json!([issue("Keep awake", "open")]));
    service.bot.sync_forum().await;
    world.take();
    world.github(OPEN, json!({"message": "error"}));
    service.bot.sync_forum().await;
    assert!(world.names().is_empty());
    assert_eq!(service.bot.store.posts().len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_merged_pull_request_reaches_the_feed() -> Result<(), Fault> {
    let (world, service) = World::open("merged").await?;
    let mut pull = issue("Read UDF", "closed");
    pull["merged"] = json!(true);
    let merged = event("closed", "pull_request", &pull)?;
    service.bot.github_event(merged.clone()).await;
    let calls = world.take();
    assert_eq!(calls[0].0, "POST /channels/2/messages");
    assert!(
        calls[0].1["content"]
            .as_str()
            .is_some_and(|c| c.contains("is merged"))
    );
    let labeled = event("labeled", "pull_request", &pull)?;
    for again in [merged, labeled] {
        service.bot.github_event(again).await;
    }
    assert!(world.names().is_empty(), "told once");
    Ok(())
}

#[tokio::test]
async fn a_failing_repository_and_a_removed_post_stop_nothing() -> Result<(), Fault> {
    let (world, service) = World::open("removed").await?;
    let bot = &service.bot;
    let full: Vec<Value> = (1..=100)
        .map(|number| {
            let mut robot = issue("Update", "open");
            robot["number"] = json!(number);
            robot["user"]["type"] = json!("Bot");
            robot
        })
        .collect();
    world.github(OPEN, json!(full));
    world.github(
        &format!("{OPEN}?page=2"),
        json!([issue("Keep awake", "open")]),
    );
    bot.sync_forum().await;
    assert_eq!(bot.store.posts().len(), 1, "read on the second page");
    world.fail("PATCH /channels/77", 404, 10_003);
    world.github(
        &format!("{OPEN}?page=2"),
        json!([issue("Keep it awake", "open")]),
    );
    bot.sync_forum().await;
    assert!(bot.store.posts().is_empty(), "removed by a moderator");
    let mut foreign = event("opened", "issue", &issue("Hello", "open"))?;
    if let Event::Topic(topic) = &mut foreign {
        topic.key.repository = "elsewhere".to_owned();
    }
    world.take();
    bot.github_event(foreign).await;
    assert!(world.names().is_empty(), "another repository");
    Ok(())
}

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
    bot.deliver(now).await;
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
    bot.deliver(now).await;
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
