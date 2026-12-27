// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{Duration, Instant};

use bot_catalog::{Catalog, Publication};
use bot_github::Release;
use bot_knowledge::{Codes, Examples, Install, Reference};
use bot_simulation::Simulator;
use bot_store::Store;
use tokio::sync::Notify;
use twilight_http::Client;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;

use crate::health::Checks;
use crate::limiter::Limiter;
use crate::publication::History;
use crate::reply::{LIMIT, Reply};
use crate::settings::Settings;
use crate::text;

pub struct Knowledge {
    pub version: String,
    pub codes: Codes,
    pub reference: Reference,
    pub install: Install,
    pub examples: Examples,
    catalog: RwLock<Arc<Catalog>>,
    history: RwLock<History>,
    release: RwLock<Option<Arc<Release>>>,
}

impl Knowledge {
    #[must_use]
    pub fn new(
        version: String,
        codes: Codes,
        reference: Reference,
        install: Install,
        examples: Examples,
    ) -> Self {
        Self {
            version,
            codes,
            reference,
            install,
            examples,
            catalog: RwLock::default(),
            history: RwLock::default(),
            release: RwLock::default(),
        }
    }

    #[must_use]
    pub fn catalog(&self) -> Arc<Catalog> {
        Arc::clone(&self.catalog.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn set_catalog(&self, catalog: Catalog) {
        *self.catalog.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(catalog);
    }

    #[must_use]
    pub fn history(&self) -> History {
        Arc::clone(&self.history.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn record(&self, publication: Publication) {
        let mut history = self.history.write().unwrap_or_else(PoisonError::into_inner);
        Arc::make_mut(&mut history).push(publication);
    }

    #[must_use]
    pub fn release(&self) -> Option<Arc<Release>> {
        self.release
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set_release(&self, release: Release) {
        *self.release.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(release));
    }
}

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
    pub(crate) http: Client,
    pub(crate) github: bot_github::Client,
    pub(crate) members: Limiter,
    pub(crate) lookups: Limiter,
    pub(crate) forum: tokio::sync::Mutex<()>,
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
            members: Limiter::new(5, Duration::from_secs(6)),
            lookups: Limiter::new(15, Duration::from_secs(150)),
            forum: tokio::sync::Mutex::new(()),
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

    pub async fn register_commands(&self) -> Result<(), twilight_http::Error> {
        let commands = crate::commands(
            self.simulator.machines(),
            &self.knowledge.install,
            &self.settings.repositories,
        );
        self.http
            .interaction(self.settings.application)
            .set_guild_commands(self.settings.guild, &commands)
            .await?;
        Ok(())
    }

    pub(crate) fn refusal(&self, member: u64) -> Option<Reply> {
        let wait = self.members.admit(member, Instant::now()).err()?;
        let seconds = wait.as_secs() + 1;
        Some(Reply::private(format!(
            "Too many commands. Try again in {seconds} s."
        )))
    }

    pub async fn log(&self, line: &str) {
        tracing::info!(line, "bot log");
        self.post(self.settings.channels.bot_log, line).await;
    }

    pub(crate) async fn post(&self, channel: Id<ChannelMarker>, line: &str) {
        let sent = self
            .http
            .create_message(channel)
            .content(&text::cut(line, LIMIT))
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await;
        if let Err(error) = sent {
            tracing::error!(%channel, %error, "a message is not sent");
        }
    }
}
