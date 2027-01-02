// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::http::StatusCode;
use bot_core::moment;
use bot_github::Event;
use serde_json::{Value, json};

use crate::shelf::{catalog, image};
use crate::support::{
    Fault, Service, buttons, click, command, interaction, is_private, service, text,
};
use crate::world::World;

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
    assert!(service.bot.take_catalog(catalog(moment::now(), &images))?);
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
    assert_eq!(known, ["image:", "find:1:1:Debian||||||"]);
    let other = service.interact(&click(2, &known[1], &[])).await?;
    assert_eq!(other["type"], 4, "the page of another member stays");
    assert!(text(&other).contains("Only the member who searched") && is_private(&other));
    let next = service.interact(&click(1, &known[1], &[])).await?;
    assert_eq!(next["type"], 7);
    assert!(text(&next).contains("page 2 of 2"), "{next}");
    let shown = service
        .interact(&click(2, "image:", &["debian-4-x86_64"]))
        .await?;
    assert!(text(&shown).contains("**debian 4 x86_64**") && is_private(&shown));
    let none = service
        .interact(&command(1, "find", &[("arch", "riscv64")]))
        .await?;
    assert!(text(&none).contains("Remove one") && is_private(&none));
    for wrong in ["find:x", "find:1:Debian||||||"] {
        let answer = service.interact(&click(1, wrong, &[])).await?;
        assert_eq!(answer["type"], 4, "{wrong}");
        assert!(text(&answer).contains("has expired") && is_private(&answer));
    }
    Ok(())
}

#[tokio::test]
async fn an_architecture_has_the_same_names_everywhere() -> Result<(), Fault> {
    let service = service("aliases").await?;
    let images = [
        image(1, "debian", "13", "aarch64"),
        image(2, "fedora", "43", "x86_64"),
    ];
    service.bot.take_catalog(catalog(moment::now(), &images))?;
    for (typed, title) in [("arm64", "debian 13"), ("AMD64", "fedora 43")] {
        let find = command(1, "find", &[("arch", typed)]);
        let answer = service.interact(&find).await?;
        assert!(
            text(&answer).starts_with("**1 image**") && text(&answer).contains(title),
            "{typed}: {answer}"
        );
    }
    let follow = command(1, "follow", &[("system", "debian"), ("arch", "ARM64")]);
    let answer = service.interact(&follow).await?;
    assert!(text(&answer).contains("Debian on aarch64"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn a_loaded_catalog_without_an_image_is_not_missing() -> Result<(), Fault> {
    let service = service("no-image").await?;
    service.bot.take_catalog(catalog(moment::now(), &[]))?;
    let hash = "ab".repeat(32);
    for (name, options, expected) in [
        ("image", vec![("name", "debian")], "No image of the catalog"),
        (
            "compare",
            vec![("first", "a"), ("second", "b")],
            "Choose two images",
        ),
        ("find", vec![], "Remove one"),
        ("hash", vec![("sha256", hash.as_str())], "UNKNOWN"),
    ] {
        let answer = service.interact(&command(1, name, &options)).await?;
        assert!(text(&answer).contains(expected), "{name}: {answer}");
    }
    Ok(())
}

#[tokio::test]
async fn a_long_list_of_hashes_keeps_its_total_and_shows_the_wrong_ones_first() -> Result<(), Fault>
{
    let service = loaded("many-hashes").await?;
    let official = (0..20).map(|n| format!("{n:064x}"));
    let unknown = (100..120).map(|n| format!("{n:064x}"));
    let different = format!("{}  debian-4-x86_64.iso", "ab".repeat(32));
    let hashes: Vec<String> = official.chain(unknown).chain([different]).collect();
    for (locale, wrong, total, date) in [
        (
            "en-US",
            "DIFFERENT",
            "41 hashes: 20 official, 0 replaced, 1 different, 20 unknown, 0 not confirmed.",
            "signed catalog of",
        ),
        (
            "fr",
            "DIFFÉRENTE",
            "41 empreintes : 20 officielles, 0 remplacées, 1 différentes, 20 inconnues, 0 non confirmées.",
            "catalogue signé du",
        ),
    ] {
        let mut asked = command(1, "hash", &[("sha256", &hashes.join("\n"))]);
        asked["locale"] = json!(locale);
        let answer = service.interact(&asked).await?;
        let shown = text(&answer);
        assert!(shown.chars().count() <= 2000);
        assert!(
            shown
                .lines()
                .next()
                .is_some_and(|line| line.contains(wrong))
        );
        assert!(shown.contains(total) && shown.contains(date), "{shown}");
        let listed = shown.lines().filter(|line| line.starts_with('`')).count();
        assert!(listed > 5, "{shown}");
        let hidden = format!("\n{} ", hashes.len() - listed);
        assert!(shown.contains(&hidden), "{listed}: {shown}");
    }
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
        text(&answer)
            .contains("2 hashes: 1 official, 0 replaced, 0 different, 1 unknown, 0 not confirmed."),
        "{answer}"
    );
    let old = service.bot.knowledge.catalog();
    assert!(!old.is_expired(moment::now()) && old.is_expired(old.expires()));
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
async fn a_gateway_closed_for_good_is_told_everywhere() -> Result<(), Fault> {
    let (world, service) = World::open("closed-gateway").await?;
    let bot = &service.bot;
    bot.set_connected(true);
    bot.beat(100);
    assert_eq!(service.get("/ping").await?.0, StatusCode::OK);
    bot.lose_gateway().await;
    let calls = world.take();
    assert_eq!(calls[0].0, "POST /channels/5/messages");
    assert!(calls[0].1.to_string().contains("mentions are not answered"));
    for minute in 101..104 {
        bot.beat(minute);
    }
    let (status, _) = service.get("/ping").await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let api: Value = serde_json::from_str(&service.get("/api").await?.1)?;
    assert_eq!(api["parts"]["discord"], false);
    let (_, feed) = service.get("/incidents.atom").await?;
    assert!(feed.contains("<title>Discord: ") && feed.contains("Duration: still open."));
    let answer = service.interact(&command(1, "help", &[])).await?;
    assert_eq!(answer["type"], 4);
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

#[tokio::test]
async fn a_french_member_reads_french() -> Result<(), Fault> {
    let service = loaded("french").await?;
    let ask = |name: &str, options: &[(&str, &str)]| {
        let mut asked = command(1, name, options);
        asked["locale"] = json!("fr");
        asked
    };
    let hash = format!("{:064x}", 4);
    for (name, options, expected) in [
        (
            "find",
            vec![("system", "Debian")],
            "**10 images**, page 1 sur 2",
        ),
        ("image", vec![("name", "debian 4")], "2,0 Go, stable"),
        (
            "hash",
            vec![("sha256", hash.as_str())],
            "le fichier de son [éditeur]",
        ),
        ("run", vec![("command", "list | cat")], "relève d'un shell"),
        ("run", vec![("command", "gui")], "elle ouvre une fenêtre"),
        ("run", vec![("command", "list")], "**PC portable Linux**"),
        ("machines", vec![], "Serveur Linux: disque système SATA"),
        ("packages", vec![("manager", "apt")], "**APT : Debian"),
        ("help", vec![], "`/run` Lancer une commande bonk"),
        (
            "follow",
            vec![("system", "fedora")],
            "Vous suivez **Fedora**",
        ),
        ("unfollow", vec![], "votre identifiant est effacé"),
    ] {
        let answer = service.interact(&ask(name, &options)).await?;
        assert!(text(&answer).contains(expected), "{name}: {answer}");
    }
    let mut start = ask("recommend", &[]);
    let answer = service.interact(&start).await?;
    assert!(answer.to_string().contains("Serveurs"), "{answer}");
    start["locale"] = json!("de");
    let answer = service.interact(&start).await?;
    assert!(text(&answer).contains("What will the computer"), "{answer}");
    Ok(())
}
