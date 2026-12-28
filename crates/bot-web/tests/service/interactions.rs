// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, command, interaction, is_private, service, text};
use crate::world::World;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn discord_checks_the_address() -> Result<(), Fault> {
    let service = service("ping").await?;
    let mut ping = interaction(1, 1, "0", json!(null));
    ping["guild_id"] = json!(null);
    assert_eq!(service.interact(&ping).await?, json!({"type": 1}));
    let unsigned = Request::post("/interactions").body(Body::from("{\"type\":1}"))?;
    assert_eq!(service.send(unsigned).await?.0, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn a_command_runs_on_the_chosen_machine() -> Result<(), Fault> {
    let service = service("run").await?;
    let options = [
        ("command", "bonk list --all"),
        ("machine", "windows-laptop"),
    ];
    let answer = service.interact(&command(1, "run", &options)).await?;
    assert_eq!(answer["type"], 4, "{answer}");
    assert!(text(&answer).contains(r"\\.\PhysicalDrive1"), "{answer}");
    assert!(text(&answer).contains("Exit code 0."));
    assert!(!is_private(&answer));
    assert_eq!(answer["data"]["allowed_mentions"], json!({"parse": []}));
    assert!(answer.to_string().contains("delete:1"));
    assert_eq!(service.bot.store.usage().all_time(), 1);
    Ok(())
}

#[tokio::test]
async fn a_failed_command_offers_its_explanation() -> Result<(), Fault> {
    let service = service("explain").await?;
    let options = [("command", "write nothing linux.iso --dry-run")];
    let answer = service.interact(&command(1, "run", &options)).await?;
    assert!(answer.to_string().contains("explain:E1003"), "{answer}");
    let press = json!({"component_type": 2, "custom_id": "explain:E1003"});
    let answer = service.interact(&interaction(1, 3, "0", press)).await?;
    assert!(text(&answer).contains("Disk not found") && is_private(&answer));
    Ok(())
}

#[tokio::test]
async fn refusals_are_private_and_bounded() -> Result<(), Fault> {
    let service = service("refusals").await?;
    let shell = service
        .interact(&command(1, "run", &[("command", "list | cat /etc/passwd")]))
        .await?;
    assert!(text(&shell).contains("shell") && is_private(&shell));
    let mark = [("command", "list ` list")];
    let answer = service.interact(&command(1, "run", &mark)).await?;
    assert!(
        text(&answer).starts_with("A backtick belongs") && !text(&answer).contains("``"),
        "{answer}"
    );
    let mut refused = 0;
    for size in 1..=8 {
        let line = format!("hash linux.iso --quiet --size {size}");
        let answer = service
            .interact(&command(2, "run", &[("command", &line)]))
            .await?;
        refused += u32::from(text(&answer).starts_with("Too many commands"));
    }
    assert_eq!(refused, 3);
    let mut foreign = command(3, "help", &[]);
    foreign["guild_id"] = json!("666");
    assert!(text(&service.interact(&foreign).await?).contains("does not serve"));
    Ok(())
}

#[tokio::test]
async fn a_button_removes_an_answer_for_its_author_or_a_moderator() -> Result<(), Fault> {
    let (world, service) = World::open("remove").await?;
    let press = |author, permissions: &str| {
        let data = json!({"component_type": 2, "custom_id": "delete:1"});
        interaction(author, 3, permissions, data)
    };
    let answer = service.interact(&press(2, "0")).await?;
    assert!(
        text(&answer).contains("Only its author or a moderator"),
        "{answer}"
    );
    let moderator = (1_u64 << 13).to_string();
    for (author, permissions) in [(1, "0"), (2, moderator.as_str())] {
        assert_eq!(
            service.interact(&press(author, permissions)).await?["type"],
            6
        );
        service.bot.work.finish(Duration::from_secs(5)).await;
        assert_eq!(world.names(), ["DELETE /webhooks/100/t/messages/@original"]);
    }
    Ok(())
}

#[tokio::test]
async fn a_late_answer_keeps_its_limits() -> Result<(), Fault> {
    let (world, service) = World::open("late").await?;
    let ask = |number: u64| {
        let options = json!([{"name": "number", "type": 4, "value": number}]);
        let data = json!({"id": "1", "type": 1, "name": "issue", "options": options});
        interaction(1, 2, "0", data)
    };
    world.github(
        "repos/nobody/Bonk/issues/7",
        json!({"number": 7, "title": "Sleep [here](https://evil.example)", "body": "<@2>", "html_url": "https://example.org/7",
            "user": {"login": "ada", "type": "User"}, "state": "open"}),
    );
    world.slow_github(Duration::from_millis(2300));
    assert_eq!(service.interact(&ask(7)).await?["type"], 5);
    service.bot.work.finish(Duration::from_secs(9)).await;
    let calls = world.take();
    assert_eq!(calls[0].0, "PATCH /webhooks/100/t/messages/@original");
    assert_eq!(calls[0].1["allowed_mentions"], json!({"parse": []}));
    assert_eq!(calls[0].1["flags"], 4);
    let shown = calls[0].1["content"].as_str().unwrap_or_default();
    assert!(
        !shown.contains("[here]") && !shown.contains("<@2>"),
        "{shown}"
    );

    assert_eq!(service.interact(&ask(8)).await?["type"], 5);
    service.bot.work.finish(Duration::from_secs(9)).await;
    let calls = world.take();
    assert_eq!(calls[0].0, "DELETE /webhooks/100/t/messages/@original");
    assert_eq!(calls[1].0, "POST /webhooks/100/t");
    assert_eq!(calls[1].1["flags"], 68, "for its author alone");
    let hour = bot_core::moment::hour_now();
    let median = service.bot.store.health().latency(hour, 50);
    assert!(
        median > Some(2000),
        "a late answer counts whole: {median:?}"
    );
    Ok(())
}

#[tokio::test]
async fn completion_follows_what_is_typed() -> Result<(), Fault> {
    let service = service("complete").await?;
    let data = json!({"id": "1", "type": 1, "name": "explain",
        "options": [{"name": "code", "type": 3, "value": "not found", "focused": true}]});
    let answer = service.interact(&interaction(1, 4, "0", data)).await?;
    assert_eq!(answer["type"], 8);
    assert_eq!(answer["data"]["choices"][0]["value"], "E1003");
    Ok(())
}
