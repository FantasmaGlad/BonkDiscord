// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use tower::ServiceExt;

use crate::support::{Fault, Service, service};

const VISITOR: &str = "192.0.2.1";

async fn ask(
    service: &Service,
    method: Method,
    path: &str,
    visitor: &str,
) -> Result<(StatusCode, HeaderMap), Fault> {
    let request = Request::builder().method(method).uri(path);
    let request = request.header("cf-connecting-ip", visitor);
    let answer = service.router.clone().oneshot(request.body(Body::empty())?);
    let answer = answer.await?;
    Ok((answer.status(), answer.headers().clone()))
}

fn is_open(headers: &HeaderMap) -> bool {
    headers
        .get("access-control-allow-origin")
        .is_some_and(|origin| origin == "*")
        && headers
            .get("access-control-expose-headers")
            .is_some_and(|names| names == "retry-after")
}

#[tokio::test]
async fn a_browser_reads_every_answer_of_the_data() -> Result<(), Fault> {
    let service = service("cross-origin").await?;
    let hash = format!("/api/hash/{}", "a".repeat(64));
    for (path, expected) in [
        ("/api", StatusCode::OK),
        ("/api/service", StatusCode::OK),
        ("/api/cli", StatusCode::OK),
        ("/api/examples", StatusCode::OK),
        ("/api/changes", StatusCode::OK),
        ("/api/incidents", StatusCode::OK),
        ("/api/changes?page=x", StatusCode::BAD_REQUEST),
        ("/api/changes?page=9", StatusCode::NOT_FOUND),
        ("/api/", StatusCode::NOT_FOUND),
        ("/api/nothing", StatusCode::NOT_FOUND),
        ("/api/images", StatusCode::SERVICE_UNAVAILABLE),
        (&hash, StatusCode::SERVICE_UNAVAILABLE),
        ("/ping", StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let (status, headers) = ask(&service, Method::GET, path, VISITOR).await?;
        assert_eq!(status, expected, "{path}");
        assert!(is_open(&headers), "{path}: {headers:?}");
    }
    for path in ["/api", "/ping"] {
        let (status, headers) = ask(&service, Method::POST, path, VISITOR).await?;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
        assert!(is_open(&headers), "{path}: {headers:?}");
    }
    for path in ["/", "/badge.svg", "/catalog.atom", "/nowhere"] {
        let (_, headers) = ask(&service, Method::GET, path, VISITOR).await?;
        assert!(!headers.contains_key("access-control-allow-origin"));
    }
    Ok(())
}

#[tokio::test]
async fn a_visitor_who_asks_too_much_reads_how_long_to_wait() -> Result<(), Fault> {
    let service = service("visitors").await?;
    for _ in 0..60 {
        let (status, _) = ask(&service, Method::GET, "/api/incidents", VISITOR).await?;
        assert_eq!(status, StatusCode::OK);
    }
    for path in ["/api", "/api/incidents", "/api/examples", "/api/nothing"] {
        let (status, headers) = ask(&service, Method::GET, path, VISITOR).await?;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}");
        assert!(is_open(&headers), "{path}: {headers:?}");
        assert_eq!(headers["retry-after"], "1", "{path}");
        assert_eq!(headers["cache-control"], "no-store", "{path}");
    }
    let (status, _) = ask(&service, Method::GET, "/api", "192.0.2.2").await?;
    assert_eq!(status, StatusCode::OK, "another visitor waits");
    let (status, _) = ask(&service, Method::GET, "/ping", VISITOR).await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "the state waits");
    Ok(())
}
