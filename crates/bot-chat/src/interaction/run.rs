// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;

use bot_simulation::{Ending, MAX_CHARS, MAX_LINES, Outcome, Refusal, Script, SimulatorError};
use bot_text::Language;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::http::attachment::Attachment;

use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const SHOWN: usize = 1600;
const MAX_CODES: usize = 3;

pub(super) async fn slash(ask: &Ask, options: &Options<'_>) -> Reply {
    let command = options.text("command").unwrap_or_default();
    run(ask, options.text("machine"), command).await
}

pub(super) async fn message(ask: &Ask, data: &CommandData) -> Reply {
    run(ask, None, super::targeted(data)).await
}

pub(crate) async fn run(ask: &Ask, machine: Option<&str>, source: &str) -> Reply {
    let script = match Script::parse(source) {
        Ok(script) => script,
        Err(refusal) => return Reply::private(explain(ask, &refusal)),
    };
    let bot = &ask.bot;
    let machine = machine.unwrap_or(&bot.settings.default_machine);
    if !bot.simulator.is_cached(machine, &script)
        && let Some(refusal) = ask.refusal()
    {
        return refusal;
    }
    let known = bot.simulator.machines().find(machine);
    let title = known.map_or(machine, |known| {
        ask.language.data("machine", &known.id, &known.title)
    });
    let reply = match bot.simulator.run(machine, &script).await {
        Ok(outcome) => show(ask, title, &outcome),
        Err(SimulatorError::TimedOut(outcome)) => show(ask, title, &outcome),
        Err(SimulatorError::Busy) => return ask.refuse("run.busy"),
        Err(error) => {
            tracing::error!(%error, "a simulation failed");
            return ask.refuse("run.failed");
        }
    };
    reply.action(ask.text("remove.label"), format!("delete:{}", ask.member))
}

fn explain(ask: &Ask, refusal: &Refusal) -> String {
    let because = |key: &str, name: &str, reason: &str| {
        let reason = ask.text(&format!("reason.{reason}"));
        ask.fill(key, &[("name", &name), ("reason", &reason)])
    };
    let one = |key: &str, name: &str, value: &dyn Display| ask.fill(key, &[(name, value)]);
    match refusal {
        Refusal::Empty => ask.text("refusal.empty").to_owned(),
        Refusal::OpenQuote => ask.text("refusal.quote").to_owned(),
        Refusal::Control => ask.text("refusal.control").to_owned(),
        Refusal::TooLong => one("refusal.long", "limit", &MAX_CHARS),
        Refusal::TooManyLines => one("refusal.lines", "limit", &MAX_LINES),
        Refusal::Shell('`') => ask.text("refusal.backtick").to_owned(),
        Refusal::Shell(found) => one("refusal.shell", "found", found),
        Refusal::Command(name) => one("refusal.command", "name", &name.replace('`', "")),
        Refusal::Address => because("refusal.address", "", "network"),
        Refusal::Option { option, reason } => because("refusal.option", option, reason.id()),
        Refusal::Unavailable { command, reason } => {
            because("refusal.unavailable", command, reason.id())
        }
    }
}

#[must_use]
pub fn ending(outcome: &Outcome, language: Language) -> String {
    match outcome.ending() {
        Ending::Time => language.text("ending.time").to_owned(),
        Ending::Output => language.text("ending.output").to_owned(),
        Ending::Resource => language.text("ending.resource").to_owned(),
        Ending::Exit(code) => language.fill("ending.exit", &[("code", &code)]),
    }
}

fn show(ask: &Ask, title: &str, outcome: &Outcome) -> Reply {
    let transcript = outcome.transcript();
    let mut end = ending(outcome, ask.language);
    if transcript.contains("[E5005]") {
        end = format!("{end} {}", ask.text("run.dry"));
    }
    let safe = text::unfenced(&transcript);
    let shown = text::cut(&safe, SHOWN);
    let cut = shown.len() < safe.trim_end().len();
    let knowledge = &ask.bot.knowledge;
    let mut reply = Reply::public(format!(
        "**{title}**\n{}\n{end} `bonk {}`",
        text::code_block("text", &shown),
        knowledge.version
    ));
    if cut {
        let bytes = transcript.clone().into_bytes();
        reply.file = Some(Attachment::from_bytes("output.txt".to_owned(), bytes, 1));
    }
    for known in knowledge.codes.named_in(&transcript).iter().take(MAX_CODES) {
        reply = reply.action(
            &ask.fill("run.explain", &[("code", &known.code)]),
            format!("explain:{}", known.code),
        );
    }
    reply
}
