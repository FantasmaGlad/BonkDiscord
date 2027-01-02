// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bot_core::{Aside, Checks, Knowledge, Limiter, Work};
use bot_simulation::Simulator;
use bot_store::Store;
use tokio::sync::Notify;
use twilight_http::Client;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;

use crate::cause::cause;
use crate::claim::Board;
use crate::interaction::setup::Drafts;
use crate::reply::LIMIT;
use crate::settings::Settings;
use crate::text;

pub struct Parts {
    pub settings: Settings,
    pub knowledge: Knowledge,
    pub simulator: Simulator,
    pub store: Store,
    pub http: Client,
    pub github: bot_github::Client,
}

pub struct Bot {
    pub settings: Settings,
    pub knowledge: Knowledge,
    pub simulator: Simulator,
    pub store: Store,
    pub checks: Checks,
    pub catalog_due: Notify,
    pub work: Work,
    pub(crate) http: Client,
    pub(crate) github: bot_github::Client,
    pub members: Limiter,
    pub mail: Notify,
    pub(crate) crowds: Limiter,
    pub(crate) present: Mutex<BTreeSet<u64>>,
    pub(crate) drafts: Drafts,
    pub(crate) lookups: Limiter,
    pub(crate) mentions: Limiter,
    pub(crate) mention_crowds: Limiter,
    pub(crate) closed_channels: Aside,
    pub(crate) unheard_channels: Aside,
    pub(crate) explaining: tokio::sync::Mutex<()>,
    pub(crate) forum: tokio::sync::Mutex<Board>,
    pub(crate) announcing: tokio::sync::Mutex<()>,
    connected: AtomicBool,
    greeted: Notify,
}

impl Bot {
    #[must_use]
    pub fn new(parts: Parts) -> Self {
        Self {
            github: parts.github,
            settings: parts.settings,
            knowledge: parts.knowledge,
            simulator: parts.simulator,
            store: parts.store,
            http: parts.http,
            checks: Checks::default(),
            catalog_due: Notify::new(),
            work: Work::default(),
            members: Limiter::new(5, Duration::from_secs(6)),
            mail: Notify::new(),
            crowds: Limiter::new(40, Duration::from_secs(1)),
            present: Mutex::default(),
            drafts: Drafts::default(),
            lookups: Limiter::new(15, Duration::from_secs(150)),
            mentions: Limiter::new(5, Duration::from_secs(6)),
            mention_crowds: Limiter::new(20, Duration::from_secs(3)),
            closed_channels: Aside::new(Duration::from_secs(600)),
            unheard_channels: Aside::new(Duration::from_secs(3600)),
            explaining: tokio::sync::Mutex::new(()),
            forum: tokio::sync::Mutex::default(),
            announcing: tokio::sync::Mutex::new(()),
            connected: AtomicBool::new(false),
            greeted: Notify::new(),
        }
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn set_connected(&self, connected: bool) {
        self.connected.store(connected, Ordering::Relaxed);
        if connected {
            self.greeted.notify_one();
        }
    }

    pub async fn connects_within(&self, patience: Duration) -> bool {
        self.is_connected()
            || tokio::time::timeout(patience, self.greeted.notified())
                .await
                .is_ok()
    }

    pub async fn register_commands(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let commands = crate::commands(
            self.simulator.machines(),
            &self.knowledge.setup,
            &self.settings,
        )?;
        let client = self.http.interaction(self.settings.application);
        client.set_global_commands(&commands.everywhere).await?;
        client
            .set_guild_commands(self.settings.guild, &commands.at_home)
            .await?;
        Ok(())
    }

    pub async fn log(&self, line: &str) {
        tracing::info!(line, "bot log");
        self.post(self.settings.channels.bot_log, line).await;
    }

    pub(crate) async fn post(&self, channel: Id<ChannelMarker>, line: &str) -> bool {
        self.call(channel, line, &AllowedMentions::default()).await
    }

    pub(crate) async fn call(
        &self,
        channel: Id<ChannelMarker>,
        line: &str,
        mentions: &AllowedMentions,
    ) -> bool {
        let sent = self
            .http
            .create_message(channel)
            .content(&text::cut(line, LIMIT))
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(mentions))
            .await;
        if let Err(error) = &sent {
            tracing::error!(%channel, error = cause(error), "a message is not sent");
        }
        sent.is_ok()
    }
}
