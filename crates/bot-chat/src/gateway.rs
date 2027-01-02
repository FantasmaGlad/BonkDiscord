// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use tokio::sync::watch;
use twilight_gateway::{
    CloseFrame, Config, ConfigBuilder, Event, EventTypeFlags, Intents, Shard, ShardId, StreamExt,
};
use twilight_model::gateway::CloseCode;
use twilight_model::gateway::payload::outgoing::update_presence::UpdatePresencePayload;
use twilight_model::gateway::presence::{Activity, ActivityType, MinimalActivity, Status};

use crate::bot::Bot;
use crate::cause::cause;
use crate::codes::{NO_CONTENT, answer_codes};
use crate::mention::answer_mention;

const DISALLOWED: u16 = CloseCode::DisallowedIntents as u16;

enum End {
    Stopped,
    Disallowed,
    Lost,
}

pub async fn listen(
    bot: Arc<Bot>,
    token: String,
    address: Option<String>,
    mut stop: watch::Receiver<bool>,
) {
    let mut reads = bot.reads_messages().await;
    loop {
        let config = configure(&token, address.as_deref(), intents(reads));
        let mut shard = Shard::with_config(ShardId::ONE, config);
        match hear(&bot, &mut shard, &mut stop).await {
            End::Stopped => return leave(shard).await,
            End::Disallowed if reads => {
                tracing::warn!("{NO_CONTENT}");
                reads = false;
            }
            End::Disallowed | End::Lost => return bot.lose_gateway().await,
        }
    }
}

async fn leave(mut shard: Shard) {
    shard.close(CloseFrame::NORMAL);
    while let Some(event) = shard.next_event(EventTypeFlags::empty()).await {
        if event.is_err() {
            break;
        }
    }
}

async fn hear(bot: &Arc<Bot>, shard: &mut Shard, stop: &mut watch::Receiver<bool>) -> End {
    let wanted = EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_DELETE;
    let mut end = End::Lost;
    loop {
        let event = tokio::select! {
            event = shard.next_event(wanted) => event,
            _ = stop.changed() => return End::Stopped,
        };
        match event {
            Some(Ok(Event::GatewayClose(frame))) => {
                bot.set_connected(false);
                if frame.is_some_and(|frame| frame.code == DISALLOWED) {
                    end = End::Disallowed;
                }
            }
            Some(Ok(event)) => receive(bot, event).await,
            Some(Err(error)) => {
                tracing::warn!(
                    error = cause(&error),
                    "an event of the gateway is not readable"
                );
            }
            None => return end,
        }
    }
}

async fn receive(bot: &Arc<Bot>, event: Event) {
    match event {
        Event::MessageCreate(message) => {
            let own = Arc::clone(bot);
            bot.work.start(async move {
                answer_mention(&own, &message).await;
                answer_codes(&own, &message).await;
            });
        }
        Event::Ready(ready) => {
            let servers: Vec<_> = ready.guilds.iter().map(|known| known.id).collect();
            tracing::info!(servers = servers.len(), "gateway ready");
            bot.set_connected(true);
            bot.meet(&servers).await;
        }
        Event::Resumed => bot.set_connected(true),
        Event::GuildCreate(server) => bot.enter(server.id()).await,
        Event::GuildDelete(server) if server.unavailable != Some(true) => bot.leave(server.id),
        _ => {}
    }
}

impl Bot {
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

fn configure(token: &str, address: Option<&str>, intents: Intents) -> Config {
    let activity = MinimalActivity {
        kind: ActivityType::Listening,
        name: "/help".to_owned(),
        url: None,
    };
    let mut builder = ConfigBuilder::new(token.to_owned(), intents);
    if let Some(address) = address {
        builder = builder.proxy_url(address.to_owned());
    }
    match UpdatePresencePayload::new([Activity::from(activity)], false, None, Status::Online) {
        Ok(presence) => builder.presence(presence).build(),
        Err(error) => {
            tracing::error!(%error, "presence");
            builder.build()
        }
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
