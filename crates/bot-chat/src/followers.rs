// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;

use bot_catalog::{Change, Publication};
use bot_store::Follow;
use bot_text::Language;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

use crate::bot::Bot;
use crate::digest;
use crate::refused::{self, CLOSED_MESSAGES, UNKNOWN_MEMBER};
use crate::reply::Reply;

const MAX_STOPS: usize = 4;

type Sent = Result<(), Box<dyn std::error::Error + Send + Sync>>;

fn concerns(follow: &Follow, change: &Change) -> bool {
    let arch = match (&follow.arch, &change.arch) {
        (Some(wanted), Some(found)) => wanted == found,
        _ => true,
    };
    follow.system == change.family && arch
}

fn members(follows: &[Follow]) -> BTreeSet<u64> {
    follows.iter().map(|follow| follow.member).collect()
}

impl Bot {
    pub(crate) async fn notify_followers(&self, publications: &[&Publication]) {
        for member in members(&self.store.follows()) {
            if let Some(id) = Id::new_checked(member) {
                self.catch_up(id, publications).await;
            }
        }
    }

    async fn catch_up(&self, member: Id<UserMarker>, publications: &[&Publication]) {
        let told = self.store.told(member.get());
        let own = self.store.followed_by(member.get());
        for publication in publications.iter().filter(|known| known.sequence > told) {
            let concerned = |change: &&Change| own.iter().any(|follow| concerns(follow, change));
            let changes: Vec<&Change> = publication.changes.iter().filter(concerned).collect();
            if changes.is_empty() {
                continue;
            }
            if !self.is_still_here(member).await {
                return;
            }
            if let Err(error) = self.tell(member, &changes, publication.sequence).await {
                tracing::error!(%error, "a follower is not told");
                return;
            }
            self.store.mark_told(member.get(), publication.sequence);
        }
    }

    pub async fn forget_departed(&self) {
        for member in members(&self.store.follows()) {
            if let Some(id) = Id::new_checked(member) {
                self.is_still_here(id).await;
            }
        }
    }

    async fn is_still_here(&self, member: Id<UserMarker>) -> bool {
        match self.http.guild_member(self.settings.guild, member).await {
            Ok(_) => true,
            Err(error) if refused::code(&error) == Some(UNKNOWN_MEMBER) => {
                self.store.unfollow(member.get(), None);
                false
            }
            Err(error) => {
                tracing::warn!(%error, "a member is not read");
                false
            }
        }
    }

    async fn tell(&self, member: Id<UserMarker>, changes: &[&Change], sequence: u64) -> Sent {
        let page = self.publication_page(sequence);
        let language = self.store.language(member.get());
        let language = Language::of(language.as_deref());
        let mut reply = Reply::public(digest::short(changes, &page, sequence, language));
        let systems: BTreeSet<(&str, &str)> = changes
            .iter()
            .map(|change| (change.name.as_str(), change.family.as_str()))
            .collect();
        for (name, system) in systems.into_iter().take(MAX_STOPS) {
            reply = reply.action(
                &language.fill("follow.stop", &[("system", &name)]),
                format!("unfollow:{system}"),
            );
        }
        reply = reply.action(language.text("follow.stop_all"), "unfollow:".to_owned());
        let channel = self.http.create_private_channel(member).await?;
        let channel = channel.model().await?.id;
        let sent = self
            .http
            .create_message(channel)
            .content(&reply.content())
            .components(&reply.components())
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await;
        match sent {
            Err(error) if refused::code(&error).is_some_and(|c| CLOSED_MESSAGES.contains(&c)) => {
                self.store.unfollow(member.get(), None);
                tracing::info!("a follower closed their messages, and is forgotten");
                Ok(())
            }
            sent => sent.map(|_| ()).map_err(Into::into),
        }
    }
}
