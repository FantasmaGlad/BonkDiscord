// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::sync::Arc;

use bot_catalog::{Change, Filter};
use bot_core::moment;
use bot_text::Language;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

use crate::bot::Bot;
use crate::cause::cause;
use crate::delivery::{AT_ONCE, once};
use crate::digest;
use crate::publication::recent;
use crate::refused::{PrivateFailure, private_failure};
use crate::reply::{Reply, flags};

const MAX_STOPS: usize = 4;

type Sent = Result<(), Box<dyn std::error::Error + Send + Sync>>;

impl Bot {
    pub(crate) fn system_name(&self, id: &str) -> String {
        let catalog = self.knowledge.catalog();
        let family = catalog.family(id);
        family.map_or_else(|| id.to_owned(), |family| family.name.clone())
    }

    pub async fn tell_followers(self: &Arc<Self>, progress: impl Fn()) {
        if recent(&self.knowledge.history(), moment::now()).is_empty() {
            return;
        }
        let follows = self.store.follows();
        let members: BTreeSet<u64> = follows.iter().map(|follow| follow.member).collect();
        let turns = Arc::new(Semaphore::new(AT_ONCE));
        for member in members.into_iter().filter_map(Id::new_checked) {
            let Ok(turn) = Arc::clone(&turns).acquire_owned().await else {
                return;
            };
            let bot = Arc::clone(self);
            self.work.start(async move {
                bot.catch_up(member).await;
                drop(turn);
            });
            progress();
        }
        for _ in 0..AT_ONCE {
            if let Ok(turn) = turns.acquire().await {
                turn.forget();
            }
            progress();
        }
    }

    async fn catch_up(&self, member: Id<UserMarker>) {
        let told = self.store.told(member.get());
        let own = self.store.followed_by(member.get()).into_iter();
        let own: Vec<Filter> = own
            .map(|follow| Filter {
                system: Some(follow.system),
                arch: follow.arch,
            })
            .collect();
        let history = self.knowledge.history();
        let recent = recent(&history, moment::now()).into_iter();
        for publication in recent.filter(|known| known.sequence > told) {
            let concerned = |change: &&Change| own.iter().any(|filter| filter.concerns(change));
            let changes: Vec<&Change> = publication.changes.iter().filter(concerned).collect();
            if changes.is_empty() {
                continue;
            }
            if let Err(error) = self.tell(member, &changes, publication.sequence).await
                && !self.gets_past(member, error.as_ref())
            {
                return;
            }
            self.store.mark_told(member.get(), publication.sequence);
        }
    }

    fn gets_past(&self, member: Id<UserMarker>, error: &(dyn std::error::Error + 'static)) -> bool {
        let failure = error.downcast_ref().map(private_failure);
        match failure.unwrap_or(PrivateFailure::Passing) {
            PrivateFailure::Unreachable => {
                self.store.unfollow(member.get(), None);
                tracing::info!(
                    error = cause(error),
                    "a follower cannot be reached, and is forgotten"
                );
                false
            }
            PrivateFailure::Unacceptable => {
                tracing::error!(
                    error = cause(error),
                    "a message to a follower is refused for good"
                );
                true
            }
            PrivateFailure::Passing => {
                tracing::warn!(error = cause(error), "a follower is not told");
                false
            }
        }
    }

    async fn tell(&self, member: Id<UserMarker>, changes: &[&Change], sequence: u64) -> Sent {
        let channel = self.http.create_private_channel(member).await?;
        let channel = channel.model().await?.id;
        let once = once(&format!("follow {sequence}"), member.get());
        let body = self.private_message(member, changes, sequence);
        Ok(self.post_once(channel, body, &[], once).await?)
    }

    fn private_message(&self, member: Id<UserMarker>, changes: &[&Change], sequence: u64) -> Value {
        let page = self.settings.publication_page(sequence);
        let language = self.store.language(member.get());
        let language = Language::of(language.as_deref());
        let mut reply = Reply::public(digest::short(changes, &page, sequence, language));
        let systems: BTreeSet<&str> = changes.iter().map(|c| c.family.as_str()).collect();
        for system in systems.into_iter().take(MAX_STOPS) {
            let name = self.system_name(system);
            reply = reply.action(
                &language.fill("follow.stop", &[("system", &name)]),
                format!("unfollow:{system}"),
            );
        }
        reply = reply.action(language.text("follow.stop_all"), "unfollow:".to_owned());
        json!({"content": reply.content(), "components": reply.components(),
            "flags": flags(reply.private), "allowed_mentions": {"parse": []}})
    }
}
