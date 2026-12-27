// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_text::Language;
use serde_json::{Value, json};

pub(super) const TEXT: u8 = 3;
pub(super) const NUMBER: u8 = 4;
pub(super) const MEMBER: u8 = 6;
pub(super) const FILE: u8 = 11;

fn described(mut base: Value, key: &str) -> Value {
    base["description"] = json!(Language::English.text(key));
    base["description_localizations"] = json!({"fr": Language::French.text(key)});
    base
}

pub(super) fn option(kind: u8, name: &str, text: &str, required: bool) -> Value {
    let base = json!({ "type": kind, "name": name, "required": required });
    described(base, &format!("option.{text}"))
}

pub(super) fn with(mut base: Value, key: &str, value: Value) -> Value {
    base[key] = value;
    base
}

pub(super) fn searched(name: &str, text: &str, required: bool) -> Value {
    with(
        option(TEXT, name, text, required),
        "autocomplete",
        json!(true),
    )
}

pub(super) fn choice(name: &str, french: &str, id: &str) -> Value {
    json!({ "name": name, "name_localizations": {"fr": french}, "value": id })
}

pub(super) fn chosen<'a>(
    base: Value,
    group: &str,
    known: impl Iterator<Item = (&'a str, &'a str)>,
) -> Value {
    let known = known.map(|(id, title)| choice(title, Language::French.data(group, id, title), id));
    with(base, "choices", known.collect())
}

pub(super) fn slash(name: &str, options: Vec<Value>) -> Value {
    let base =
        json!({ "type": 1, "name": name, "options": options, "version": "1", "contexts": [0] });
    described(base, &format!("command.{name}"))
}

pub(super) fn on_message(name: &str) -> Value {
    json!({ "type": 3, "name": name, "description": "", "version": "1", "contexts": [0] })
}
