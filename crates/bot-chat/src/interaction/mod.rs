// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod attachment;
mod complete;
mod component;
mod find;
mod follow;
mod hash;
mod image;
mod lookup;
mod moderation;
mod options;
mod recommend;
mod report;
pub(crate) mod run;
mod setup;

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::task::JoinHandle;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionData, InteractionType};
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use crate::bot::Bot;
use crate::moment::hour_now;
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
    "Check hashes",
    "recommend",
    "follow",
    "unfollow",
];

pub async fn respond(bot: &Arc<Bot>, interaction: Interaction) -> InteractionResponse {
    if interaction.kind == InteractionType::Ping {
        return InteractionResponse {
            kind: InteractionResponseType::Pong,
            data: None,
        };
    }
    let started = Instant::now();
    let response = answer(bot, interaction).await;
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    bot.store.answered(hour_now(), millis);
    response
}

fn is_ours(bot: &Bot, interaction: &Interaction) -> bool {
    let stops = matches!(&interaction.data, Some(InteractionData::MessageComponent(data))
        if data.custom_id.split(':').next() == Some(component::UNFOLLOW));
    interaction.guild_id == Some(bot.settings.guild) || (interaction.guild_id.is_none() && stops)
}

async fn answer(bot: &Arc<Bot>, mut interaction: Interaction) -> InteractionResponse {
    if !is_ours(bot, &interaction) {
        return Reply::private("This bot serves the Bonk server only.").into_response();
    }
    match (interaction.kind, interaction.data.take()) {
        (
            InteractionType::ApplicationCommandAutocomplete,
            Some(InteractionData::ApplicationCommand(data)),
        ) => complete::respond(bot, run::author(&interaction), &data),
        (InteractionType::ApplicationCommand, Some(InteractionData::ApplicationCommand(data))) => {
            command(bot, interaction, data).await
        }
        (InteractionType::MessageComponent, Some(InteractionData::MessageComponent(data))) => {
            component::respond(bot, &interaction, &data)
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

pub(super) fn targeted(data: &CommandData) -> &str {
    let resolved = data.resolved.as_ref();
    let message = resolved.and_then(|resolved| resolved.messages.values().next());
    message.map_or("", |message| message.content.as_str())
}

async fn dispatch(bot: &Arc<Bot>, interaction: &Interaction, data: &CommandData) -> Reply {
    let options = Options::new(data);
    let author = run::author(interaction);
    let (counted, reply) = match data.name.as_str() {
        "run" => ("run", run::slash(bot, interaction, &options).await),
        "Run with Bonk" => ("run", run::message(bot, interaction, data).await),
        "machines" => ("machines", lookup::machines(bot)),
        "explain" => ("explain", lookup::explain(bot, options.text("code"))),
        "Explain error codes" => ("explain", lookup::explain_message(bot, data)),
        "image" => ("image", image::image(bot, options.text("name"))),
        "find" => ("find", find::slash(bot, &options)),
        "hash" => ("hash", hash::slash(bot, author, data, &options).await),
        "Check hashes" => ("hash", hash::message(bot, data)),
        "compare" => ("compare", image::compare(bot, &options)),
        "recommend" => ("recommend", recommend::start(bot)),
        "follow" => ("follow", follow::slash(bot, author, &options)),
        "unfollow" => ("follow", follow::stop(bot, author, options.text("system"))),
        "release" => ("release", lookup::release(bot)),
        "download" => ("download", setup::download(bot, &options)),
        "packages" => ("packages", setup::packages(bot, &options)),
        "issue" => ("issue", lookup::issue(bot, author, &options).await),
        "report" => ("report", report::read(bot, author, data).await),
        "server" => ("server", lookup::server(bot)),
        "invite" => ("invite", lookup::invite(bot)),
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
