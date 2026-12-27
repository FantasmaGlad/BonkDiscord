// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_text::Language;
use serde_json::{Value, json};
use twilight_model::guild::Permissions;

pub(super) const TEXT: u8 = 3;
pub(super) const NUMBER: u8 = 4;
pub(super) const MEMBER: u8 = 6;
pub(super) const FILE: u8 = 11;

fn translations<'a>(text: impl Fn(Language) -> &'a str) -> Value {
    let mut known = serde_json::Map::new();
    for language in Language::translated() {
        for locale in language.locales() {
            known.insert(locale.to_owned(), json!(text(language)));
        }
    }
    Value::Object(known)
}

fn described(mut base: Value, key: &str) -> Value {
    base["description"] = json!(Language::ENGLISH.text(key));
    base["description_localizations"] = translations(|language| language.text(key));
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

pub(super) fn choice<'a>(id: &str, text: impl Fn(Language) -> &'a str) -> Value {
    json!({ "name": text(Language::ENGLISH), "name_localizations": translations(text), "value": id })
}

pub(super) fn chosen<'a>(
    base: Value,
    group: &str,
    known: impl Iterator<Item = (&'a str, &'a str)>,
) -> Value {
    let known = known.map(|(id, title)| choice(id, |language| language.data(group, id, title)));
    with(base, "choices", known.collect())
}

fn everywhere(mut base: Value) -> Value {
    base["version"] = json!("1");
    base["contexts"] = json!([0, 1, 2]);
    base["integration_types"] = json!([0, 1]);
    base
}

pub(super) fn slash(name: &str, options: Vec<Value>) -> Value {
    let base = everywhere(json!({ "type": 1, "name": name, "options": options }));
    described(base, &format!("command.{name}"))
}

pub(super) fn on_message(name: &str) -> Value {
    everywhere(json!({ "type": 3, "name": name, "description": "" }))
}

pub(super) fn for_managers(mut base: Value) -> Value {
    base["contexts"] = json!([0]);
    base["integration_types"] = json!([0]);
    base["default_member_permissions"] = json!(Permissions::MANAGE_GUILD.bits().to_string());
    base
}
