// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::sync::PoisonError;

use bot_core::moment::{self, hour_now};
use bot_store::Subscription;
use bot_text::Language;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

use crate::bot::Bot;
use crate::delivery::Topic;

impl Bot {
    #[must_use]
    pub fn servers(&self) -> usize {
        let present = self.present.lock();
        present.unwrap_or_else(PoisonError::into_inner).len()
    }

    pub(crate) fn is_blocked(&self, server: Option<Id<GuildMarker>>) -> bool {
        server.is_some_and(|server| self.settings.blocked.contains(&server))
    }

    pub async fn meet(&self, servers: &[Id<GuildMarker>]) {
        let met: BTreeSet<u64> = servers.iter().map(|id| id.get()).collect();
        for server in self.store.known_servers() {
            let left = (!met.contains(&server)).then(hour_now);
            self.store.note_presence(server, left);
        }
        *self.present.lock().unwrap_or_else(PoisonError::into_inner) = met;
        for server in servers {
            self.leave_blocked(*server).await;
        }
    }

    pub async fn enter(&self, server: Id<GuildMarker>) {
        self.note(server, true);
        self.store.note_presence(server.get(), None);
        self.leave_blocked(server).await;
    }

    pub fn leave(&self, server: Id<GuildMarker>) {
        self.note(server, false);
        self.store.note_presence(server.get(), Some(hour_now()));
    }

    fn note(&self, server: Id<GuildMarker>, here: bool) {
        let mut present = self.present.lock().unwrap_or_else(PoisonError::into_inner);
        if here {
            present.insert(server.get());
        } else {
            present.remove(&server.get());
        }
    }

    async fn leave_blocked(&self, server: Id<GuildMarker>) {
        if self.is_blocked(Some(server))
            && let Err(error) = self.http.leave_guild(server).await
        {
            tracing::error!(%error, "a blocked server is not left");
        }
    }

    pub fn settle_home(&self) {
        let home = self.settings.guild.get();
        if self.store.server_language(home).is_some() {
            return;
        }
        self.store.set_server_language(home, Language::ENGLISH.id());
        let (channels, roles) = (&self.settings.channels, &self.settings.roles);
        let known = [
            (
                Topic::Release,
                Some(channels.announcements),
                Some(roles.releases),
            ),
            (Topic::Catalog, channels.catalog, roles.catalog),
        ];
        for (topic, channel, role) in known {
            if let Some(channel) = channel {
                self.store.save_subscription(Subscription {
                    server: home,
                    topic: topic.id().to_owned(),
                    channel: channel.get(),
                    role: role.map(Id::get),
                    since: moment::now(),
                    ..Subscription::default()
                });
            }
        }
    }
}
