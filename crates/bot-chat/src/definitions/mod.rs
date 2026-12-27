// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod build;
mod catalog;
mod moderation;
mod public;

use bot_knowledge::Install;
use bot_simulation::Machines;
use serde::Serialize;
use serde_json::Value;
use twilight_model::application::command::Command;

#[derive(Debug, Clone, Serialize)]
pub struct ChatCommand {
    pub name: String,
    pub summary: String,
    pub options: Vec<(String, String)>,
}

#[must_use]
pub fn commands(machines: &Machines, install: &Install, repositories: &[String]) -> Vec<Command> {
    let menus = ["Run with Bonk", "Explain error codes", "Check hashes"].map(build::on_message);
    public::commands(machines, install, repositories)
        .into_iter()
        .chain(moderation::commands())
        .chain(menus)
        .filter_map(|definition| {
            serde_json::from_value(definition)
                .inspect_err(|error| tracing::error!(%error, "a command definition is wrong"))
                .ok()
        })
        .collect()
}

#[must_use]
pub fn listing(machines: &Machines, install: &Install) -> Vec<ChatCommand> {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
    public::commands(machines, install, &[])
        .into_iter()
        .map(|command| ChatCommand {
            name: text(&command, "name"),
            summary: text(&command, "description"),
            options: command["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|option| (text(option, "name"), text(option, "description")))
                .collect(),
        })
        .collect()
}
