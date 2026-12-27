// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{BTreeMap, BTreeSet};

use bot_catalog::{Change, Publication};
use bot_store::Follow;
use twilight_http::error::ErrorType;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

use crate::bot::Bot;
use crate::digest;
use crate::reply::Reply;

const MAX_STOPS: usize = 4;

fn concerns(follow: &Follow, change: &Change) -> bool {
    let arch = match (&follow.arch, &change.arch) {
        (Some(wanted), Some(found)) => wanted == found,
        _ => true,
    };
    follow.system == change.family && arch
}

fn is_answered_with(error: &twilight_http::Error, code: u16) -> bool {
    matches!(error.kind(), ErrorType::Response { status, .. } if status.get() == code)
}

impl Bot {
    pub(crate) async fn notify_followers(&self, publication: &Publication) {
        let mut wanted: BTreeMap<u64, Vec<&Change>> = BTreeMap::new();
        let follows = self.store.follows();
        for change in &publication.changes {
            let concerned = follows.iter().filter(|follow| concerns(follow, change));
            let members: BTreeSet<u64> = concerned.map(|follow| follow.member).collect();
            for member in members {
                wanted.entry(member).or_default().push(change);
            }
        }
        for (member, changes) in wanted {
            if let Some(id) = Id::new_checked(member)
                && self.is_still_here(id).await
            {
                self.tell(id, &changes, publication.sequence).await;
            }
        }
    }

    pub async fn forget_departed(&self) {
        let members: BTreeSet<u64> = self.store.follows().iter().map(|f| f.member).collect();
        for member in members.into_iter().filter_map(Id::new_checked) {
            self.is_still_here(member).await;
        }
    }

    async fn is_still_here(&self, member: Id<UserMarker>) -> bool {
        match self.http.guild_member(self.settings.guild, member).await {
            Ok(_) => true,
            Err(error) if is_answered_with(&error, 404) => {
                self.store.unfollow(member.get(), None);
                false
            }
            Err(error) => {
                tracing::warn!(%error, "a member is not read");
                false
            }
        }
    }

    async fn tell(&self, member: Id<UserMarker>, changes: &[&Change], sequence: u64) {
        let page = self.publication_page(sequence);
        let mut reply = Reply::public(digest::short(changes, &page, sequence));
        let systems: BTreeSet<(&str, &str)> = changes
            .iter()
            .map(|change| (change.name.as_str(), change.family.as_str()))
            .collect();
        for (name, system) in systems.into_iter().take(MAX_STOPS) {
            reply = reply.action(&format!("Stop {name}"), format!("unfollow:{system}"));
        }
        reply = reply.action("Stop all", "unfollow:".to_owned());
        if let Err(error) = self.send_privately(member, &reply).await {
            if is_answered_with(&error, 403) {
                self.store.unfollow(member.get(), None);
                tracing::info!("a follower closed their messages, and is forgotten");
            } else {
                tracing::error!(%error, "a follower is not told");
            }
        }
    }

    async fn send_privately(
        &self,
        member: Id<UserMarker>,
        reply: &Reply,
    ) -> Result<(), twilight_http::Error> {
        let channel = self.http.create_private_channel(member).await?;
        let channel = channel.model().await.map_err(|error| {
            tracing::error!(%error, "a private channel is not readable");
        });
        let Ok(channel) = channel else {
            return Ok(());
        };
        self.http
            .create_message(channel.id)
            .content(&reply.content())
            .components(&reply.components())
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await
            .map(|_| ())
    }
}
