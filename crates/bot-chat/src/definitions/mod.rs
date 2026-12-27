// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod build;
mod catalog;
mod public;

use bot_knowledge::Setup;
use bot_simulation::Machines;
use serde::Serialize;
use serde_json::Value;
use twilight_model::application::command::Command;

use crate::settings::Settings;

#[derive(Debug, Clone, Serialize)]
pub struct ChatCommand {
    pub name: String,
    pub summary: String,
    pub options: Vec<(String, String)>,
}

pub struct Commands {
    pub everywhere: Vec<Command>,
    pub at_home: Vec<Command>,
}

pub fn commands(
    machines: &Machines,
    setup: &Setup,
    settings: &Settings,
) -> Result<Commands, serde_json::Error> {
    let menus = ["Run with Bonk", "Explain error codes", "Check hashes"].map(build::on_message);
    let everywhere = public::commands(machines, setup, settings);
    let everywhere = everywhere.into_iter().chain(menus);
    let issue = public::issue(&settings.repositories);
    Ok(Commands {
        everywhere: everywhere
            .map(serde_json::from_value)
            .collect::<Result<_, _>>()?,
        at_home: vec![serde_json::from_value(issue)?],
    })
}

#[must_use]
pub fn listing(machines: &Machines, setup: &Setup, settings: &Settings) -> Vec<ChatCommand> {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
    public::commands(machines, setup, settings)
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
