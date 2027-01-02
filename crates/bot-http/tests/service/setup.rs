// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use bot_store::Subscription;
use serde_json::{Value, json};

use crate::shelf::{catalog, image, two_publications};
use crate::support::{Fault, Service, announce, buttons, command, interaction, text};
use crate::world::World;

const MANAGER: &str = "32";
const FIRST: u64 = 5;

fn at(server: &str, mut asked: Value, language: &str) -> Value {
    asked["guild_id"] = json!(server);
    asked["guild_locale"] = json!("en-US");
    asked["locale"] = json!(language);
    asked
}

async fn press_as(
    service: &Service,
    member: u64,
    screen: &Value,
    action: &str,
    chosen: &[&str],
) -> Result<Value, Fault> {
    let action = format!("setup:{action}");
    let mut known = buttons(screen).into_iter();
    let id = known.find(|id| *id == action || id.starts_with(&format!("{action}:")));
    let id = id.ok_or_else(|| format!("no {action}: {screen}"))?;
    let kind = if chosen.is_empty() { 2 } else { 3 };
    let data = json!({"component_type": kind, "custom_id": id, "values": chosen});
    service.interact(&manager(member, 3, data)).await
}

fn manager(member: u64, kind: u8, data: Value) -> Value {
    at("300", interaction(member, kind, MANAGER, data), "fr")
}

pub async fn press(
    service: &Service,
    screen: &Value,
    action: &str,
    chosen: &[&str],
) -> Result<Value, Fault> {
    press_as(service, FIRST, screen, action, chosen).await
}

async fn open_as(service: &Service, member: u64) -> Result<Value, Fault> {
    let data = json!({"id": "1", "type": 1, "name": "setup", "options": []});
    service.interact(&manager(member, 2, data)).await
}

pub async fn open(service: &Service) -> Result<Value, Fault> {
    open_as(service, FIRST).await
}

pub async fn change(service: &Service, id: u64) -> Result<Value, Fault> {
    let home = open(service).await?;
    press(service, &home, "change", &[&id.to_string()]).await
}

async fn add_as(
    service: &Service,
    member: u64,
    topic: &str,
    channel: &str,
) -> Result<Value, Fault> {
    let home = open_as(service, member).await?;
    let draft = press_as(service, member, &home, "add", &[topic]).await?;
    press_as(service, member, &draft, "channel", &[channel]).await
}

async fn add(service: &Service, topic: &str, channel: &str) -> Result<Value, Fault> {
    add_as(service, FIRST, topic, channel).await
}

async fn write(service: &Service, window: &Value, typed: &str) -> Result<Value, Fault> {
    let input = json!({"type": 4, "id": 2, "custom_id": "systems", "value": typed});
    let label = json!({"type": 18, "id": 1, "component": input});
    let data = json!({"custom_id": window["data"]["custom_id"], "components": [label]});
    service.interact(&manager(FIRST, 5, data)).await
}

fn incident(server: u64, now: u64) -> Subscription {
    Subscription {
        server,
        channel: 60,
        topic: "incident".to_owned(),
        since: now,
        ..Subscription::default()
    }
}

#[tokio::test]
async fn an_empty_screen_leads_to_an_announcement_the_bot_can_send() -> Result<(), Fault> {
    let (_, service) = World::open("setup").await?;
    let bot = &service.bot;
    bot.take_catalog(two_publications().0)?;
    let screen = open(&service).await?;
    assert!(text(&screen).contains("Aucune annonce"), "{screen}");
    assert_eq!(
        buttons(&screen),
        ["setup:add", "setup:language", "setup:data"]
    );
    let draft = press(&service, &screen, "add", &["catalog"]).await?;
    let window = press(&service, &draft, "systems", &[]).await?;
    assert_eq!(window["type"], 9);
    let wrong = write(&service, &window, "fedora, plan 9").await?;
    assert_eq!(wrong["type"], 7);
    assert!(
        text(&wrong).contains("laissé de côté : plan 9")
            && text(&wrong).contains("Systèmes : Fedora")
    );
    let right = write(&service, &window, "Fedora x64").await?;
    assert!(text(&right).contains("Systèmes : Fedora x86_64"), "{right}");
    let closed = press(&service, &draft, "channel", &["61"]).await?;
    assert!(text(&closed).contains("<#61>"));
    let refused = press(&service, &closed, "save", &[]).await?;
    assert!(
        text(&refused).contains("Il manque au robot dans <#61> : Envoyer des messages."),
        "{refused}"
    );
    assert!(bot.store.subscriptions(300).is_empty());
    Ok(())
}

#[tokio::test]
async fn an_announcement_is_tried_saved_then_sent() -> Result<(), Fault> {
    let (world, service) = World::open("first-announcement").await?;
    let bot = &service.bot;
    let (first, second) = two_publications();
    bot.take_catalog(first)?;
    let draft = add(&service, "catalog", "60").await?;
    let window = press(&service, &draft, "systems", &[]).await?;
    write(&service, &window, "Fedora x64").await?;
    press(&service, &draft, "role", &["301"]).await?;
    world.take();
    let tried = press(&service, &draft, "try", &[]).await?;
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
    let content = sample["content"].as_str().unwrap_or_default();
    assert!(
        content.contains("<https://example.org/catalog/>"),
        "{sample}"
    );
    let saved = press(&service, &draft, "save", &[]).await?;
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
        let draft = add(&service, topic, "60").await?;
        press(&service, &draft, "save", &[]).await?;
    }
    let own = bot.store.subscriptions(300);
    assert_eq!(own.len(), 2);
    let draft = change(&service, own[0].id).await?;
    let sure = press(&service, &draft, "remove", &[]).await?;
    assert_eq!(
        bot.store.subscriptions(300).len(),
        2,
        "a removal is confirmed"
    );
    press(&service, &sure, "remove_sure", &[]).await?;
    assert_eq!(bot.store.subscriptions(300).len(), 1);
    let stolen = change(&service, bot.store.subscriptions(200)[0].id).await?;
    assert!(
        text(&stolen).contains("Bonk sur ce serveur"),
        "another server stays shut"
    );
    press(&service, &stolen, "language", &["en"]).await?;
    assert_eq!(bot.store.server_language(300).as_deref(), Some("en"));
    let late = change(&service, own[1].id).await?;
    let data = press(&service, &stolen, "data", &[]).await?;
    let sure = press(&service, &data, "erase", &[]).await?;
    assert!(
        text(&sure).contains("Effacer 1 annonce et") && text(&sure).contains("irréversible"),
        "{sure}"
    );
    press(&service, &sure, "erase_sure", &[]).await?;
    assert!(bot.store.subscriptions(300).is_empty() && bot.store.server_language(300).is_none());
    assert_eq!(
        bot.store.subscriptions(200).len(),
        2,
        "the others keep theirs"
    );
    let late = press(&service, &late, "save", &[]).await?;
    assert!(text(&late).contains("a expiré"), "{late}");
    Ok(())
}

#[tokio::test]
async fn a_foreign_channel_is_refused_and_attempts_are_limited() -> Result<(), Fault> {
    let (world, service) = World::open("foreign").await?;
    let draft = add(&service, "incident", "62").await?;
    for action in ["save", "try"] {
        let refused = press(&service, &draft, action, &[]).await?;
        assert!(text(&refused).contains("dans <#62> :"), "{refused}");
    }
    assert!(service.bot.store.subscriptions(300).is_empty());
    press(&service, &draft, "channel", &["60"]).await?;
    for _ in 0..5 {
        press(&service, &draft, "try", &[]).await?;
    }
    let last = press(&service, &draft, "try", &[]).await?;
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
async fn a_screen_acts_on_its_own_announcement_or_on_none() -> Result<(), Fault> {
    let (_, service) = World::open("two-screens").await?;
    let store = &service.bot.store;
    service.bot.take_catalog(two_publications().0)?;
    for topic in ["catalog", "incident"] {
        let draft = add(&service, topic, "60").await?;
        press(&service, &draft, "save", &[]).await?;
    }
    let own = store.subscriptions(300);
    let first = change(&service, own[0].id).await?;
    let sure = press(&service, &first, "remove", &[]).await?;
    assert!(
        text(&sure).contains("Changements du catalogue dans <#60>"),
        "{sure}"
    );
    let window = press(&service, &first, "systems", &[]).await?;
    let second = change(&service, own[1].id).await?;
    for (action, chosen) in [
        ("channel", vec!["61"]),
        ("role", vec!["301"]),
        ("systems", vec![]),
        ("save", vec![]),
        ("try", vec![]),
        ("remove", vec![]),
    ] {
        let stale = press(&service, &first, action, &chosen).await?;
        assert!(text(&stale).contains("a expiré"), "{action}: {stale}");
    }
    let stale = press(&service, &sure, "remove_sure", &[]).await?;
    assert!(text(&stale).contains("a expiré"), "{stale}");
    assert!(text(&write(&service, &window, "fedora").await?).contains("a expiré"));
    assert_eq!(store.subscriptions(300), own, "nothing changed");
    let sure = press(&service, &second, "remove", &[]).await?;
    let back = press(&service, &sure, "draft", &[]).await?;
    assert!(text(&back).contains("Pannes du robot") && text(&back).contains("<#60>"));
    press(&service, &sure, "remove_sure", &[]).await?;
    assert_eq!(store.subscriptions(300), own[..1]);
    Ok(())
}

#[tokio::test]
async fn a_removal_names_what_is_saved_not_what_is_drafted() -> Result<(), Fault> {
    let (_, service) = World::open("named-removal").await?;
    let now = moment::now();
    service.bot.store.set_server_language(300, "fr");
    let id = service.bot.store.save_subscription(incident(300, now), now);
    let draft = change(&service, id).await?;
    let moved = press(&service, &draft, "channel", &["61"]).await?;
    let sure = press(&service, &moved, "remove", &[]).await?;
    assert!(text(&sure).contains("Pannes du robot dans <#60>"), "{sure}");
    Ok(())
}

#[tokio::test]
async fn a_double_click_saves_once() -> Result<(), Fault> {
    let (_, service) = World::open("double-click").await?;
    let draft = add(&service, "incident", "60").await?;
    let click = || press(&service, &draft, "save", &[]);
    let (one, other) = tokio::try_join!(click(), click())?;
    let saved = [&one, &other].map(|answer| text(answer).contains("est enregistrée"));
    assert_eq!(saved.iter().filter(|saved| **saved).count(), 1);
    assert_eq!(service.bot.store.subscriptions(300).len(), 1);
    Ok(())
}

#[tokio::test]
async fn two_managers_do_not_pass_the_limit_together() -> Result<(), Fault> {
    let (_, service) = World::open("full").await?;
    let store = &service.bot.store;
    let now = moment::now();
    store.set_server_language(300, "fr");
    for _ in 0..9 {
        store.save_subscription(incident(300, now), now);
    }
    let one = add_as(&service, 5, "release", "60").await?;
    let other = add_as(&service, 6, "release", "60").await?;
    let (one, other) = tokio::try_join!(
        press_as(&service, 5, &one, "save", &[]),
        press_as(&service, 6, &other, "save", &[])
    )?;
    assert_eq!(store.subscriptions(300).len(), 10);
    let full = [&one, &other].map(|answer| text(answer).contains("10 annonces au plus"));
    assert_eq!(
        full.iter().filter(|full| **full).count(),
        1,
        "{one} {other}"
    );
    let known = change(&service, store.subscriptions(300)[0].id).await?;
    let saved = press(&service, &known, "save", &[]).await?;
    assert!(text(&saved).contains("est enregistrée"), "{saved}");
    Ok(())
}

#[tokio::test]
async fn each_sample_has_its_own_number() -> Result<(), Fault> {
    let (world, service) = World::open("samples").await?;
    let draft = add(&service, "incident", "60").await?;
    world.take();
    for _ in 0..2 {
        press(&service, &draft, "try", &[]).await?;
    }
    let sent: Vec<Value> = world
        .take()
        .into_iter()
        .filter(|(call, _)| call == "POST /channels/60/messages")
        .map(|(_, body)| body["nonce"].clone())
        .collect();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].is_string() && sent[0] != sent[1], "{sent:?}");
    Ok(())
}

#[tokio::test]
async fn unknown_systems_leave_the_filter_as_it_was() -> Result<(), Fault> {
    let (_, service) = World::open("typo").await?;
    let now = moment::now();
    let images = [image(1, "fedora", "43", "x86_64")];
    service.bot.take_catalog(catalog(now, &images))?;
    let draft = add(&service, "catalog", "60").await?;
    let window = press(&service, &draft, "systems", &[]).await?;
    for (typed, expected) in [
        ("fedora", "Systèmes : Fedora"),
        ("fedroa, plan 9", "Systèmes : Fedora"),
        ("", "Systèmes : tous les systèmes"),
    ] {
        let answer = write(&service, &window, typed).await?;
        assert!(text(&answer).contains(expected), "{typed}: {answer}");
        assert_eq!(text(&answer).contains("laissé de côté"), typed.len() > 6);
    }
    Ok(())
}

#[tokio::test]
async fn a_refusal_is_not_told_as_an_outage() -> Result<(), Fault> {
    let (world, service) = World::open("refused-sample").await?;
    let draft = add(&service, "incident", "60").await?;
    let (message, roles) = ("POST /channels/60/messages", "GET /guilds/300/roles");
    for (call, status, code, expected) in [
        (message, 403, 50_013, "ne peut pas écrire dans <#60>"),
        (message, 500, 0, "n'a pas répondu"),
        (roles, 403, 50_001, "ne peut pas écrire dans <#60>"),
        (roles, 500, 0, "n'a pas répondu"),
    ] {
        world.fail(call, status, code);
        let answer = press(&service, &draft, "try", &[]).await?;
        assert!(
            text(&answer).contains(expected),
            "{call} {status}: {answer}"
        );
        world.repair(call);
    }
    Ok(())
}
