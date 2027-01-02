// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::world::refused;

const FIRST_THREAD: u64 = 77;
const FIRST_MESSAGE: u64 = 1000;
const BOT: &str = "100";

#[derive(Default)]
pub struct Rooms {
    messages: BTreeMap<u64, Vec<Value>>,
    archived: BTreeSet<u64>,
    threads: u64,
    sent: u64,
}

fn message(id: u64, channel: u64, author: &str, sent: &Value) -> Value {
    let content = sent["content"].as_str().unwrap_or_default().trim();
    json!({"id": id.to_string(), "channel_id": channel.to_string(), "type": 0, "content": content,
        "components": sent["components"].as_array().cloned().unwrap_or_default(),
        "timestamp": "2099-01-01T00:00:00.000000+00:00",
        "edited_timestamp": null, "tts": false, "mention_everyone": false, "mentions": [], "mention_roles": [],
        "attachments": [], "embeds": [], "pinned": false,
        "author": {"id": author, "username": "bonk", "avatar": null, "discriminator": "0"}})
}

fn number(text: &str) -> Option<u64> {
    text.parse().ok()
}

impl Rooms {
    pub fn answer(
        &mut self,
        method: &str,
        path: &str,
        query: &str,
        sent: &Value,
    ) -> Option<Response> {
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let body = match (method, parts.as_slice()) {
            ("POST", ["channels", _, "threads"]) => self.open(&sent["message"]),
            ("PATCH", ["channels", thread]) => return self.change(number(thread)?, sent),
            ("POST", ["channels", channel, "messages"]) => self.say(number(channel)?, BOT, sent),
            ("GET", ["channels", channel, "messages"]) => self.list(number(channel)?, query),
            (_, ["channels", channel, "messages", id]) => {
                return self.one(method, number(channel)?, number(id)?, sent);
            }
            _ => return None,
        };
        Some(axum::Json(body).into_response())
    }

    fn open(&mut self, sent: &Value) -> Value {
        let thread = FIRST_THREAD + self.threads;
        self.threads += 1;
        let first = message(thread, thread, BOT, sent);
        self.messages.insert(thread, vec![first.clone()]);
        json!({"id": thread.to_string(), "type": 11, "message": first})
    }

    fn change(&mut self, thread: u64, sent: &Value) -> Option<Response> {
        match sent["archived"].as_bool() {
            Some(true) => self.archived.insert(thread),
            _ => self.archived.remove(&thread),
        };
        let body = json!({"id": thread.to_string(), "type": 11});
        Some(axum::Json(body).into_response())
    }

    pub fn say(&mut self, channel: u64, author: &str, sent: &Value) -> Value {
        self.sent += 1;
        self.archived.remove(&channel);
        let said = message(FIRST_MESSAGE + self.sent, channel, author, sent);
        self.messages.entry(channel).or_default().push(said.clone());
        said
    }

    fn list(&self, channel: u64, query: &str) -> Value {
        let asked = |name: &str| {
            let mut parts = query.split('&').filter_map(|part| part.split_once('='));
            parts.find(|(known, _)| *known == name)?.1.parse().ok()
        };
        let before = asked("before").unwrap_or(u64::MAX);
        let limit = usize::try_from(asked("limit").unwrap_or(50)).unwrap_or(50);
        let known = self.messages.get(&channel).into_iter().flatten().rev();
        let known = known.filter(|said| said["id"].as_str().and_then(number) < Some(before));
        known.take(limit).cloned().collect()
    }

    fn one(&mut self, method: &str, channel: u64, id: u64, sent: &Value) -> Option<Response> {
        let is_archived = self.archived.contains(&channel);
        let id = id.to_string();
        let known = self.messages.entry(channel).or_default();
        let Some(at) = known.iter().position(|said| said["id"] == id.as_str()) else {
            return Some(refused(404, 10_008));
        };
        match method {
            "GET" => {}
            _ if is_archived => return Some(refused(400, 50_083)),
            "DELETE" => {
                known.remove(at);
                return Some(StatusCode::NO_CONTENT.into_response());
            }
            _ => {
                for field in ["content", "components"] {
                    if let Some(new) = sent.get(field) {
                        known[at][field] = new.clone();
                    }
                }
            }
        }
        Some(axum::Json(known[at].clone()).into_response())
    }

    pub fn rewrite(&mut self, channel: u64, at: usize, content: &str) {
        let known = self.messages.entry(channel).or_default();
        known[at]["content"] = json!(content);
    }

    pub fn archive(&mut self, thread: u64) {
        self.archived.insert(thread);
    }

    pub fn is_archived(&self, thread: u64) -> bool {
        self.archived.contains(&thread)
    }

    pub fn read(&self, channel: u64) -> Vec<Value> {
        self.messages.get(&channel).cloned().unwrap_or_default()
    }
}
