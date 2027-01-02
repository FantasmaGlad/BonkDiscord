// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::http::StatusCode;
use bot_core::moment;
use bot_store::Incident;
use serde_json::{Value, json};

use crate::support::{Fault, Service, command, service};

fn catalog(sequence: u64, version: &str, digit: char) -> String {
    let image = json!({"id": "void-x86_64", "family": "void", "name": "Void <b>", "version": version, "arch": "x86_64",
        "channel": "stable", "homepage": "https://example.org/", "url": "https://example.org/void.iso?a=1&b=\"",
        "sha256": digit.to_string().repeat(64), "size_bytes": 1_000_000_000});
    json!({"sequence": sequence, "expires_unix": sequence + 1000, "families": [{"id": "void", "name": "Void"}], "images": [image]})
        .to_string()
}

async fn filled(name: &str) -> Result<(Service, u64), Fault> {
    let service = service(name).await?;
    let now = moment::now();
    service.bot.take_catalog(catalog(now - 60, "1", 'a'))?;
    service.bot.take_catalog(catalog(now, "2", 'b'))?;
    service.bot.store.note_incident(Incident {
        component: "github".to_owned(),
        started: now / 60 - 90,
        ended: Some(now / 60),
    });
    Ok((service, now))
}

#[tokio::test]
async fn the_api_answers_about_the_catalog() -> Result<(), Fault> {
    let (service, now) = filled("catalog-api").await?;
    let read = async |path: &str| -> Result<Value, Fault> {
        Ok(serde_json::from_str(&service.get(path).await?.1)?)
    };
    let images = read("/api/images?system=void&arch=x86_64").await?;
    assert_eq!(
        (images["count"].clone(), images["sequence"].clone()),
        (json!(1), json!(now))
    );
    assert_eq!(read("/api/images?arch=riscv64").await?["count"], 0);
    let official = read(&format!("/api/hash/{}", "B".repeat(64))).await?;
    assert_eq!(official["result"]["verdict"], "official");
    let former = read(&format!("/api/hash/{}", "a".repeat(64))).await?;
    assert_eq!(former["result"]["replaced_in"], now);
    assert_eq!(
        read(&format!("/api/hash/{}", "c".repeat(64))).await?["result"]["verdict"],
        "unknown"
    );
    let expired = catalog(now + 1, "2", 'b').replace("expires_unix", "was_unix");
    service.bot.take_catalog(expired)?;
    let old = read(&format!("/api/hash/{}", "b".repeat(64))).await?;
    assert_eq!(old["result"]["verdict"], "expired");
    assert_eq!(
        service.get("/api/hash/abc").await?.0,
        StatusCode::BAD_REQUEST
    );
    let long = format!("/api/images?text={}", "a".repeat(101));
    for wrong in ["/api/images?color=red", &long] {
        assert_eq!(service.get(wrong).await?.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(
        read("/api/changes").await?["publications"][0]["sequence"],
        now
    );
    assert_eq!(
        read("/api/incidents").await?["incidents"][0]["part"],
        "github"
    );
    Ok(())
}

#[tokio::test]
async fn the_api_counts_commands_without_their_text() -> Result<(), Fault> {
    let service = service("api").await?;
    let options = [("command", "list --all")];
    service.interact(&command(424_242, "run", &options)).await?;
    let (_, body) = service.get("/api").await?;
    assert!(!body.contains("424242") && !body.contains("--all"));
    let api: Value = serde_json::from_str(&body)?;
    assert_eq!(api["commands_by_name"]["run"], 1);
    assert_eq!(api["commands_last_day"][23], 1);
    assert_eq!(api["commands_all_time"], 1);
    assert_eq!(api["servers"], 0);
    assert!(api["answer_ms"]["median"].is_number());
    let (_, badge) = service.get("/badge/commands.svg").await?;
    assert!(badge.contains("aria-label=\"Commands: 1\""));
    assert!(service.get("/badge.svg").await?.1.contains("Bot: offline"));
    let (status, body) = service.get("/ping").await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("disconnected"));
    Ok(())
}

#[tokio::test]
async fn the_reference_comes_from_the_program() -> Result<(), Fault> {
    let service = service("reference").await?;
    let (_, body) = service.get("/api/cli").await?;
    let reference: Value = serde_json::from_str(&body)?;
    assert_eq!(reference["bonk"], service.bot.knowledge.version.as_str());
    assert_eq!(reference["commands"][0]["command"], "list");
    Ok(())
}

#[tokio::test]
async fn nothing_is_told_of_a_catalog_that_is_not_loaded() -> Result<(), Fault> {
    let service = service("no-catalog").await?;
    let hash = format!("/api/hash/{}", "a".repeat(64));
    for path in ["/api/images", &hash] {
        let (status, body) = service.get(path).await?;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        assert!(body.contains("no catalog is loaded"), "{path}: {body}");
    }
    let api: Value = serde_json::from_str(&service.get("/api").await?.1)?;
    assert_eq!(api["catalog"]["sequence"], Value::Null);
    service.bot.take_catalog(catalog(moment::now(), "1", 'a'))?;
    for path in ["/api/images", &hash] {
        assert_eq!(service.get(path).await?.0, StatusCode::OK, "{path}");
    }
    Ok(())
}
