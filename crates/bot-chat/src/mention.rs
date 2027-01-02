// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::Instant;

use bot_text::Language;
use tokio::sync::watch;
use twilight_gateway::{
    CloseFrame, Config, ConfigBuilder, Event, EventTypeFlags, Intents, Shard, ShardId, StreamExt,
};
use twilight_model::channel::Message;
use twilight_model::channel::message::AllowedMentions;
use twilight_model::gateway::payload::outgoing::update_presence::UpdatePresencePayload;
use twilight_model::gateway::presence::{Activity, ActivityType, MinimalActivity, Status};
use twilight_model::id::Id;

use crate::ask::Ask;
use crate::bot::Bot;
use crate::codes::answer_codes;
use crate::interaction::run::run;
use crate::refused::{Failure, failure};
use crate::reply::{Reply, flags};
use bot_core::moment::hour_now;

pub async fn listen(bot: Arc<Bot>, token: String, mut stop: watch::Receiver<bool>) {
    let heard = intents(bot.reads_messages().await);
    let mut shard = Shard::with_config(ShardId::ONE, configure(token, heard));
    let wanted = EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_DELETE;
    loop {
        let event = tokio::select! {
            event = shard.next_event(wanted) => event,
            _ = stop.changed() => break,
        };
        match event {
            Some(Ok(Event::MessageCreate(message))) => {
                let own = Arc::clone(&bot);
                bot.work.start(async move {
                    answer_mention(&own, &message).await;
                    answer_codes(&own, &message).await;
                });
            }
            Some(Ok(Event::Ready(ready))) => {
                let servers: Vec<_> = ready.guilds.iter().map(|known| known.id).collect();
                tracing::info!(servers = servers.len(), "gateway ready");
                bot.set_connected(true);
                bot.meet(&servers).await;
            }
            Some(Ok(Event::Resumed)) => bot.set_connected(true),
            Some(Ok(Event::GuildCreate(server))) => bot.enter(server.id()).await,
            Some(Ok(Event::GuildDelete(server))) => {
                if server.unavailable != Some(true) {
                    bot.leave(server.id);
                }
            }
            Some(Ok(_)) => bot.set_connected(false),
            Some(Err(error)) => tracing::warn!(%error, "gateway"),
            None => {
                bot.lose_gateway().await;
                return;
            }
        }
    }
    shard.close(CloseFrame::NORMAL);
    while let Some(event) = shard.next_event(EventTypeFlags::empty()).await {
        if event.is_err() {
            break;
        }
    }
}

impl Bot {
    pub(crate) async fn reply_to(&self, message: &Message, reply: &Reply) {
        let files: Vec<_> = reply.file.iter().cloned().collect();
        let sent = self
            .http
            .create_message(message.channel_id)
            .reply(message.id)
            .fail_if_not_exists(false)
            .content(&reply.content())
            .components(&reply.components())
            .attachments(&files)
            .flags(flags(false))
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await;
        if let Err(error) = sent {
            tracing::warn!(%error, "a message is not answered");
            if failure(&error) == Failure::Refused {
                let channel = message.channel_id.get();
                self.closed_channels.put(channel, Instant::now());
            }
        }
    }

    pub async fn lose_gateway(&self) {
        self.set_connected(false);
        tracing::error!("the gateway is closed for good");
        self.log("The gateway is closed: mentions are not answered.")
            .await;
    }
}

fn intents(reads_messages: bool) -> Intents {
    let base = Intents::GUILD_MESSAGES | Intents::GUILDS;
    if reads_messages {
        base | Intents::MESSAGE_CONTENT
    } else {
        base
    }
}

fn configure(token: String, intents: Intents) -> Config {
    let activity = MinimalActivity {
        kind: ActivityType::Listening,
        name: "/help".to_owned(),
        url: None,
    };
    let builder = ConfigBuilder::new(token, intents);
    match UpdatePresencePayload::new([Activity::from(activity)], false, None, Status::Online) {
        Ok(presence) => builder.presence(presence).build(),
        Err(error) => {
            tracing::error!(%error, "presence");
            builder.build()
        }
    }
}

pub async fn answer_mention(bot: &Arc<Bot>, message: &Message) {
    let Some(request) = request(bot, message) else {
        return;
    };
    let author = message.author.id.get();
    if !is_admitted(bot, message) {
        return;
    }
    let ask = Ask {
        bot: Arc::clone(bot),
        id: message.id.get(),
        language: message
            .guild_id
            .map_or_else(Language::default, |server| bot.language_of(server.get())),
        member: author,
        server: message.guild_id.map(Id::get),
        manages: false,
        moderates: false,
    };
    let reply = if request.is_empty() {
        Reply::public(ask.text("mention.empty"))
    } else {
        let (machine, script) = split_machine(bot, request);
        run(&ask, machine, script).await
    };
    bot.store.count("run", hour_now());
    bot.reply_to(message, &reply).await;
}

pub(crate) fn is_admitted(bot: &Bot, message: &Message) -> bool {
    let now = Instant::now();
    let crowd = message.guild_id.map(Id::get);
    !bot.closed_channels.holds(message.channel_id.get(), now)
        && bot.mentions.admit(message.author.id.get(), now).is_ok()
        && crowd.is_none_or(|server| bot.mention_crowds.admit(server, now).is_ok())
}

pub(crate) fn request<'a>(bot: &Bot, message: &'a Message) -> Option<&'a str> {
    if message.author.bot || message.guild_id.is_none() || bot.is_blocked(message.guild_id) {
        return None;
    }
    let id = bot.settings.application;
    let content = message.content.trim_start();
    content
        .strip_prefix(&format!("<@{id}>"))
        .or_else(|| content.strip_prefix(&format!("<@!{id}>")))
        .map(str::trim)
}

fn split_machine<'a>(bot: &Bot, request: &'a str) -> (Option<&'a str>, &'a str) {
    let (first, rest) = request
        .split_once(char::is_whitespace)
        .unwrap_or((request, ""));
    if bot.simulator.machines().find(first).is_some() {
        (Some(first), rest)
    } else {
        (None, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_privileged_intent_is_asked_only_when_it_is_given() {
        assert!(!intents(false).contains(Intents::MESSAGE_CONTENT));
        assert_eq!(intents(true), intents(false) | Intents::MESSAGE_CONTENT);
    }
}
