// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::Install;
use bot_simulation::Machines;
use serde_json::{Value, json};

use super::build::{FILE, MEMBER, NUMBER, TEXT, choices, option, slash, with};
use super::catalog;

fn run(machines: &Machines) -> Value {
    let known = machines.all().iter();
    let machine = choices(known.map(|m| (m.title.as_str(), m.id.as_str())));
    let command = option(
        TEXT,
        "command",
        "The command, such as: bonk list --all",
        true,
    );
    slash(
        "run",
        "Run a bonk command on a simulated machine",
        vec![
            with(command, "max_length", json!(1000)),
            with(
                option(TEXT, "machine", "The simulated machine", false),
                "choices",
                machine,
            ),
        ],
    )
}

fn install(install: &Install) -> Value {
    let guides = install.guides.iter();
    let systems = choices(guides.map(|g| (g.title.as_str(), g.id.as_str())));
    let system = option(TEXT, "system", "The system Bonk runs on", true);
    slash(
        "install",
        "Show how to install Bonk",
        vec![with(system, "choices", systems)],
    )
}

fn issue(repositories: &[String]) -> Value {
    let known = choices(repositories.iter().map(|r| (r.as_str(), r.as_str())));
    slash(
        "issue",
        "Show an issue or a pull request of Bonk",
        vec![
            with(
                option(NUMBER, "number", "Its number", true),
                "min_value",
                json!(1),
            ),
            with(
                option(TEXT, "repository", "Its repository", false),
                "choices",
                known,
            ),
        ],
    )
}

fn searched(name: &str, description: &str) -> Value {
    with(
        option(TEXT, name, description, true),
        "autocomplete",
        json!(true),
    )
}

pub(super) fn commands(
    machines: &Machines,
    guides: &Install,
    repositories: &[String],
) -> Vec<Value> {
    let code = searched("code", "The code, such as E1003, or words of its title");
    let file = option(FILE, "file", "The JSON file bonk diagnose prints", true);
    let member = option(MEMBER, "member", "The member to bonk", true);
    let simple = |name, description| slash(name, description, vec![]);
    let mut commands = vec![
        run(machines),
        simple("machines", "List the simulated machines and their files"),
        slash("explain", "Explain an error code of Bonk", vec![code]),
        simple("release", "Show the latest release of Bonk"),
        install(guides),
        issue(repositories),
        slash(
            "report",
            "Read a report of bonk diagnose, shown to you alone",
            vec![file],
        ),
        simple("server", "Get the invitation of the Bonk server"),
        simple("invite", "Add this bot to another server"),
        simple("help", "Show what this bot does"),
        slash("bonk", "Bonk a member", vec![member]),
    ];
    commands.splice(3..3, catalog::commands());
    commands
}
