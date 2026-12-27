// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod complete;
mod component;
mod lookup;
mod moderation;
mod options;
mod report;
pub(crate) mod run;

use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionData, InteractionType};
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use crate::bot::{Bot, hour_now};
use crate::reply::{Reply, deferred};
use options::Options;

const PATIENCE: Duration = Duration::from_millis(2000);
const HEAD_START: Duration = Duration::from_millis(400);

const PRIVATE: &[&str] = &[
    "report",
    "warn",
    "timeout",
    "kick",
    "ban",
    "purge",
    "contributor",
    "Explain error codes",
];

pub async fn respond(bot: &Arc<Bot>, mut interaction: Interaction) -> InteractionResponse {
    if interaction.kind == InteractionType::Ping {
        return InteractionResponse {
            kind: InteractionResponseType::Pong,
            data: None,
        };
    }
    if interaction.guild_id != Some(bot.settings.guild) {
        return Reply::private("This bot serves the Bonk server only.").into_response();
    }
    match (interaction.kind, interaction.data.take()) {
        (
            InteractionType::ApplicationCommandAutocomplete,
            Some(InteractionData::ApplicationCommand(data)),
        ) => complete::respond(bot, &data),
        (InteractionType::ApplicationCommand, Some(InteractionData::ApplicationCommand(data))) => {
            command(bot, interaction, data).await
        }
        (InteractionType::MessageComponent, Some(InteractionData::MessageComponent(data))) => {
            component::respond(bot, &interaction, &data.custom_id)
        }
        _ => Reply::private("This interaction is not known.").into_response(),
    }
}

async fn command(
    bot: &Arc<Bot>,
    interaction: Interaction,
    data: Box<CommandData>,
) -> InteractionResponse {
    let private = PRIVATE.contains(&data.name.as_str());
    let token = interaction.token.clone();
    let worker = Arc::clone(bot);
    let mut task = tokio::spawn(async move { dispatch(&worker, &interaction, &data).await });
    match tokio::time::timeout(PATIENCE, &mut task).await {
        Ok(Ok(reply)) if reply.file.is_none() => reply.into_response(),
        Ok(Ok(reply)) => {
            let ready = tokio::spawn(async move { reply });
            finish_later(bot, ready, token);
            deferred(private)
        }
        Ok(Err(error)) => {
            tracing::error!(%error, "a command failed");
            Reply::private("This command failed. The failure is recorded.").into_response()
        }
        Err(_) => {
            finish_later(bot, task, token);
            deferred(private)
        }
    }
}

fn finish_later(bot: &Arc<Bot>, task: JoinHandle<Reply>, token: String) {
    let bot = Arc::clone(bot);
    tokio::spawn(async move {
        let reply = task.await.unwrap_or_else(|error| {
            tracing::error!(%error, "a command failed");
            Reply::private("This command failed. The failure is recorded.")
        });
        tokio::time::sleep(HEAD_START).await;
        let files: Vec<_> = reply.file.iter().cloned().collect();
        let sent = bot
            .http
            .interaction(bot.settings.application)
            .update_response(&token)
            .content(Some(&reply.content()))
            .components(Some(&reply.components()))
            .attachments(&files)
            .await;
        if let Err(error) = sent {
            tracing::error!(%error, "a late answer is not sent");
        }
    });
}

async fn dispatch(bot: &Arc<Bot>, interaction: &Interaction, data: &CommandData) -> Reply {
    let options = Options::new(data);
    let (counted, reply) = match data.name.as_str() {
        "run" => ("run", run::slash(bot, interaction, &options).await),
        "Run with Bonk" => ("run", run::message(bot, interaction, data).await),
        "machines" => ("machines", lookup::machines(bot)),
        "explain" => ("explain", lookup::explain(bot, options.text("code"))),
        "Explain error codes" => ("explain", lookup::explain_message(bot, data)),
        "image" => ("image", lookup::image(bot, options.text("name"))),
        "release" => ("release", lookup::release(bot)),
        "install" => ("install", lookup::install(bot, options.text("system"))),
        "issue" => (
            "issue",
            lookup::issue(bot, run::author(interaction), &options).await,
        ),
        "report" => (
            "report",
            report::read(bot, run::author(interaction), data).await,
        ),
        "help" => ("help", lookup::help(bot)),
        "bonk" => ("bonk", lookup::bonk(interaction, &options)),
        _ => (
            "moderation",
            moderation::act(bot, interaction, data, &options).await,
        ),
    };
    bot.store.count(counted, hour_now());
    reply
}
