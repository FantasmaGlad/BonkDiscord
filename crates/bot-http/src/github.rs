// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use bot_chat::cause;
use bot_github::{Event, is_signed};

use crate::Shared;

pub(crate) const LARGEST: usize = 4 << 20;

pub(crate) async fn receive(State(service): Shared, headers: HeaderMap, body: Bytes) -> StatusCode {
    let text = |name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    if !is_signed(&service.github_secret, text("x-hub-signature-256"), &body) {
        return StatusCode::UNAUTHORIZED;
    }
    match Event::parse(text("x-github-event"), &body) {
        Ok(event) => {
            let bot = Arc::clone(&service.bot);
            service
                .bot
                .work
                .start(async move { bot.github_event(event).await });
            StatusCode::ACCEPTED
        }
        Err(error) => {
            tracing::warn!(error = cause(&error), "a GitHub event is not readable");
            StatusCode::BAD_REQUEST
        }
    }
}
