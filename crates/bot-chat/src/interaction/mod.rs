// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod attachment;
mod complete;
mod component;
mod diagnose;
mod find;
mod follow;
mod hash;
mod image;
mod lookup;
mod names;
mod options;
mod recommend;
pub(crate) mod run;
mod setup;

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::task::JoinHandle;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionData, InteractionType};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use crate::bot::Bot;
use crate::reply::{Reply, deferred, flags};
use bot_core::moment::hour_now;
use options::Options;

const PATIENCE: Duration = Duration::from_millis(2000);
const HEAD_START: Duration = Duration::from_millis(400);

const FAILED: &str = "This command failed. Try again.";

struct Late {
    token: String,
    private: bool,
    started: Instant,
}

pub async fn respond(bot: &Arc<Bot>, interaction: Interaction) -> InteractionResponse {
    if interaction.kind == InteractionType::Ping {
        return InteractionResponse {
            kind: InteractionResponseType::Pong,
            data: None,
        };
    }
    let started = Instant::now();
    let response = answer(bot, interaction, started).await;
    if response.kind != InteractionResponseType::DeferredChannelMessageWithSource {
        measure(bot, started);
    }
    response
}

fn measure(bot: &Bot, started: Instant) {
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    bot.store.answered(hour_now(), millis);
}

fn is_ours(bot: &Bot, interaction: &Interaction) -> bool {
    let stops = matches!(&interaction.data, Some(InteractionData::MessageComponent(data))
        if data.custom_id.split(':').next() == Some(component::UNFOLLOW));
    interaction.guild_id == Some(bot.settings.guild) || (interaction.guild_id.is_none() && stops)
}

async fn answer(
    bot: &Arc<Bot>,
    mut interaction: Interaction,
    started: Instant,
) -> InteractionResponse {
    if !is_ours(bot, &interaction) {
        return Reply::private("This bot serves the Bonk server only.").into_response();
    }
    match (interaction.kind, interaction.data.take()) {
        (
            InteractionType::ApplicationCommandAutocomplete,
            Some(InteractionData::ApplicationCommand(data)),
        ) => complete::respond(bot, run::author(&interaction), &data),
        (InteractionType::ApplicationCommand, Some(InteractionData::ApplicationCommand(data))) => {
            command(bot, interaction, data, started).await
        }
        (InteractionType::MessageComponent, Some(InteractionData::MessageComponent(data))) => {
            component::respond(bot, &interaction, &data)
        }
        _ => Reply::private("This control has expired. Run the command again.").into_response(),
    }
}

async fn command(
    bot: &Arc<Bot>,
    interaction: Interaction,
    data: Box<CommandData>,
    started: Instant,
) -> InteractionResponse {
    let Some(name) = names::named(&data.name) else {
        return Reply::private("This command has changed. Reload Discord, then try again.")
            .into_response();
    };
    bot.store.count(name.counted, hour_now());
    let late = Late {
        token: interaction.token.clone(),
        private: name.private,
        started,
    };
    let worker = Arc::clone(bot);
    let mut task = tokio::spawn(async move { dispatch(&worker, &interaction, &data).await });
    match tokio::time::timeout(PATIENCE, &mut task).await {
        Ok(Ok(reply)) if reply.file.is_none() => reply.into_response(),
        Ok(Ok(reply)) => {
            let ready = tokio::spawn(async move { reply });
            finish_later(bot, ready, late);
            deferred(name.private)
        }
        Ok(Err(error)) => {
            tracing::error!(%error, "a command failed");
            Reply::private(FAILED).into_response()
        }
        Err(_) => {
            finish_later(bot, task, late);
            deferred(name.private)
        }
    }
}

fn finish_later(bot: &Arc<Bot>, task: JoinHandle<Reply>, late: Late) {
    let own = Arc::clone(bot);
    bot.work.start(async move {
        let bot = own;
        let reply = task.await.unwrap_or_else(|error| {
            tracing::error!(%error, "a command failed");
            Reply::private(FAILED)
        });
        tokio::time::sleep(HEAD_START).await;
        let sent = if reply.private && !late.private {
            tell_alone(&bot, &reply, &late.token).await
        } else {
            complete(&bot, &reply, &late.token).await
        };
        measure(&bot, late.started);
        if let Err(error) = sent {
            tracing::error!(%error, "a late answer is not sent");
        }
    });
}

async fn complete(bot: &Bot, reply: &Reply, token: &str) -> Result<(), twilight_http::Error> {
    let files: Vec<_> = reply.file.iter().cloned().collect();
    bot.http
        .interaction(bot.settings.application)
        .update_response(token)
        .content(Some(&reply.content()))
        .components(Some(&reply.components()))
        .attachments(&files)
        .allowed_mentions(Some(&AllowedMentions::default()))
        .flags(MessageFlags::SUPPRESS_EMBEDS)
        .await
        .map(|_| ())
}

async fn tell_alone(bot: &Bot, reply: &Reply, token: &str) -> Result<(), twilight_http::Error> {
    let client = bot.http.interaction(bot.settings.application);
    client.delete_response(token).await?;
    let files: Vec<_> = reply.file.iter().cloned().collect();
    client
        .create_followup(token)
        .content(&reply.content())
        .components(&reply.components())
        .attachments(&files)
        .allowed_mentions(Some(&AllowedMentions::default()))
        .flags(flags(true))
        .await
        .map(|_| ())
}

pub(super) fn targeted(data: &CommandData) -> &str {
    let resolved = data.resolved.as_ref();
    let message = resolved.and_then(|resolved| resolved.messages.values().next());
    message.map_or("", |message| message.content.as_str())
}

async fn dispatch(bot: &Arc<Bot>, interaction: &Interaction, data: &CommandData) -> Reply {
    let options = Options::new(data);
    let author = run::author(interaction);
    match data.name.as_str() {
        "run" => run::slash(bot, interaction, &options).await,
        "Run with Bonk" => run::message(bot, interaction, data).await,
        "machines" => lookup::machines(bot),
        "explain" => lookup::explain(bot, options.text("code")),
        "Explain error codes" => lookup::explain_message(bot, data),
        "image" => image::image(bot, options.text("name")),
        "find" => find::slash(bot, &options),
        "hash" => hash::slash(bot, author, data, &options).await,
        "Check hashes" => hash::message(bot, data),
        "compare" => image::compare(bot, &options),
        "recommend" => recommend::start(bot),
        "follow" => follow::slash(bot, author, &options),
        "unfollow" => follow::stop(bot, author, options.text("system")),
        "release" => lookup::release(bot),
        "download" => setup::download(bot, &options),
        "packages" => setup::packages(bot, &options),
        "issue" => lookup::issue(bot, author, &options).await,
        "diagnose" => diagnose::read(bot, author, data).await,
        "invite" => lookup::invite(bot),
        "add" => lookup::add(bot),
        "help" => lookup::help(bot),
        "bonk" => lookup::bonk(interaction, &options),
        _ => Reply::private("This command has changed. Reload Discord, then try again."),
    }
}
