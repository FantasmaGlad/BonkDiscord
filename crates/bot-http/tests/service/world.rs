// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use bot_chat::Bot;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::rooms::Rooms;
use crate::support::{Fault, Service, bot, service_with};

#[derive(Clone, Default)]
pub struct World(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    calls: Vec<(String, Value)>,
    github: Vec<(String, Value)>,
    failing: Vec<(String, u16, u64)>,
    slow: Option<Duration>,
    slow_messages: Option<Duration>,
    answering: usize,
    busiest: usize,
    address: String,
    rooms: Rooms,
    flags: u64,
}

fn collect_ids<'a>(part: &'a Value, found: &mut Vec<&'a str>) {
    found.extend(part["custom_id"].as_str());
    for inside in part["components"].as_array().into_iter().flatten() {
        collect_ids(inside, found);
    }
}

pub fn repeats_an_id(message: &Value) -> bool {
    let mut found = Vec::new();
    collect_ids(message, &mut found);
    let all = found.len();
    found.sort_unstable();
    found.dedup();
    found.len() < all
}

impl World {
    pub async fn open(name: &str) -> Result<(Self, Service), Fault> {
        let world = Self::default();
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let router = Router::new().fallback(answer).with_state(world.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        world.with(|inner| inner.address = address.to_string());
        let service = service_with(name, world.discord(), &world.github_address()).await?;
        Ok((world, service))
    }

    pub async fn restart(&self, name: &str, old: &Bot) -> Result<Bot, Fault> {
        old.store.close();
        bot(name, self.discord(), &self.github_address()).await
    }

    fn discord(&self) -> twilight_http::Client {
        twilight_http::Client::builder()
            .token("Bot token".to_owned())
            .proxy(self.with(|inner| inner.address.clone()), true)
            .ratelimiter(None)
            .build()
    }

    fn github_address(&self) -> String {
        self.with(|inner| format!("http://{}/github", inner.address))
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

    pub fn fail(&self, call: &str, status: u16, code: u64) {
        self.repair(call);
        self.with(|inner| inner.failing.push((call.to_owned(), status, code)));
    }

    pub fn repair(&self, call: &str) {
        self.with(|inner| inner.failing.retain(|(known, _, _)| known != call));
    }

    pub fn slow_github(&self, delay: Duration) {
        self.with(|inner| inner.slow = Some(delay));
    }

    pub fn slow_messages(&self, delay: Duration) {
        self.with(|inner| (inner.slow_messages, inner.busiest) = (Some(delay), 0));
    }

    pub fn busiest(&self) -> usize {
        self.with(|inner| inner.busiest)
    }

    pub fn rooms<T>(&self, act: impl FnOnce(&mut Rooms) -> T) -> T {
        self.with(|inner| act(&mut inner.rooms))
    }

    pub fn application_flags(&self, flags: u64) {
        self.with(|inner| inner.flags = flags);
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
        if let Some(delay) = world.with(|inner| inner.slow) {
            tokio::time::sleep(delay).await;
        }
        let page = uri.query().unwrap_or_default().split('&');
        let page = page.filter_map(|part| part.strip_prefix("page=")).next();
        let path = match page {
            Some(page) if page != "1" => format!("{path}?page={page}"),
            _ => path.to_owned(),
        };
        let known = world.with(|inner| {
            let found = inner.github.iter().find(|(known, _)| *known == path);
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
    let repeats = repeats_an_id(&sent);
    let failure = world.with(|inner| {
        inner.calls.push((call.clone(), sent.clone()));
        let mut failing = inner.failing.iter();
        let failure = failing.find(|(known, _, _)| *known == call).cloned();
        failure.or_else(|| repeats.then(|| (call.clone(), 400, 50_035)))
    });
    if call.ends_with("/messages") {
        linger(&world).await;
    }
    if let Some((_, status, code)) = failure {
        return refused(status, code);
    }
    if path == "/applications/@me" {
        return application(world.with(|inner| inner.flags));
    }
    let query = uri.query().unwrap_or_default();
    let kept = world.rooms(|rooms| rooms.answer(method.as_str(), path, query, &sent));
    kept.unwrap_or_else(|| discord(&method, path))
}

fn application(flags: u64) -> Response {
    let body = json!({"id": "100", "name": "Bonk", "description": "", "icon": null, "bot_public": true,
        "bot_require_code_grant": false, "flags": flags, "team": null, "verify_key": ""});
    axum::Json(body).into_response()
}

pub fn refused(status: u16, code: u64) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let error = json!({"code": code, "message": "refused"});
    (status, axum::Json(error)).into_response()
}

async fn linger(world: &World) {
    let delay = world.with(|inner| {
        inner.answering += 1;
        inner.busiest = inner.busiest.max(inner.answering);
        inner.slow_messages
    });
    if let Some(delay) = delay {
        tokio::time::sleep(delay).await;
    }
    world.with(|inner| inner.answering -= 1);
}

fn discord(method: &Method, path: &str) -> Response {
    let body = match (method.as_str(), path) {
        ("GET", "/channels/3") => json!({"id": "3", "type": 15, "available_tags": [
            {"id": "31", "name": "issue", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "32", "name": "pull request", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "33", "name": "Bonk", "moderated": false, "emoji_id": null, "emoji_name": null},
            {"id": "34", "name": "help wanted", "moderated": false, "emoji_id": null, "emoji_name": null}]}),
        ("POST", "/users/@me/channels") => json!({"id": "88", "type": 1}),
        ("GET", path) if path.contains("/members/") => member(),
        ("GET", "/guilds/300/roles") => json!([
            role("300", "35840", false),
            role("301", "0", false),
            role("302", "0", true)
        ]),
        ("GET", "/channels/70") => json!({"id": "70", "type": 11, "parent_id": "40"}),
        ("GET", "/channels/71") => json!({"id": "71", "type": 11, "parent_id": "42"}),
        ("GET", "/channels/60") => {
            json!({"id": "60", "type": 0, "guild_id": "300", "permission_overwrites": []})
        }
        ("GET", "/channels/61") => {
            json!({"id": "61", "type": 0, "guild_id": "300", "permission_overwrites": [
            {"id": "300", "type": 0, "allow": "0", "deny": "2048"}]})
        }
        ("GET", "/channels/62") => {
            json!({"id": "62", "type": 0, "guild_id": "999", "permission_overwrites": []})
        }
        ("DELETE", _) => return StatusCode::NO_CONTENT.into_response(),
        _ => message("99", "1"),
    };
    axum::Json(body).into_response()
}

fn role(id: &str, permissions: &str, mentionable: bool) -> Value {
    json!({"id": id, "name": id, "permissions": permissions, "mentionable": mentionable, "managed": false,
        "color": 0, "colors": {"primary_color": 0, "secondary_color": null, "tertiary_color": null},
        "hoist": false, "position": 0, "flags": 0})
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
