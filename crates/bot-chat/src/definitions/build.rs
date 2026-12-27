// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde_json::{Value, json};

pub(super) const TEXT: u8 = 3;
pub(super) const NUMBER: u8 = 4;
pub(super) const MEMBER: u8 = 6;
pub(super) const FILE: u8 = 11;

pub(super) fn option(kind: u8, name: &str, description: &str, required: bool) -> Value {
    json!({ "type": kind, "name": name, "description": description, "required": required })
}

pub(super) fn with(mut base: Value, key: &str, value: Value) -> Value {
    base[key] = value;
    base
}

pub(super) fn searched(name: &str, description: &str, required: bool) -> Value {
    with(
        option(TEXT, name, description, required),
        "autocomplete",
        json!(true),
    )
}

pub(super) fn choices<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Value {
    pairs
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect()
}

pub(super) fn slash(name: &str, description: &str, options: Vec<Value>) -> Value {
    json!({ "type": 1, "name": name, "description": description, "options": options,
        "version": "1", "contexts": [0] })
}

pub(super) fn on_message(name: &str) -> Value {
    json!({ "type": 3, "name": name, "description": "", "version": "1", "contexts": [0] })
}
