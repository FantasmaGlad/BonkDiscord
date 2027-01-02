// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use bot_core::moment;
use serde_json::{Value, json};

use crate::support::{Fault, Service, interaction, is_private, serving, text};
use crate::world::World;

const OPEN: &str = "repos/nobody/Bonk/issues";
const DAY: u64 = 24 * 3600;
const MODERATOR: &str = "8192";

fn issue(number: u64, labels: &[&str]) -> Value {
    let labels: Vec<Value> = labels.iter().map(|name| json!({"name": name})).collect();
    json!({"number": number, "title": "Keep awake", "body": "First line.\nSecond line.",
        "html_url": format!("https://example.org/{number}"),
        "user": {"login": "ada", "type": "User"}, "labels": labels, "state": "open"})
}

async fn forum(name: &str, issues: &[Value]) -> Result<(World, Service), Fault> {
    let (world, service) = World::open(name).await?;
    world.github(OPEN, json!(issues));
    service.bot.sync_forum().await;
    Ok((world, service))
}

fn first(world: &World, thread: u64) -> Value {
    let said = world.rooms(|rooms| rooms.read(thread));
    said.first().cloned().unwrap_or_default()
}

fn said(world: &World, thread: u64) -> Vec<String> {
    let said = world.rooms(|rooms| rooms.read(thread));
    let said = said.iter().skip(1);
    said.map(|one| one["content"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn content(message: &Value) -> &str {
    message["content"].as_str().unwrap_or_default()
}

fn usable(message: &Value) -> Vec<&str> {
    let row = message["components"][0]["components"].as_array();
    let usable = row.into_iter().flatten();
    usable
        .filter(|button| button["disabled"] != true)
        .filter_map(|button| button["label"].as_str())
        .collect()
}

async fn press(
    world: &World,
    service: &Service,
    member: u64,
    rights: &str,
    (thread, label): (u64, &str),
) -> Result<Value, Fault> {
    let message = first(world, thread);
    let row = message["components"][0]["components"].as_array();
    let mut row = row.into_iter().flatten();
    let button = row.find(|button| button["label"] == label);
    let id = button.ok_or("no button")?["custom_id"].clone();
    let data = json!({"component_type": 2, "custom_id": id});
    let mut click = interaction(member, 3, rights, data);
    click["message"] = message;
    service.interact(&click).await
}

#[tokio::test]
async fn an_important_issue_is_claimed_by_one_member_then_released() -> Result<(), Fault> {
    let (world, service) = forum("claim", &[issue(7, &["important"])]).await?;
    assert_eq!(usable(&first(&world, 77)), ["Claim", "Open on GitHub"]);
    let plain = content(&first(&world, 77)).to_owned();
    world.take();

    let answer = press(&world, &service, 11, "0", (77, "Claim")).await?;
    assert!(is_private(&answer) && text(&answer).contains("is yours until"));
    let claimed = first(&world, 77);
    assert!(content(&claimed).starts_with("**Claimed by <@11>**, until <t:"));
    assert!(content(&claimed).ends_with(&plain), "{claimed}");
    assert_eq!(usable(&claimed), ["Release", "Open on GitHub"]);
    for (call, body) in world.take() {
        let mentions = body.get("allowed_mentions");
        assert!(
            mentions.is_none_or(|m| *m == json!({"parse": []})),
            "{call}"
        );
    }

    let taken = press(&world, &service, 12, "0", (77, "Claim")).await?;
    assert!(text(&taken).contains("already claimed by <@11>"), "{taken}");
    let refused = press(&world, &service, 12, "0", (77, "Release")).await?;
    assert!(text(&refused).contains("Only the member who claimed"));
    assert_eq!(first(&world, 77), claimed);

    let released = press(&world, &service, 11, "0", (77, "Release")).await?;
    assert!(is_private(&released) && text(&released).contains("released"));
    assert_eq!(content(&first(&world, 77)), plain);
    assert_eq!(usable(&first(&world, 77)), ["Claim", "Open on GitHub"]);

    press(&world, &service, 12, "0", (77, "Claim")).await?;
    press(&world, &service, 1, MODERATOR, (77, "Release")).await?;
    assert_eq!(content(&first(&world, 77)), plain, "a moderator releases");
    Ok(())
}

#[tokio::test]
async fn a_member_holds_one_issue_even_after_a_restart() -> Result<(), Fault> {
    let issues = [issue(7, &["important"]), issue(8, &["Important"])];
    let (world, mut service) = forum("claim-one", &issues).await?;
    press(&world, &service, 11, "0", (77, "Claim")).await?;
    for restarted in [false, true] {
        if restarted {
            let again = world.restart("claim-one", &service.bot).await?;
            service = serving(Arc::new(again))?;
        }
        let second = press(&world, &service, 11, "0", (78, "Claim")).await?;
        assert!(text(&second).contains("<#77>"), "{restarted}: {second}");
        assert_eq!(usable(&first(&world, 78)), ["Claim", "Open on GitHub"]);
    }
    press(&world, &service, 11, "0", (77, "Release")).await?;
    let second = press(&world, &service, 11, "0", (78, "Claim")).await?;
    assert!(text(&second).contains("is yours until"), "{second}");
    Ok(())
}

#[tokio::test]
async fn two_clicks_at_once_give_the_issue_to_one() -> Result<(), Fault> {
    let (world, service) = forum("claim-race", &[issue(7, &["important"])]).await?;
    let (one, other) = tokio::join!(
        press(&world, &service, 11, "0", (77, "Claim")),
        press(&world, &service, 12, "0", (77, "Claim")),
    );
    let won = [one?, other?].map(|answer| text(&answer).contains("is yours until"));
    assert_ne!(won[0], won[1], "{won:?}");
    Ok(())
}

#[tokio::test]
async fn a_claim_is_recalled_then_ends_after_fourteen_days() -> Result<(), Fault> {
    let (world, service) = forum("claim-end", &[issue(7, &["important"])]).await?;
    let bot = &service.bot;
    press(&world, &service, 11, "0", (77, "Claim")).await?;
    let now = moment::now();
    bot.review_claims(now + 11 * DAY).await;
    assert!(said(&world, 77).is_empty());

    world.rooms(|rooms| rooms.archive(77));
    world.take();
    for _ in 0..2 {
        bot.review_claims(now + 12 * DAY + 60).await;
    }
    let recalled = said(&world, 77);
    assert_eq!(recalled.len(), 1, "recalled once: {recalled:?}");
    assert!(recalled[0].starts_with("<@11>, your claim ends"));
    let calls = world.take();
    let sent = calls.iter().find(|(call, _)| call.starts_with("POST"));
    let mentions = &sent.ok_or("no message")?.1["allowed_mentions"];
    assert_eq!(mentions["users"], json!(["11"]), "only the member is told");
    assert!(content(&first(&world, 77)).starts_with("**Claimed by <@11>**"));

    let again = world.restart("claim-end", bot).await?;
    again.review_claims(now + 13 * DAY).await;
    assert_eq!(said(&world, 77).len(), 1, "recalled again after a restart");
    for _ in 0..2 {
        again.review_claims(now + 14 * DAY + 60).await;
    }
    assert!(said(&world, 77)[1].contains("can be claimed again"));
    assert_eq!(said(&world, 77).len(), 2);
    assert!(content(&first(&world, 77)).starts_with("Issue by ada"));
    assert_eq!(usable(&first(&world, 77)), ["Claim", "Open on GitHub"]);
    Ok(())
}

#[tokio::test]
async fn a_recall_that_is_not_sent_is_tried_again() -> Result<(), Fault> {
    let (world, service) = forum("claim-retry", &[issue(7, &["important"])]).await?;
    press(&world, &service, 11, "0", (77, "Claim")).await?;
    let late = moment::now() + 12 * DAY + 60;
    world.fail("POST /channels/77/messages", 500, 0);
    service.bot.review_claims(late).await;
    world.repair("POST /channels/77/messages");
    service.bot.review_claims(late).await;
    assert_eq!(said(&world, 77).len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_claim_follows_the_edits_the_label_and_the_end_of_its_issue() -> Result<(), Fault> {
    let (world, service) = forum("claim-follow", &[issue(7, &["important"])]).await?;
    let bot = &service.bot;
    press(&world, &service, 11, "0", (77, "Claim")).await?;
    let mut edited = issue(7, &["important"]);
    edited["body"] = json!("Another text.");
    world.github(OPEN, json!([edited]));
    bot.sync_forum().await;
    let shown = first(&world, 77);
    assert!(
        content(&shown).starts_with("**Claimed by <@11>**"),
        "{shown}"
    );
    assert!(content(&shown).ends_with("Another text."));
    assert_eq!(usable(&shown), ["Release", "Open on GitHub"]);

    world.github(OPEN, json!([issue(7, &[])]));
    bot.sync_forum().await;
    assert!(content(&first(&world, 77)).starts_with("Issue by ada"));
    assert!(usable(&first(&world, 77)).is_empty(), "no longer important");

    world.github(OPEN, json!([issue(7, &["important"])]));
    bot.sync_forum().await;
    press(&world, &service, 11, "0", (77, "Claim")).await?;
    let mut closed = issue(7, &["important"]);
    closed["state"] = json!("closed");
    world.github(OPEN, json!([]));
    world.github(&format!("{OPEN}/7"), closed);
    bot.sync_forum().await;
    assert!(usable(&first(&world, 77)).is_empty());
    assert!(!content(&first(&world, 77)).contains("<@11>"));
    assert!(world.rooms(|rooms| rooms.is_archived(77)));
    Ok(())
}

#[tokio::test]
async fn a_post_from_before_gains_its_buttons_and_others_have_none() -> Result<(), Fault> {
    let issues = [issue(7, &["help wanted"]), issue(8, &["important"])];
    let (world, service) = forum("claim-gain", &issues).await?;
    assert!(usable(&first(&world, 77)).is_empty());
    assert_eq!(usable(&first(&world, 78)), ["Claim", "Open on GitHub"]);
    world.take();
    service.bot.sync_forum().await;
    assert!(world.names().is_empty(), "nothing changed");
    let mut pull = issue(7, &["important"]);
    pull["pull_request"] = json!({});
    world.github(OPEN, json!([pull, issue(8, &["important"])]));
    service.bot.sync_forum().await;
    assert!(usable(&first(&world, 77)).is_empty(), "a pull request");
    Ok(())
}

#[tokio::test]
async fn the_chosen_role_hears_once_of_an_issue_to_claim() -> Result<(), Fault> {
    let important = [issue(7, &["important"])];
    let (world, _) = forum("claim-silent", &important).await?;
    assert!(said(&world, 77).is_empty(), "no role, no message");
    let (world, service) = forum("claim-role", &important).await?;
    let told = said(&world, 77);
    assert_eq!(told, ["<@&10>, this issue can be claimed."]);
    let calls = world.take();
    let (_, sent) = calls.last().ok_or("no call")?;
    assert_eq!(sent["allowed_mentions"]["roles"], json!(["10"]));
    for labels in [&[][..], &["important"][..]] {
        world.github(OPEN, json!([issue(7, labels)]));
        service.bot.sync_forum().await;
    }
    assert_eq!(said(&world, 77).len(), 1, "told once");
    Ok(())
}

#[tokio::test]
async fn a_button_of_a_silent_discord_or_a_closed_issue_says_so() -> Result<(), Fault> {
    let (world, service) = forum("claim-down", &[issue(7, &["important"])]).await?;
    world.fail("PATCH /channels/77/messages/77", 500, 0);
    let answer = press(&world, &service, 11, "0", (77, "Claim")).await?;
    assert!(text(&answer).contains("Discord did not answer"), "{answer}");
    world.repair("PATCH /channels/77/messages/77");
    let answer = press(&world, &service, 11, "0", (77, "Claim")).await?;
    assert!(text(&answer).contains("is yours until"), "{answer}");
    let id = service.bot.store.posts()[0].0.clone();
    service.bot.store.forget_post(&id);
    let answer = press(&world, &service, 12, "0", (77, "Release")).await?;
    assert!(text(&answer).contains("no longer open"), "{answer}");
    Ok(())
}
