// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde_json::{Value, json};

use crate::support::{Fault, interaction, is_private, text};
use crate::world::World;

const EVERYTHING: &str = "8";

fn order(name: &str, extra: &[(&str, u8, Value)]) -> Value {
    let mut options = vec![json!({"name": "member", "type": 6, "value": "9"})];
    options.push(json!({"name": "reason", "type": 3, "value": "spam"}));
    options.extend(
        extra
            .iter()
            .map(|(name, kind, value)| json!({"name": name, "type": kind, "value": value})),
    );
    let data = json!({"id": "1", "type": 1, "name": name, "options": options});
    interaction(1, 2, EVERYTHING, data)
}

#[tokio::test]
async fn each_sanction_acts_then_is_recorded() -> Result<(), Fault> {
    let (world, service) = World::open("sanctions").await?;
    let minutes = [("minutes", 4, json!(10))];
    for (name, extra, act) in [
        ("warn", &[][..], "POST /channels/88/messages"),
        ("timeout", &minutes[..], "PATCH /guilds/200/members/9"),
        ("kick", &[][..], "DELETE /guilds/200/members/9"),
        ("ban", &[][..], "PUT /guilds/200/bans/9"),
        ("contributor", &[][..], "PUT /guilds/200/members/9/roles/6"),
    ] {
        let answer = service.interact(&order(name, extra)).await?;
        assert!(is_private(&answer), "{name}: {answer}");
        let calls = world.take();
        let made: Vec<&str> = calls.iter().map(|(call, _)| call.as_str()).collect();
        assert!(made.contains(&act), "{name}: {made:?}");
        let (last, record) = calls.last().ok_or("nothing is recorded")?;
        assert_eq!(last, "POST /channels/4/messages", "{name}");
        let line = record["content"].as_str().unwrap_or_default();
        assert!(
            line.contains("<@9>") && line.contains("by <@1>: spam"),
            "{line}"
        );
        assert_eq!(record["allowed_mentions"], json!({"parse": []}));
    }
    Ok(())
}

#[tokio::test]
async fn a_refusal_of_discord_is_told_and_not_recorded() -> Result<(), Fault> {
    let (world, service) = World::open("refused").await?;
    world.refuse("PUT /guilds/200/bans/9");
    let answer = service.interact(&order("ban", &[])).await?;
    assert!(text(&answer).contains("Discord refuses"), "{answer}");
    let calls = world.names();
    assert!(!calls.contains(&"POST /channels/4/messages".to_owned()));
    Ok(())
}

#[tokio::test]
async fn a_member_without_private_messages_is_still_warned() -> Result<(), Fault> {
    let (world, service) = World::open("closed_door").await?;
    world.refuse("POST /channels/88/messages");
    let answer = service.interact(&order("warn", &[])).await?;
    assert!(
        text(&answer).contains("without a private message"),
        "{answer}"
    );
    Ok(())
}

#[tokio::test]
async fn a_purge_deletes_together_and_is_recorded() -> Result<(), Fault> {
    let (world, service) = World::open("purge").await?;
    let mut order = order("purge", &[("count", 4, json!(2))]);
    order["channel"] = json!({"id": "50", "type": 0});
    let answer = service.interact(&order).await?;
    assert!(text(&answer).contains("2 messages deleted"), "{answer}");
    let calls = world.names();
    assert!(calls.contains(&"POST /channels/50/messages/bulk-delete".to_owned()));
    Ok(())
}

#[tokio::test]
async fn a_button_removes_an_answer_for_its_author_only() -> Result<(), Fault> {
    let (world, service) = World::open("remove").await?;
    let press = |author| {
        let data = json!({"component_type": 2, "custom_id": "delete:1"});
        interaction(author, 3, "0", data)
    };
    let answer = service.interact(&press(2)).await?;
    assert!(text(&answer).contains("Only its author"), "{answer}");
    assert_eq!(service.interact(&press(1)).await?["type"], 6);
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let expected = "DELETE /webhooks/100/t/messages/@original".to_owned();
    assert!(world.names().contains(&expected));
    Ok(())
}
