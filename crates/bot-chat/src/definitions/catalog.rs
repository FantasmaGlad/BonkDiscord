// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::Field;
use serde_json::{Value, json};

use super::build::{FILE, NUMBER, TEXT, option, slash, with};

fn searched(name: &str, description: &str, required: bool) -> Value {
    with(
        option(TEXT, name, description, required),
        "autocomplete",
        json!(true),
    )
}

fn filter(field: Field, name: &str) -> Value {
    let description = match field {
        Field::System => "The system, such as Debian",
        Field::Arch => "The processor, such as aarch64 for ARM64",
        Field::Kind => "The kind of image: live, installer, rescue",
        Field::Desktop => "The desktop, such as gnome",
        Field::Usage => "What it is for, such as servers",
    };
    searched(name, description, false)
}

fn find() -> Value {
    let mut options: Vec<Value> = Field::ALL
        .iter()
        .map(|(field, name)| filter(*field, name))
        .collect();
    let size = option(NUMBER, "max_gb", "The largest download, in GB", false);
    let text = option(TEXT, "text", "Words of the name or version", false);
    options.push(with(size, "min_value", json!(1)));
    options.push(with(text, "max_length", json!(24)));
    slash("find", "Search the images of the signed catalog", options)
}

pub(super) fn commands() -> Vec<Value> {
    let image = |name, description| searched(name, description, true);
    let system = |description| searched("system", description, false);
    vec![
        slash(
            "image",
            "Show an image of the signed catalog",
            vec![image("name", "The system, version and architecture")],
        ),
        find(),
        slash(
            "hash",
            "Check a SHA-256 hash against the signed catalog",
            vec![
                option(TEXT, "sha256", "One hash or several", false),
                option(FILE, "file", "A file of hashes, such as SHA256SUMS", false),
            ],
        ),
        slash(
            "compare",
            "Compare two images of the catalog",
            vec![image("first", "One image"), image("second", "The other")],
        ),
        slash(
            "recommend",
            "Answer four questions and get up to three images",
            vec![],
        ),
        slash(
            "follow",
            "Get a private message when a system changes",
            vec![
                system("The system; without it, what you follow is listed"),
                filter(Field::Arch, "arch"),
            ],
        ),
        slash(
            "unfollow",
            "Stop these private messages",
            vec![system("The system; without it, all of them")],
        ),
    ]
}
