// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::{Fault, Service, service};

const PAGES: [(&str, &str); 25] = [
    ("/", "/"),
    ("/?period=7d", "/period/7d/"),
    ("/?period=30d", "/period/30d/"),
    ("/?period=24h", "/"),
    ("/?utm_source=x", "/"),
    ("/usage", "/usage/"),
    ("/usage?period=7d", "/usage/"),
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

const SERVED: [(&str, StatusCode); 21] = [
    ("/api", StatusCode::OK),
    ("/api/service", StatusCode::OK),
    ("/api/cli", StatusCode::OK),
    ("/api/examples", StatusCode::OK),
    ("/api/changes", StatusCode::OK),
    ("/api/changes?page=x", StatusCode::BAD_REQUEST),
    ("/api/incidents", StatusCode::OK),
    ("/api/images", StatusCode::SERVICE_UNAVAILABLE),
    ("/api/hash/0", StatusCode::BAD_REQUEST),
    ("/api/", StatusCode::NOT_FOUND),
    ("/api/nothing", StatusCode::NOT_FOUND),
    ("/ping", StatusCode::SERVICE_UNAVAILABLE),
    ("/badge.svg", StatusCode::OK),
    ("/badge/commands.svg", StatusCode::OK),
    ("/badge/servers.svg", StatusCode::OK),
    ("/catalog.atom", StatusCode::OK),
    ("/incidents.atom", StatusCode::OK),
    ("/robots.txt", StatusCode::OK),
    ("/interactions", StatusCode::METHOD_NOT_ALLOWED),
    ("/github", StatusCode::METHOD_NOT_ALLOWED),
    ("/nowhere", StatusCode::NOT_FOUND),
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

async fn assert_kept_out(
    service: &Service,
    request: Request<Body>,
    expected: StatusCode,
) -> Result<(), Fault> {
    let asked = format!("{} {}", request.method(), request.uri());
    let answer = service.router.clone().oneshot(request).await?;
    assert_eq!(answer.status(), expected, "{asked}");
    let headers = answer.headers();
    let kind = headers
        .get("content-type")
        .map_or("", |kind| kind.to_str().unwrap_or("not readable"));
    assert!(!kind.contains("html"), "{asked}: {kind}");
    for (name, value) in [
        ("x-robots-tag", "noindex"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'",
        ),
    ] {
        let given = headers.get(name).map(|given| given.to_str()).transpose()?;
        assert_eq!(given, Some(value), "{asked}: {name}");
    }
    Ok(())
}

#[tokio::test]
async fn a_search_engine_may_read_what_the_website_shows() -> Result<(), Fault> {
    let service = service("robots").await?;
    let (status, robots) = service.get("/robots.txt").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(robots, "User-agent: *\nAllow: /\n");
    Ok(())
}

#[tokio::test]
async fn nothing_is_a_page_and_nothing_is_indexed() -> Result<(), Fault> {
    let service = service("policy").await?;
    let former = PAGES.map(|(former, _)| (former, StatusCode::PERMANENT_REDIRECT));
    for (path, expected) in SERVED.into_iter().chain(former) {
        let request = Request::get(path).body(Body::empty())?;
        assert_kept_out(&service, request, expected).await?;
    }
    for (path, size, expected) in [
        ("/api", 0, StatusCode::METHOD_NOT_ALLOWED),
        ("/", 0, StatusCode::METHOD_NOT_ALLOWED),
        ("/interactions", 0, StatusCode::UNAUTHORIZED),
        ("/github", 0, StatusCode::UNAUTHORIZED),
        ("/interactions", 5 << 20, StatusCode::PAYLOAD_TOO_LARGE),
        ("/github", 5 << 20, StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let request = Request::post(path).body(Body::from(vec![b' '; size]))?;
        assert_kept_out(&service, request, expected).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_refusal_for_too_many_requests_is_not_indexed() -> Result<(), Fault> {
    let service = service("policy-visitors").await?;
    let ask = || {
        Request::get("/api/incidents")
            .header("cf-connecting-ip", "192.0.2.1")
            .body(Body::empty())
    };
    for _ in 0..60 {
        assert_kept_out(&service, ask()?, StatusCode::OK).await?;
    }
    assert_kept_out(&service, ask()?, StatusCode::TOO_MANY_REQUESTS).await
}
