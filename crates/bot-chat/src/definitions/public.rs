// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::{Edition, Setup};
use bot_simulation::Machines;
use serde_json::{Value, json};

use super::build::{
    FILE, MEMBER, NUMBER, TEXT, choice, chosen, for_managers, option, searched, slash, with,
};
use super::catalog;
use crate::settings::Settings;

fn run(machines: &Machines) -> Value {
    let known = machines
        .all()
        .iter()
        .map(|m| (m.id.as_str(), m.title.as_str()));
    let command = option(TEXT, "command", "command", true);
    let machine = option(TEXT, "machine", "machine", false);
    let options = vec![
        with(command, "max_length", json!(1000)),
        chosen(machine, "machine", known),
    ];
    slash("run", options)
}

fn edition() -> Value {
    let known = Edition::ALL.map(|edition| {
        let key = format!("edition.{}", edition.id());
        choice(edition.id(), |language| language.text(&key))
    });
    with(
        option(TEXT, "edition", "edition", false),
        "choices",
        json!(known),
    )
}

fn download(setup: &Setup) -> Value {
    let platforms = setup.downloads.iter();
    let platforms = platforms.map(|d| (d.id.as_str(), d.title.as_str()));
    let cpus = setup
        .cpus
        .iter()
        .map(|(id, title)| (id.as_str(), title.as_str()));
    let options = vec![
        chosen(
            option(TEXT, "platform", "platform", true),
            "platform",
            platforms,
        ),
        chosen(option(TEXT, "arch", "cpu", false), "cpu", cpus),
        edition(),
    ];
    slash("download", options)
}

fn packages(setup: &Setup) -> Value {
    let managers = setup.packages.iter();
    let managers = managers.map(|p| (p.id.as_str(), p.title.as_str()));
    let manager = option(TEXT, "manager", "manager", true);
    slash(
        "packages",
        vec![chosen(manager, "manager", managers), edition()],
    )
}

pub(super) fn issue(repositories: &[String]) -> Value {
    let known = repositories.iter().map(|r| (r.as_str(), r.as_str()));
    let number = option(NUMBER, "number", "number", true);
    let repository = option(TEXT, "repository", "repository", false);
    let options = vec![
        with(number, "min_value", json!(1)),
        chosen(repository, "repository", known),
    ];
    slash("issue", options)
}

pub(super) fn commands(machines: &Machines, setup: &Setup, settings: &Settings) -> Vec<Value> {
    let simple = |name| slash(name, vec![]);
    let mut commands = vec![
        run(machines),
        simple("machines"),
        slash("explain", vec![searched("code", "code", true)]),
    ];
    commands.extend(catalog::commands());
    commands.extend([
        simple("release"),
        download(setup),
        packages(setup),
        slash("diagnose", vec![option(FILE, "file", "report", true)]),
        slash("tutorial", vec![searched("guide", "guide", false)]),
        simple("stats"),
        for_managers(simple("setup")),
        simple("help"),
        slash("bonk", vec![option(MEMBER, "member", "member", true)]),
    ]);
    if settings.invite.is_some() {
        commands.push(simple("invite"));
    }
    if settings.installable {
        commands.push(simple("add"));
    }
    commands
}
