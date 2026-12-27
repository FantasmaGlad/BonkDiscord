// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde_json::{Value, json};

use super::build::{MEMBER, NUMBER, TEXT, option, slash, with};

const KICK: u64 = 1 << 1;
const BAN: u64 = 1 << 2;
const MESSAGES: u64 = 1 << 13;
const ROLES: u64 = 1 << 28;
const TIMEOUT: u64 = 1 << 40;
const MAX_MINUTES: u32 = 40_320;
const MAX_MESSAGES: u32 = 100;

fn restricted(permission: u64, name: &str, description: &str, options: Vec<Value>) -> Value {
    with(
        slash(name, description, options),
        "default_member_permissions",
        json!(permission.to_string()),
    )
}

fn target() -> Value {
    option(MEMBER, "member", "The member", true)
}

fn reason() -> Value {
    with(
        option(TEXT, "reason", "Why, kept in the moderation log", true),
        "max_length",
        json!(400),
    )
}

fn count(name: &str, description: &str, max: u32) -> Value {
    let base = with(
        option(NUMBER, name, description, true),
        "min_value",
        json!(1),
    );
    with(base, "max_value", json!(max))
}

pub(super) fn commands() -> Vec<Value> {
    let minutes = count("minutes", "How long", MAX_MINUTES);
    let messages = count("count", "How many", MAX_MESSAGES);
    vec![
        restricted(TIMEOUT, "warn", "Warn a member", vec![target(), reason()]),
        restricted(
            TIMEOUT,
            "timeout",
            "Keep a member from writing for a time",
            vec![target(), minutes, reason()],
        ),
        restricted(
            KICK,
            "kick",
            "Remove a member, who can come back",
            vec![target(), reason()],
        ),
        restricted(
            BAN,
            "ban",
            "Remove a member for good",
            vec![target(), reason()],
        ),
        restricted(
            MESSAGES,
            "purge",
            "Delete the last messages of this channel",
            vec![messages, reason()],
        ),
        restricted(
            ROLES,
            "contributor",
            "Give the Contributor role to a member",
            vec![target()],
        ),
    ]
}
