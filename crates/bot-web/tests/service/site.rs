// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, SECRET, command, hex, service};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value;
use sha2::Sha256;

#[tokio::test]
async fn every_page_answers() -> Result<(), Fault> {
    let service = service("pages").await?;
    for path in [
        "/",
        "/cli",
        "/terms",
        "/privacy",
        "/style.css",
        "/robots.txt",
    ] {
        let (status, body) = service.get(path).await?;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(!body.is_empty(), "{path}");
    }
    assert_eq!(service.get("/none").await?.0, StatusCode::NOT_FOUND);
    let (status, body) = service.get("/ping").await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("disconnected"));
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
    let (_, page) = service.get("/").await?;
    assert!(page.contains("1 commands in the last 24 hours"));
    Ok(())
}

#[tokio::test]
async fn the_reference_comes_from_the_program() -> Result<(), Fault> {
    let service = service("reference").await?;
    let (_, body) = service.get("/api/cli").await?;
    let reference: Value = serde_json::from_str(&body)?;
    assert_eq!(reference["bonk"], service.bot.knowledge.version.as_str());
    assert_eq!(reference["commands"][0]["command"], "list");
    let (_, page) = service.get("/cli").await?;
    assert!(page.contains("id=\"E1003\"") && page.contains("windows-laptop"));
    Ok(())
}

#[tokio::test]
async fn github_events_need_their_signature() -> Result<(), Fault> {
    let service = service("github").await?;
    let post = |signature: String| {
        Request::post("/github")
            .header("x-github-event", "ping")
            .header("x-hub-signature-256", signature)
            .body(Body::from("{}"))
    };
    let (status, _) = service.send(post("sha256=00".to_owned())?).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET)?;
    mac.update(b"{}");
    let signature = format!("sha256={}", hex(&mac.finalize().into_bytes()));
    let (status, _) = service.send(post(signature)?).await?;
    assert_eq!(status, StatusCode::ACCEPTED);
    Ok(())
}
