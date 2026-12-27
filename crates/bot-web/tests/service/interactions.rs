// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, command, interaction, is_private, service, text};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;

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
    foreign["guild_id"] = json!("999");
    assert!(text(&service.interact(&foreign).await?).contains("Bonk server only"));
    Ok(())
}

#[tokio::test]
async fn moderation_needs_the_permission_and_spares_the_team() -> Result<(), Fault> {
    let service = service("moderation").await?;
    let data = |permissions: &str| {
        json!({"id": "1", "type": 1, "name": "ban",
            "options": [{"name": "member", "type": 6, "value": "9"}, {"name": "reason", "type": 3, "value": "spam"}],
            "resolved": {"members": {"9": {"avatar": null, "communication_disabled_until": null, "flags": 0,
                "joined_at": "2026-01-01T00:00:00.000000+00:00", "nick": null, "pending": false,
                "permissions": permissions, "premium_since": null, "roles": []}}}})
    };
    let answer = service.interact(&interaction(1, 2, "0", data("0"))).await?;
    assert!(
        text(&answer).contains("permission you do not have"),
        "{answer}"
    );
    let moderator = (1_u64 << 40).to_string();
    let answer = service
        .interact(&interaction(1, 2, "4", data(&moderator)))
        .await?;
    assert!(
        text(&answer).contains("not moderated by a command"),
        "{answer}"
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
