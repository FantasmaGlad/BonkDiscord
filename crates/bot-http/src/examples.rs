// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use bot_simulation::{Ending, Script};
use serde_json::{Value, json};

use crate::answer::unavailable;
use crate::{Service, Shared};

const EVERY_DISK: &str = "bonk list --all";

type Fault = Box<dyn std::error::Error + Send + Sync>;

fn entry(machine: &str, run: &str, transcript: &str, ending: Ending) -> Value {
    json!({
        "machine": machine, "run": run, "transcript": transcript.trim_end(),
        "exit_code": ending.exit_code(), "ending": ending.id(),
    })
}

async fn play(service: &Service, machine: &str, run: &str) -> Result<Value, Fault> {
    let script = Script::parse(run)?;
    let outcome = service.bot.simulator.run(machine, &script).await?;
    Ok(entry(machine, run, &outcome.transcript(), outcome.ending()))
}

async fn played(service: &Service, machine: &str, run: &str) -> Option<Value> {
    let played = play(service, machine, run).await;
    played
        .inspect_err(|error| tracing::error!(%error, machine, run, "an example does not answer"))
        .ok()
}

async fn play_all(service: &Service) -> Option<Value> {
    let mut commands = Vec::new();
    for example in service.bot.knowledge.examples.all() {
        let mut entry = played(service, &example.machine, &example.run).await?;
        entry["command"] = json!(example.command);
        commands.push(entry);
    }
    let mut machines = Vec::new();
    for machine in service.bot.simulator.machines().all() {
        machines.push(played(service, &machine.id, EVERY_DISK).await?);
    }
    Some(json!({
        "schema_version": 1,
        "bonk": service.bot.knowledge.version,
        "commands": commands,
        "machines": machines,
    }))
}

pub(crate) async fn every(State(service): Shared) -> Response {
    match play_all(&service).await {
        Some(examples) => Json(examples).into_response(),
        None => unavailable("an example does not answer"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_example_is_given_raw_with_its_ending() {
        let transcript = "$ bonk info '<b>'\n[E1003] \"a\" & b";
        for (ending, code, id) in [
            (Ending::Exit(3), json!(3), "exit"),
            (Ending::Output, Value::Null, "output"),
            (Ending::Resource, Value::Null, "resource"),
        ] {
            assert_eq!(
                entry("m", "info '<b>'", &format!("{transcript}\n"), ending),
                json!({"machine": "m", "run": "info '<b>'", "exit_code": code, "ending": id,
                    "transcript": transcript})
            );
        }
    }
}
