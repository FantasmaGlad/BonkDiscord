// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use bot_chat::respond;
use ed25519_dalek::{Signature, VerifyingKey};
use twilight_model::application::interaction::Interaction;

use crate::Site;

pub(crate) const LARGEST: usize = 1 << 20;
const MAX_AGE: u64 = 300;

pub struct PublicKey(VerifyingKey);

#[derive(Debug)]
pub struct PublicKeyError;

impl fmt::Display for PublicKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the public key of the application is not 64 hexadecimal digits")
    }
}

impl std::error::Error for PublicKeyError {}

fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; N];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

impl PublicKey {
    pub fn parse(text: &str) -> Result<Self, PublicKeyError> {
        decode(text)
            .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok())
            .map(Self)
            .ok_or(PublicKeyError)
    }

    fn accepts(&self, headers: &HeaderMap, body: &[u8], now: u64) -> bool {
        let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
        let (Some(signature), Some(timestamp)) = (
            text("x-signature-ed25519").and_then(decode),
            text("x-signature-timestamp"),
        ) else {
            return false;
        };
        let recent = timestamp
            .parse::<u64>()
            .is_ok_and(|at| at.abs_diff(now) <= MAX_AGE);
        let signed = [timestamp.as_bytes(), body].concat();
        recent
            && self
                .0
                .verify_strict(&signed, &Signature::from_bytes(&signature))
                .is_ok()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub(crate) async fn receive(
    State(site): State<Arc<Site>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !site.public_key.accepts(&headers, &body, now()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match serde_json::from_slice::<Interaction>(&body) {
        Ok(interaction) => Json(respond(&site.bot, interaction).await).into_response(),
        Err(error) => {
            tracing::error!(%error, "an interaction is not readable");
            StatusCode::BAD_REQUEST.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    const BODY: &[u8] = br#"{"type":1}"#;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn signed(at: u64) -> Result<(PublicKey, HeaderMap), Box<dyn std::error::Error>> {
        let key = SigningKey::from_bytes(&[7; 32]);
        let signature = key.sign(&[at.to_string().as_bytes(), BODY].concat());
        let mut headers = HeaderMap::new();
        headers.insert("x-signature-ed25519", hex(&signature.to_bytes()).parse()?);
        headers.insert("x-signature-timestamp", at.to_string().parse()?);
        let public = PublicKey::parse(&hex(key.verifying_key().as_bytes()))?;
        Ok((public, headers))
    }

    #[test]
    fn only_a_recent_signature_of_this_body_is_accepted() -> Result<(), Box<dyn std::error::Error>>
    {
        let (key, headers) = signed(1000)?;
        assert!(key.accepts(&headers, BODY, 1000));
        assert!(!key.accepts(&headers, b"{}", 1000));
        assert!(!key.accepts(&headers, BODY, 1000 + MAX_AGE + 1));
        assert!(!key.accepts(&headers, BODY, 1000 - MAX_AGE - 1));
        assert!(!key.accepts(&HeaderMap::new(), BODY, 1000));
        Ok(())
    }

    #[test]
    fn a_wrong_key_is_refused() {
        assert!(PublicKey::parse("d0").is_err());
        assert!(PublicKey::parse(&"zz".repeat(32)).is_err());
    }
}
