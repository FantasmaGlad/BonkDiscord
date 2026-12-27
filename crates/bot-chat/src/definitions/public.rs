// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::{Edition, Setup};
use bot_simulation::Machines;
use serde_json::{Value, json};

use super::build::{FILE, MEMBER, NUMBER, TEXT, choices, option, slash, with};
use super::catalog;
use crate::settings::Settings;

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

fn edition() -> Value {
    let known = Edition::ALL.iter().map(|(_, id, title)| (*title, *id));
    let edition = option(
        TEXT,
        "edition",
        "With the graphical app, or the command line only",
        false,
    );
    with(edition, "choices", choices(known))
}

fn download(setup: &Setup) -> Value {
    let platforms = setup.downloads.iter();
    let platforms = choices(platforms.map(|d| (d.title.as_str(), d.id.as_str())));
    let platform = option(TEXT, "platform", "The system Bonk runs on", true);
    let cpus = setup.cpus.iter();
    let cpus = choices(cpus.map(|(id, title)| (title.as_str(), id.as_str())));
    let cpu = option(
        TEXT,
        "arch",
        "Its processor; the most common one by default",
        false,
    );
    slash(
        "download",
        "Get a file of the latest Bonk release",
        vec![
            with(platform, "choices", platforms),
            with(cpu, "choices", cpus),
            edition(),
        ],
    )
}

fn packages(setup: &Setup) -> Value {
    let managers = setup.packages.iter();
    let managers = choices(managers.map(|p| (p.title.as_str(), p.id.as_str())));
    let manager = option(TEXT, "manager", "The package manager", true);
    slash(
        "packages",
        "Get the commands that add the repository and install Bonk",
        vec![with(manager, "choices", managers), edition()],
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

pub(super) fn commands(machines: &Machines, setup: &Setup, settings: &Settings) -> Vec<Value> {
    let code = searched("code", "The code, such as E1003, or words of its title");
    let file = option(
        FILE,
        "file",
        "The JSON file that bonk diagnose writes",
        true,
    );
    let member = option(MEMBER, "member", "The member to bonk", true);
    let simple = |name, description| slash(name, description, vec![]);
    let mut commands = vec![
        run(machines),
        simple("machines", "List the simulated machines and their files"),
        slash("explain", "Explain a Bonk error code", vec![code]),
        simple("release", "Show the latest release of Bonk"),
        download(setup),
        packages(setup),
        issue(&settings.repositories),
        slash(
            "diagnose",
            "Read the file bonk diagnose writes, shown to you alone",
            vec![file],
        ),
        simple("help", "List the commands of this bot"),
        slash("bonk", "Bonk a member", vec![member]),
    ];
    if settings.invite.is_some() {
        commands.push(simple("invite", "Get the invitation to the Bonk server"));
    }
    if settings.installable {
        commands.push(simple("add", "Add this bot to your server"));
    }
    commands.splice(3..3, catalog::commands());
    commands
}
