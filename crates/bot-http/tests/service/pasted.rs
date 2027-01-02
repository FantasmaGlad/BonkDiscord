// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use bot_chat::{answer_codes, answer_mention};
use serde_json::{Value, json};

use crate::journal::Journal;
use crate::support::{Fault, GUILD, Service, folder, serving};
use crate::world::World;

const POST: u64 = 70;
const COMMANDS: u64 = 41;

pub fn message(author: u64, channel: u64, content: &str) -> Value {
    json!({"id": "5", "channel_id": channel.to_string(), "guild_id": GUILD, "type": 0, "content": content,
        "timestamp": "2026-01-01T00:00:00.000000+00:00", "edited_timestamp": null, "tts": false,
        "mention_everyone": false, "mentions": [], "mention_roles": [], "attachments": [], "embeds": [], "pinned": false,
        "author": {"id": author.to_string(), "username": "bob", "avatar": null, "discriminator": "0", "bot": false}})
}

async fn hear(service: &Service, message: Value) -> Result<(), Fault> {
    let message = serde_json::from_value(message)?;
    answer_mention(&service.bot, &message).await;
    answer_codes(&service.bot, &message).await;
    Ok(())
}

fn answers(world: &World, channel: u64) -> Vec<String> {
    let said = world.rooms(|rooms| rooms.read(channel));
    let own = said.iter().filter(|one| one["author"]["id"] == "100");
    own.map(|one| one["content"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[tokio::test]
async fn a_pasted_code_is_explained_once_in_its_thread() -> Result<(), Fault> {
    let (world, service) = World::open("pasted").await?;
    hear(&service, message(2, POST, "Error: Write failed [e4001]")).await?;
    let told = answers(&world, POST);
    assert_eq!(told.len(), 1, "{told:?}");
    for expected in ["**E4001 Write failed**", "Severity: high", "write it again"] {
        assert!(told[0].contains(expected), "{expected}: {told:?}");
    }
    let calls = world.take();
    let (_, sent) = calls.last().ok_or("no answer")?;
    assert_eq!(sent["message_reference"]["message_id"], "5");
    assert_eq!(sent["allowed_mentions"], json!({"parse": []}));
    let link = &sent["components"][0]["components"][0]["url"];
    assert_eq!(link, "https://example.org/errors/E4001/");

    hear(&service, message(3, POST, "the same E4001")).await?;
    assert_eq!(answers(&world, POST).len(), 1, "said twice");
    hear(&service, message(3, POST, "E4001, then E1003 and E0001")).await?;
    let told = answers(&world, POST);
    assert_eq!(told.len(), 2);
    assert!(told[1].contains("E1003") && told[1].contains("E0001"));
    assert!(!told[1].contains("E4001"), "{told:?}");
    hear(&service, message(4, COMMANDS, "E4001 here too")).await?;
    assert_eq!(answers(&world, COMMANDS).len(), 1, "another channel");
    Ok(())
}

#[tokio::test]
async fn a_long_thread_and_a_restart_repeat_nothing() -> Result<(), Fault> {
    let (world, mut service) = World::open("pasted-long").await?;
    hear(&service, message(2, POST, "E4001")).await?;
    world.rooms(|rooms| {
        for _ in 0..250 {
            rooms.say(POST, "9", &json!({"content": "thanks"}));
        }
    });
    let again = world.restart("pasted-long", &service.bot).await?;
    service = serving(Arc::new(again))?;
    hear(&service, message(3, POST, "E4001")).await?;
    assert_eq!(answers(&world, POST).len(), 1);
    Ok(())
}

#[tokio::test]
async fn two_pastes_at_once_have_one_answer() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-race").await?;
    let (one, other) = tokio::join!(
        hear(&service, message(2, POST, "E4001")),
        hear(&service, message(3, POST, "E4001")),
    );
    one?;
    other?;
    assert_eq!(answers(&world, POST).len(), 1);
    Ok(())
}

#[tokio::test]
async fn other_places_robots_and_unknown_codes_have_no_answer() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-silent").await?;
    let mut robot = message(2, POST, "E4001");
    robot["author"]["bot"] = json!(true);
    let mut elsewhere = message(2, POST, "E4001");
    elsewhere["guild_id"] = json!("201");
    let mut private = message(2, POST, "E4001");
    private
        .as_object_mut()
        .ok_or("no message")?
        .remove("guild_id");
    for ignored in [
        robot,
        elsewhere,
        private,
        message(2, POST, "E9999 and nothing else"),
    ] {
        hear(&service, ignored).await?;
    }
    assert!(world.names().is_empty(), "nothing is asked of Discord");
    for _ in 0..2 {
        hear(&service, message(2, 71, "E4001")).await?;
    }
    assert_eq!(world.names(), ["GET /channels/71"], "asked once");
    hear(&service, message(3, POST, "<@100> explain E4001")).await?;
    assert_eq!(answers(&world, POST).len(), 1, "the mention alone answers");
    Ok(())
}

#[tokio::test]
async fn a_code_shown_but_not_explained_is_still_explained() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-shown").await?;
    for shown in [
        "**Linux laptop**\n```text\n$ bonk write\nWrite failed [E4001]\n```",
        "> **E4001 Write failed**",
        "Also in this message: E4001.",
    ] {
        world.rooms(|rooms| rooms.say(POST, "100", &json!({"content": shown})));
    }
    hear(&service, message(2, POST, "E4001")).await?;
    let told = answers(&world, POST);
    assert_eq!(told.len(), 4, "{told:?}");
    assert!(told[3].starts_with("**E4001 Write failed**"));
    Ok(())
}

#[tokio::test]
async fn a_message_of_discord_itself_has_no_answer() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-system").await?;
    for kind in [4, 6, 18, 21, 24, 46] {
        let mut system = message(2, POST, "renamed E4001");
        system["type"] = json!(kind);
        hear(&service, system).await?;
    }
    assert!(world.names().is_empty());
    let mut reply = message(2, POST, "E4001");
    reply["type"] = json!(19);
    hear(&service, reply).await?;
    assert_eq!(answers(&world, POST).len(), 1, "a reply is a message");
    Ok(())
}

#[tokio::test]
async fn three_codes_are_explained_and_the_others_named() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-many").await?;
    let codes = "E1001 E1002 E1003 E1004 E2001";
    hear(&service, message(2, POST, codes)).await?;
    let told = answers(&world, POST);
    assert_eq!(told[0].matches("Severity: ").count(), 3, "{told:?}");
    assert!(told[0].ends_with("Also in this message: E1004, E2001. `/explain` describes a code."));
    hear(&service, message(3, POST, codes)).await?;
    let told = answers(&world, POST);
    assert_eq!(told[1].matches("Severity: ").count(), 2, "{told:?}");
    assert!(!told[1].contains("Also in"), "{told:?}");
    Ok(())
}

#[tokio::test]
async fn a_member_does_not_fill_a_thread_with_codes() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-often").await?;
    let codes = service.bot.knowledge.codes.all();
    for code in codes.iter().take(12) {
        hear(&service, message(2, POST, &code.code)).await?;
    }
    let told = answers(&world, POST).len();
    assert!((5..8).contains(&told), "{told}");
    Ok(())
}

#[tokio::test]
async fn a_thread_that_cannot_be_read_has_no_answer() -> Result<(), Fault> {
    let (world, service) = World::open("pasted-unread").await?;
    world.fail("GET /channels/70/messages", 500, 0);
    hear(&service, message(2, POST, "E4001")).await?;
    assert!(answers(&world, POST).is_empty());
    Ok(())
}

#[tokio::test]
async fn the_text_of_a_message_reaches_no_journal_and_no_file() -> Result<(), Fault> {
    let (journal, _guard) = Journal::open();
    let (world, service) = World::open("pasted-private").await?;
    world.fail("POST /channels/70/messages", 403, 50_013);
    for channel in [POST, COMMANDS] {
        hear(&service, message(2, channel, "serial KX-7781, E4001")).await?;
    }
    let lines = journal.take("");
    let refused = lines.iter().filter(|line| line.contains("code 50013"));
    assert_eq!(refused.count(), 1, "{lines:?}");
    for text in ["KX-7781", "refused\""] {
        assert!(!lines.iter().any(|line| line.contains(text)), "{lines:?}");
    }
    service.bot.store.close();
    for file in std::fs::read_dir(folder("pasted-private"))? {
        let path = file?.path();
        if path.is_file() {
            let kept = std::fs::read(&path)?;
            let found = kept.windows(7).any(|part| part == b"KX-7781");
            assert!(!found, "{}", path.display());
        }
    }
    Ok(())
}

#[tokio::test]
async fn without_the_right_to_read_messages_the_bot_starts_and_says_it_once() -> Result<(), Fault> {
    let (journal, _guard) = Journal::open();
    let (world, service) = World::open("pasted-intent").await?;
    assert!(!service.bot.reads_messages().await);
    assert_eq!(journal.take("message content").len(), 1);
    for flag in [1 << 18, 1 << 19] {
        world.application_flags(flag);
        assert!(service.bot.reads_messages().await);
    }
    assert!(journal.take("message content").is_empty());
    world.fail("GET /applications/@me", 500, 0);
    assert!(!service.bot.reads_messages().await);
    Ok(())
}

#[tokio::test]
async fn without_a_chosen_channel_no_message_is_asked_for() -> Result<(), Fault> {
    let (world, service) = World::open("no-codes").await?;
    world.application_flags(1 << 18);
    assert!(!service.bot.reads_messages().await);
    hear(&service, message(2, POST, "E4001")).await?;
    assert!(world.names().is_empty());
    Ok(())
}
