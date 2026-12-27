// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::Field;
use serde_json::{Value, json};

use super::build::{FILE, NUMBER, TEXT, option, searched, slash, with};

fn find() -> Value {
    let fields = Field::ALL.iter();
    let mut options: Vec<Value> = fields
        .map(|(_, name)| searched(name, name, false))
        .collect();
    let size = option(NUMBER, "max_gb", "max_gb", false);
    let text = option(TEXT, "text", "text", false);
    options.push(with(size, "min_value", json!(1)));
    options.push(with(text, "max_length", json!(24)));
    slash("find", options)
}

pub(super) fn commands() -> Vec<Value> {
    let hashes = vec![
        option(TEXT, "sha256", "sha256", false),
        option(FILE, "file", "hashes", false),
    ];
    let pair = vec![
        searched("first", "first", true),
        searched("second", "second", true),
    ];
    let follow = vec![
        searched("system", "follow", false),
        searched("arch", "arch", false),
    ];
    vec![
        slash("image", vec![searched("name", "name", true)]),
        find(),
        slash("hash", hashes),
        slash("compare", pair),
        slash("recommend", vec![]),
        slash("follow", follow),
        slash("unfollow", vec![searched("system", "unfollow", false)]),
    ]
}
