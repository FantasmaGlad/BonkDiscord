// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, SECRET, command, hex, service};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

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

#[tokio::test]
async fn a_body_larger_than_its_sender_makes_is_refused() -> Result<(), Fault> {
    let service = service("sizes").await?;
    let padded = |size: usize| {
        let mut body = serde_json::to_vec(&command(1, "help", &[]))?;
        body.resize(size, b' ');
        Ok::<_, serde_json::Error>(body)
    };
    let largest = 1 << 20;
    assert_eq!(service.signed(padded(largest)?).await?.0, StatusCode::OK);
    let (status, _) = service.signed(padded(largest + 1)?).await?;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let largest = 4 << 20;
    for (size, expected) in [
        (largest, StatusCode::UNAUTHORIZED),
        (largest + 1, StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let request = Request::post("/github").body(Body::from(padded(size)?))?;
        assert_eq!(service.send(request).await?.0, expected);
    }
    Ok(())
}
