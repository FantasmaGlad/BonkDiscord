// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::support::{Fault, Service, service_with};

#[derive(Clone, Default)]
pub struct World(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    calls: Vec<(String, Value)>,
    github: Vec<(String, Value)>,
    refused: Vec<String>,
    gone: Vec<String>,
}

impl World {
    pub async fn open(name: &str) -> Result<(Self, Service), Fault> {
        let world = Self::default();
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let router = Router::new().fallback(answer).with_state(world.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        let http = twilight_http::Client::builder()
            .token("Bot token".to_owned())
            .proxy(address.to_string(), true)
            .ratelimiter(None)
            .build();
        let service = service_with(name, http, &format!("http://{address}/github")).await?;
        Ok((world, service))
    }

    fn with<T>(&self, act: impl FnOnce(&mut Inner) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn github(&self, path: &str, body: Value) {
        self.with(|inner| {
            inner.github.retain(|(known, _)| known != path);
            inner.github.push((path.to_owned(), body));
        });
    }

    pub fn refuse(&self, call: &str) {
        self.with(|inner| inner.refused.push(call.to_owned()));
    }

    pub fn lose(&self, call: &str) {
        self.with(|inner| inner.gone.push(call.to_owned()));
    }

    pub fn take(&self) -> Vec<(String, Value)> {
        self.with(|inner| std::mem::take(&mut inner.calls))
    }

    pub fn names(&self) -> Vec<String> {
        self.take().into_iter().map(|(name, _)| name).collect()
    }
}

async fn answer(State(world): State<World>, method: Method, uri: Uri, body: Bytes) -> Response {
    let path = uri.path().trim_start_matches("/api/v10");
    if let Some(path) = path.strip_prefix("/github/") {
        let known = world.with(|inner| {
            let found = inner.github.iter().find(|(known, _)| known == path);
            found.map(|(_, body)| body.clone())
        });
        return match known {
            Some(body) => axum::Json(body).into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    let call = format!("{method} {path}");
    let sent = serde_json::from_slice(&body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
    let refused = world.with(|inner| {
        inner.calls.push((call.clone(), sent));
        inner.refused.contains(&call)
    });
    if world.with(|inner| inner.gone.contains(&call)) {
        let error = json!({"code": 10007, "message": "Unknown Member"});
        return (StatusCode::NOT_FOUND, axum::Json(error)).into_response();
    }
    if refused {
        let error = json!({"code": 50013, "message": "Missing Permissions"});
        return (StatusCode::FORBIDDEN, axum::Json(error)).into_response();
    }
    discord(&method, path)
}

fn discord(method: &Method, path: &str) -> Response {
    let body = match (method.as_str(), path) {
        ("GET", "/channels/3") => json!({"id": "3", "type": 15, "available_tags": [
            {"id": "31", "name": "issue", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "32", "name": "pull request", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "33", "name": "Bonk", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "34", "name": "help wanted", "moderated": false, "emoji_id": null, "emoji_name": null}]}),
        ("POST", "/channels/3/threads") => {
            json!({"id": "77", "type": 11, "message": message("77", "77")})
        }
        ("POST", "/users/@me/channels") => json!({"id": "88", "type": 1}),
        ("GET", "/channels/50/messages") => json!([
            message("1700000000000000000", "50"),
            message("1700000000000000001", "50")
        ]),
        ("GET", path) if path.starts_with("/guilds/200/members/") => member(),
        ("PATCH", "/channels/77") => json!({"id": "77", "type": 11}),
        ("PUT" | "DELETE", _) | ("POST", "/channels/50/messages/bulk-delete") => {
            return StatusCode::NO_CONTENT.into_response();
        }
        _ => message("99", "1"),
    };
    axum::Json(body).into_response()
}

fn member() -> Value {
    json!({"avatar": null, "communication_disabled_until": null, "deaf": false, "flags": 0, "mute": false,
        "joined_at": "2026-01-01T00:00:00.000000+00:00", "nick": null, "pending": false, "premium_since": null, "roles": [],
        "user": {"id": "1", "username": "ada", "avatar": null, "discriminator": "0"}})
}

fn message(id: &str, channel: &str) -> Value {
    json!({"id": id, "channel_id": channel, "type": 0, "content": "", "timestamp": "2099-01-01T00:00:00.000000+00:00",
        "edited_timestamp": null, "tts": false, "mention_everyone": false, "mentions": [], "mention_roles": [],
        "attachments": [], "embeds": [], "pinned": false,
        "author": {"id": "100", "username": "bonk", "avatar": null, "discriminator": "0"}})
}
