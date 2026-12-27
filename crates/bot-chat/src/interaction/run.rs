// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use bot_simulation::{Outcome, Script, SimulatorError};
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::http::attachment::Attachment;

use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const SHOWN: usize = 1600;
const MAX_CODES: usize = 3;
const DRY_RUN: &str =
    "On a simulated machine, a write takes `--dry-run`, or `--simulate` with an image file.";

pub(super) async fn slash(
    bot: &Arc<Bot>,
    interaction: &Interaction,
    options: &Options<'_>,
) -> Reply {
    let command = options.text("command").unwrap_or_default();
    run(bot, author(interaction), options.text("machine"), command).await
}

pub(super) async fn message(
    bot: &Arc<Bot>,
    interaction: &Interaction,
    data: &CommandData,
) -> Reply {
    let content = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.messages.values().next())
        .map(|message| message.content.as_str())
        .unwrap_or_default();
    run(bot, author(interaction), None, content).await
}

fn author(interaction: &Interaction) -> u64 {
    interaction.author_id().map_or(0, |id| id.get())
}

pub(crate) async fn run(bot: &Bot, author: u64, machine: Option<&str>, source: &str) -> Reply {
    let script = match Script::parse(source) {
        Ok(script) => script,
        Err(refusal) => return Reply::private(refusal.to_string()),
    };
    let machine = machine.unwrap_or(&bot.settings.default_machine);
    if !bot.simulator.is_cached(Some(machine), &script)
        && let Err(wait) = bot.limiter.admit(author, Instant::now())
    {
        let seconds = wait.as_secs() + 1;
        return Reply::private(format!("Too many commands. Try again in {seconds} s."));
    }
    let title = bot
        .simulator
        .machines()
        .find(machine)
        .map_or(machine, |machine| machine.title.as_str());
    let reply = match bot.simulator.run(Some(machine), &script).await {
        Ok(outcome) => show(bot, title, &outcome),
        Err(SimulatorError::TimedOut(outcome)) => show(bot, title, &outcome),
        Err(SimulatorError::Busy) => {
            return Reply::private("All the simulated machines are busy. Try again in a moment.");
        }
        Err(error) => {
            tracing::error!(%error, "a simulation failed");
            return Reply::private("The simulation failed. The failure is recorded.");
        }
    };
    reply.action("Remove", format!("delete:{author}"))
}

fn show(bot: &Bot, title: &str, outcome: &Outcome) -> Reply {
    let mut transcript = String::new();
    let mut code = None;
    for (command, step) in &outcome.steps {
        let _ = writeln!(transcript, "$ {command}\n{}", step.output.trim_end());
        if step.truncated {
            transcript.push_str("[output cut]\n");
        }
        code = step.code;
    }
    let mut end = match code {
        _ if outcome.timed_out => "Stopped at the time limit.".to_owned(),
        Some(code) => format!("Exit code {code}."),
        None => "Stopped by a resource limit.".to_owned(),
    };
    if transcript.contains("[E5005]") {
        let _ = write!(end, " {DRY_RUN}");
    }
    let shown = text::cut(&transcript, SHOWN);
    let cut = shown.len() < transcript.trim_end().len();
    let mut reply = Reply::public(format!(
        "**{title}**\n{}\n{end} `bonk {}`",
        text::code_block("text", &shown),
        bot.knowledge.version
    ));
    if cut {
        let bytes = transcript.clone().into_bytes();
        reply.file = Some(Attachment::from_bytes("output.txt".to_owned(), bytes, 1));
    }
    for known in bot
        .knowledge
        .codes
        .named_in(&transcript)
        .iter()
        .take(MAX_CODES)
    {
        reply = reply.action(
            &format!("Explain {}", known.code),
            format!("explain:{}", known.code),
        );
    }
    reply
}
