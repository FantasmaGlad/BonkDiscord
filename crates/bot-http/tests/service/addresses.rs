// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::{Fault, Service, service};

const PAGES: [(&str, &str); 24] = [
    ("/", "/"),
    ("/?period=7d", "/period/7d/"),
    ("/?period=30d", "/period/30d/"),
    ("/?period=24h", "/"),
    ("/?utm_source=x", "/"),
    ("/usage", "/usage/"),
    ("/incidents", "/incidents/"),
    ("/incidents?page=3", "/incidents/page/3/"),
    ("/versions", "/versions/"),
    ("/join", "/join/"),
    ("/cli", "/cli/"),
    ("/cli?page=1", "/cli/"),
    ("/cli/disk-write", "/cli/disk-write/"),
    ("/errors?page=2", "/errors/page/2/"),
    ("/errors/E1003", "/errors/E1003/"),
    ("/machines", "/machines/"),
    ("/machines/linux-laptop", "/machines/linux-laptop/"),
    ("/discord", "/discord/"),
    ("/catalog?page=x/../..", "/catalog/"),
    ("/catalog/1798582581?page=2", "/catalog/1798582581/page/2/"),
    ("/developers", "/developers/"),
    ("/terms", "/terms/"),
    ("/privacy", "/privacy/"),
    ("/map", "/map/"),
];

async fn moved(service: &Service, path: &str, host: &str) -> Result<(StatusCode, String), Fault> {
    let request = Request::get(path)
        .header("host", host)
        .body(Body::empty())?;
    let answer = service.router.clone().oneshot(request).await?;
    let location = answer.headers().get("location");
    let location = location.map_or(Ok(""), |value| value.to_str())?;
    Ok((answer.status(), location.to_owned()))
}

#[tokio::test]
async fn every_former_page_leads_to_the_same_page_of_the_website() -> Result<(), Fault> {
    let service = service("moved").await?;
    for (former, page) in PAGES {
        assert_eq!(
            moved(&service, former, "bot.example.org").await?,
            (
                StatusCode::PERMANENT_REDIRECT,
                format!("https://example.org{page}")
            ),
            "{former}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_address_of_the_website_that_reaches_the_bot_does_not_loop() -> Result<(), Fault> {
    let service = service("loop").await?;
    for path in ["/", "/usage", "/errors/E1003"] {
        assert_eq!(
            moved(&service, path, "example.org").await?,
            (StatusCode::NOT_FOUND, String::new()),
            "{path}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_unknown_address_is_refused_in_json() -> Result<(), Fault> {
    let service = service("unknown").await?;
    for path in [
        "/nowhere",
        "/usage/",
        "/cli/list/more",
        "/style.css",
        "/logo.svg",
        "/favicon.ico",
        "/share.png",
        "/sitemap.xml",
        "/api/",
        "/api/nothing",
    ] {
        let (status, body) = service.get(path).await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        let body: Value = serde_json::from_str(&body)?;
        assert_eq!(body, json!({"error": "no such address"}), "{path}");
    }
    Ok(())
}

#[tokio::test]
async fn nothing_is_a_page_and_nothing_is_indexed() -> Result<(), Fault> {
    let service = service("policy").await?;
    let (_, robots) = service.get("/robots.txt").await?;
    assert_eq!(robots, "User-agent: *\nDisallow: /\n");
    for path in [
        "/",
        "/api",
        "/ping",
        "/nowhere",
        "/badge.svg",
        "/badge/commands.svg",
        "/badge/servers.svg",
        "/catalog.atom",
        "/incidents.atom",
        "/robots.txt",
    ] {
        let request = Request::get(path).body(Body::empty())?;
        let answer = service.router.clone().oneshot(request).await?;
        let headers = answer.headers();
        let kind = headers
            .get("content-type")
            .map_or("", |kind| kind.to_str().unwrap_or("not readable"));
        assert!(!kind.contains("html"), "{path}: {kind}");
        assert_eq!(headers["x-robots-tag"], "noindex", "{path}");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["referrer-policy"], "no-referrer");
        assert_eq!(
            headers["content-security-policy"],
            "default-src 'none'; frame-ancestors 'none'"
        );
    }
    Ok(())
}
