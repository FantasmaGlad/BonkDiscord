// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde_json::{Value, json};

use crate::journal::Journal;
use crate::support::{Fault, Service, command, is_private, text};
use crate::world::World;

const CHANNEL: u64 = 45;
const GUIDES: usize = 7;

fn inside(world: &World) -> Vec<Value> {
    world.rooms(|rooms| rooms.read(CHANNEL))
}

fn content(message: &Value) -> &str {
    message["content"].as_str().unwrap_or_default()
}

async fn ask(service: &Service, locale: &str, guide: Option<&str>) -> Result<Value, Fault> {
    let options: Vec<_> = guide.map(|guide| ("guide", guide)).into_iter().collect();
    let mut asked = command(1, "tutorial", &options);
    asked["locale"] = json!(locale);
    service.interact(&asked).await
}

fn link(answer: &Value) -> Option<&str> {
    answer["data"]["components"][0]["components"][0]["url"].as_str()
}

#[tokio::test]
async fn the_guides_are_listed_in_the_language_of_the_member() -> Result<(), Fault> {
    let (_, service) = World::open("tutorial").await?;
    let english = ask(&service, "en-US", None).await?;
    let french = ask(&service, "fr", None).await?;
    for (answer, root, title) in [
        (&english, "https://bonk-os.app/docs/", "Verify an ISO with"),
        (&french, "https://bonk-os.app/fr/docs/", "Vérifier une ISO"),
    ] {
        assert!(text(answer).contains(title), "{answer}");
        assert!(!is_private(answer));
        let links = text(answer).matches(&format!("](<{root}")).count();
        assert_eq!(links, GUIDES, "{answer}");
        assert_eq!(link(answer), Some(root));
    }
    Ok(())
}

#[tokio::test]
async fn one_guide_is_found_by_its_name_or_by_words() -> Result<(), Fault> {
    let (_, service) = World::open("tutorial-one").await?;
    for (locale, typed, expected) in [
        (
            "en-US",
            "verify-iso",
            "https://bonk-os.app/docs/verify-iso/",
        ),
        (
            "fr",
            "verify-iso",
            "https://bonk-os.app/fr/docs/verify-iso/",
        ),
        ("en-US", "sha-256", "https://bonk-os.app/docs/verify-iso/"),
        (
            "fr",
            "android",
            "https://bonk-os.app/fr/docs/bootable-usb-android/",
        ),
    ] {
        let answer = ask(&service, locale, Some(typed)).await?;
        assert_eq!(link(&answer), Some(expected), "{typed}: {answer}");
    }
    let none = ask(&service, "en-US", Some("knitting")).await?;
    assert!(
        is_private(&none) && text(&none).contains("No guide"),
        "{none}"
    );
    Ok(())
}

#[tokio::test]
async fn the_guides_complete_as_the_member_types() -> Result<(), Fault> {
    let (_, service) = World::open("tutorial-typed").await?;
    for (typed, expected) in [("", GUIDES), ("Vérifier", 1), ("knitting", 0)] {
        let mut asked = command(1, "tutorial", &[("guide", typed)]);
        asked["type"] = json!(4);
        asked["locale"] = json!("fr");
        asked["data"]["options"][0]["focused"] = json!(true);
        let answer = service.interact(&asked).await?;
        let choices = answer["data"]["choices"].as_array().map_or(0, Vec::len);
        assert_eq!(choices, expected, "{typed}: {answer}");
    }
    Ok(())
}

#[tokio::test]
async fn the_channel_holds_one_message_by_guide_and_no_copy() -> Result<(), Fault> {
    let (world, service) = World::open("tutorials").await?;
    assert!(service.bot.sync_tutorials().await);
    let written = inside(&world);
    assert_eq!(written.len(), GUIDES);
    for expected in [
        "**Make a bootable USB drive, one picture per step**",
        "<https://bonk-os.app/docs/write-usb/>",
        "**Créer une clé USB amorçable, une image par étape**",
        "<https://bonk-os.app/fr/docs/write-usb/>",
    ] {
        assert!(content(&written[0]).contains(expected), "{}", written[0]);
    }
    world.take();
    let again = world.restart("tutorials", &service.bot).await?;
    assert!(again.sync_tutorials().await);
    assert_eq!(world.names(), ["GET /channels/45/messages"]);
    assert_eq!(inside(&world), written);
    Ok(())
}

#[tokio::test]
async fn the_channel_is_brought_back_to_the_list() -> Result<(), Fault> {
    let (world, service) = World::open("tutorials-repair").await?;
    service.bot.sync_tutorials().await;
    let written = inside(&world);
    world.rooms(|rooms| {
        let old = content(&written[2]).replace("Linux", "Plan 9");
        rooms.rewrite(CHANNEL, 2, &old);
        rooms.rewrite(CHANNEL, 3, "**Old**\n<https://bonk-os.app/docs/old/>");
        rooms.say(CHANNEL, "100", &json!({"content": "An answer of the bot"}));
        rooms.say(CHANNEL, "100", &written[0]);
        rooms.say(CHANNEL, "9", &json!({"content": "a word of a person"}));
    });
    assert!(service.bot.sync_tutorials().await);
    let repaired = inside(&world);
    let own: Vec<&Value> = repaired
        .iter()
        .filter(|one| one["author"]["id"] == "100")
        .collect();
    assert_eq!(own.len(), GUIDES + 1, "{own:?}");
    let answers = own
        .iter()
        .filter(|one| content(one) == "An answer of the bot");
    assert_eq!(answers.count(), 1, "an answer is no guide");
    for known in &written {
        let same = own.iter().filter(|one| content(one) == content(known));
        assert_eq!(same.count(), 1, "{known}");
    }
    assert_eq!(repaired.len(), GUIDES + 2, "a person is left alone");
    Ok(())
}

#[tokio::test]
async fn a_channel_that_is_not_read_is_not_written() -> Result<(), Fault> {
    let (world, service) = World::open("tutorials-down").await?;
    world.fail("GET /channels/45/messages", 500, 0);
    assert!(!service.bot.sync_tutorials().await);
    assert!(inside(&world).is_empty());
    world.repair("GET /channels/45/messages");
    world.rooms(|rooms| {
        for _ in 0..100 {
            rooms.say(CHANNEL, "9", &json!({"content": "crowd"}));
        }
    });
    assert!(!service.bot.sync_tutorials().await);
    assert_eq!(
        inside(&world).len(),
        100,
        "older messages may hold the guides"
    );
    Ok(())
}

#[tokio::test]
async fn a_channel_with_another_use_is_named_and_left_alone() -> Result<(), Fault> {
    let (journal, _guard) = Journal::open();
    let (world, service) = World::open("tutorials-shared").await?;
    service.bot.sync_tutorials().await;
    assert!(world.names().is_empty());
    let told = journal.take("the channel of the guides has another use");
    assert_eq!(told.len(), 1, "{told:?}");
    Ok(())
}
