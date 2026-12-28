// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use bot_core::moment;
use bot_store::Subscription;
use serde_json::{Value, json};
use twilight_model::id::Id;

use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, Service, announce, buttons, command, fresh, interaction, text};
use crate::world::World;

const MANAGER: &str = "32";

fn at(server: &str, mut asked: Value, language: &str) -> Value {
    asked["guild_id"] = json!(server);
    asked["guild_locale"] = json!("en-US");
    asked["locale"] = json!(language);
    asked
}

fn manager(kind: u8, data: Value) -> Value {
    at("300", interaction(5, kind, MANAGER, data), "fr")
}

async fn press(service: &Service, id: &str, chosen: &[&str]) -> Result<Value, Fault> {
    let kind = if chosen.is_empty() { 2 } else { 3 };
    let data = json!({"component_type": kind, "custom_id": id, "values": chosen});
    service.interact(&manager(3, data)).await
}

async fn open(service: &Service) -> Result<Value, Fault> {
    let data = json!({"id": "1", "type": 1, "name": "setup", "options": []});
    service.interact(&manager(2, data)).await
}

async fn write(service: &Service, typed: &str) -> Result<Value, Fault> {
    let input = json!({"type": 4, "id": 2, "custom_id": "systems", "value": typed});
    let label = json!({"type": 18, "id": 1, "component": input});
    let data = json!({"custom_id": "setup:typed", "components": [label]});
    service.interact(&manager(5, data)).await
}

#[tokio::test]
async fn a_server_is_set_up_from_an_empty_screen_to_its_first_announcement() -> Result<(), Fault> {
    let (world, service) = World::open("setup").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    let screen = open(&service).await?;
    assert!(text(&screen).contains("Aucune annonce"), "{screen}");
    assert_eq!(
        buttons(&screen),
        ["setup:add", "setup:language", "setup:data"]
    );
    press(&service, "setup:add", &["catalog"]).await?;
    let window = press(&service, "setup:systems", &[]).await?;
    assert_eq!(
        (&window["type"], &window["data"]["custom_id"]),
        (&json!(9), &json!("setup:typed"))
    );
    let wrong = write(&service, "fedora, plan 9").await?;
    assert_eq!(wrong["type"], 7);
    assert!(
        text(&wrong).contains("laissé de côté : plan 9")
            && text(&wrong).contains("Systèmes : Fedora")
    );
    let right = write(&service, "Fedora x64").await?;
    assert!(text(&right).contains("Systèmes : Fedora x86_64"), "{right}");
    let closed = press(&service, "setup:channel", &["61"]).await?;
    assert!(text(&closed).contains("<#61>"));
    let refused = press(&service, "setup:save", &[]).await?;
    assert!(
        text(&refused).contains("Il manque au robot dans <#61> : Envoyer des messages."),
        "{refused}"
    );
    assert!(bot.store.subscriptions(300).is_empty());
    press(&service, "setup:channel", &["60"]).await?;
    press(&service, "setup:role", &["301"]).await?;
    world.take();
    let tried = press(&service, "setup:try", &[]).await?;
    assert!(
        text(&tried).contains("exemple est envoyé dans <#60>"),
        "{tried}"
    );
    let calls = world.take();
    let (_, sample) = calls
        .iter()
        .find(|(call, _)| call == "POST /channels/60/messages")
        .ok_or("no sample")?;
    assert_eq!(
        sample["allowed_mentions"],
        json!({"parse": [], "roles": []})
    );
    let saved = press(&service, "setup:save", &[]).await?;
    assert!(
        text(&saved).contains("est enregistrée") && text(&saved).contains("ne notifie personne"),
        "{saved}"
    );
    let mut known = bot.store.subscriptions(300).remove(0);
    known.since -= 60;
    bot.store.save_subscription(known, moment::now());
    world.take();
    bot.take_catalog(second)?;
    announce(bot, 0).await;
    let calls = world.take();
    let sent = calls
        .iter()
        .find(|(call, _)| call == "POST /channels/60/messages");
    let sent = sent.ok_or("nothing is announced")?.1.to_string();
    assert!(
        sent.contains("Nouvelles versions") && sent.contains("fedora 44"),
        "{sent}"
    );
    Ok(())
}

#[tokio::test]
async fn an_announcement_changes_then_goes_and_the_data_with_it() -> Result<(), Fault> {
    let (_, service) = World::open("change").await?;
    let bot = &service.bot;
    bot.take_catalog(two_publications().0)?;
    for topic in ["release", "incident"] {
        press(&service, "setup:add", &[topic]).await?;
        press(&service, "setup:channel", &["60"]).await?;
        press(&service, "setup:save", &[]).await?;
    }
    let own = bot.store.subscriptions(300);
    assert_eq!(own.len(), 2);
    let id = own[0].id.to_string();
    press(&service, "setup:change", &[&id]).await?;
    press(&service, "setup:remove", &[]).await?;
    assert_eq!(
        bot.store.subscriptions(300).len(),
        2,
        "a removal is confirmed"
    );
    press(&service, "setup:remove_sure", &[]).await?;
    assert_eq!(bot.store.subscriptions(300).len(), 1);
    let other = bot.store.subscriptions(200)[0].id.to_string();
    let stolen = press(&service, "setup:change", &[&other]).await?;
    assert!(
        text(&stolen).contains("Bonk sur ce serveur"),
        "another server stays shut"
    );
    press(&service, "setup:language", &["en"]).await?;
    assert_eq!(bot.store.server_language(300).as_deref(), Some("en"));
    let sure = press(&service, "setup:erase", &[]).await?;
    assert!(text(&sure).contains("irréversible"));
    press(&service, "setup:erase_sure", &[]).await?;
    assert!(bot.store.subscriptions(300).is_empty() && bot.store.server_language(300).is_none());
    assert_eq!(
        bot.store.subscriptions(200).len(),
        2,
        "the others keep theirs"
    );
    let late = press(&service, "setup:save", &[]).await?;
    assert!(text(&late).contains("a expiré"), "{late}");
    Ok(())
}

#[tokio::test]
async fn a_foreign_channel_is_refused_and_attempts_are_limited() -> Result<(), Fault> {
    let (world, service) = World::open("foreign").await?;
    press(&service, "setup:add", &["incident"]).await?;
    press(&service, "setup:channel", &["62"]).await?;
    for action in ["setup:save", "setup:try"] {
        let refused = press(&service, action, &[]).await?;
        assert!(text(&refused).contains("dans <#62> :"), "{refused}");
    }
    assert!(service.bot.store.subscriptions(300).is_empty());
    press(&service, "setup:channel", &["60"]).await?;
    for _ in 0..5 {
        press(&service, "setup:try", &[]).await?;
    }
    let last = press(&service, "setup:try", &[]).await?;
    assert!(text(&last).contains("Trop de commandes"), "{last}");
    let calls = world.take();
    let sent = calls.iter().map(|(call, _)| call.as_str());
    let sent: Vec<&str> = sent.filter(|call| call.starts_with("POST ")).collect();
    assert_eq!(sent, ["POST /channels/60/messages"; 3]);
    Ok(())
}

#[tokio::test]
async fn only_managers_set_the_bot_up() -> Result<(), Fault> {
    let (_, service) = World::open("managers").await?;
    let mut asked = at("300", command(9, "setup", &[]), "en-US");
    let answer = service.interact(&asked).await?;
    assert!(text(&answer).contains("Manage Server"), "{answer}");
    asked["member"]["permissions"] = json!("8");
    assert!(text(&service.interact(&asked).await?).contains("Bonk on this server"));
    let data = json!({"component_type": 2, "custom_id": "setup:erase_sure"});
    let forged = at("300", interaction(9, 3, "0", data), "en-US");
    assert!(text(&service.interact(&forged).await?).contains("Manage Server"));
    Ok(())
}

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
    if opened_before {
        press(&service, "setup:change", &[&id.to_string()]).await?;
    }
    let message = "POST /channels/60/messages";
    world.fail(message, 404, 10_003);
    bot.take_catalog(catalog(now - 1, &versions(44)))?;
    announce(bot, 0).await;
    assert_eq!(bot.store.waiting(), 1, "it is paused");
    bot.take_catalog(catalog(now, &versions(45)))?;
    announce(bot, 0).await;
    world.repair(message);
    if !opened_before {
        press(&service, "setup:change", &[&id.to_string()]).await?;
    }
    let saved = press(&service, "setup:save", &[]).await?;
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
