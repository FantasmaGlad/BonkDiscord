// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::Instant;

use bot_text::Language;
use twilight_model::channel::Message;
use twilight_model::channel::message::AllowedMentions;
use twilight_model::id::Id;

use crate::ask::Ask;
use crate::bot::Bot;
use crate::cause::cause;
use crate::interaction::run::run;
use crate::refused::{Failure, failure};
use crate::reply::{Reply, flags};
use bot_core::moment::hour_now;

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
            tracing::warn!(error = cause(&error), "a message is not answered");
            if failure(&error) == Failure::Refused {
                let channel = message.channel_id.get();
                self.closed_channels.put(channel, Instant::now());
            }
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
