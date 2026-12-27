// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_github::{Release, Topic};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};

use crate::bot::Bot;
use crate::health::Component;
use crate::moment;
use crate::text;

const NOTES: usize = 1400;
const TECHNICAL: &str = "## Provenance";

pub(crate) fn describe(release: &Release) -> String {
    let title = release.name.as_deref().unwrap_or(&release.tag_name);
    let body = release.body.as_deref().unwrap_or_default();
    let notes = body.split(TECHNICAL).next().unwrap_or_default().trim();
    format!("**{}**\n{}", text::plain(title), text::notes(notes, NOTES))
}

impl Bot {
    pub async fn refresh_release(&self) -> bool {
        let product = self.settings.product.clone();
        match self.github.latest_release(&product).await {
            Ok(release) => {
                let known = self.store.has_announced(&key(&product, ""));
                self.checks
                    .note(Component::GitHub, true, moment::now() / 60);
                let name = key(&product, &release.tag_name);
                if known {
                    self.announce(&name, &release).await;
                } else {
                    self.store.announced(&name);
                }
                self.knowledge.set_release(release);
                true
            }
            Err(error) => {
                self.checks
                    .note(Component::GitHub, false, moment::now() / 60);
                tracing::warn!(%error, "the latest release is not read");
                false
            }
        }
    }

    pub(crate) async fn released(&self, repository: &str, release: Release) {
        if repository == self.settings.product && !release.prerelease {
            if !self.refresh_release().await {
                return;
            }
            let latest = self.knowledge.release();
            if latest.is_none_or(|latest| latest.tag_name == release.tag_name) {
                return;
            }
        }
        let line = format!(
            "**{repository} {}** is released: <{}>",
            text::plain(&release.tag_name),
            release.html_url
        );
        self.feed(&key(repository, &release.tag_name), &line).await;
    }

    async fn feed(&self, key: &str, line: &str) {
        let _turn = self.announcing.lock().await;
        if !self.store.is_announced(key)
            && self.post(self.settings.channels.github_feed, line).await
        {
            self.store.announced(key);
        }
    }

    async fn announce(&self, key: &str, release: &Release) {
        let _turn = self.announcing.lock().await;
        if self.store.is_announced(key) {
            return;
        }
        let role = self.settings.roles.releases;
        let content = format!("{}\n<{}>\n<@&{role}>", describe(release), release.html_url);
        let mentions = AllowedMentions {
            roles: vec![role],
            ..AllowedMentions::default()
        };
        let sent = self
            .http
            .create_message(self.settings.channels.announcements)
            .content(&content)
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&mentions))
            .await;
        match sent {
            Ok(_) => self.store.announced(key),
            Err(error) => {
                tracing::error!(%error, "a release is not announced");
                self.log(&format!("{} is not announced: {error}", release.tag_name))
                    .await;
            }
        }
    }

    pub(crate) async fn merged(&self, topic: &Topic) {
        let line = format!(
            "**{} #{}** is merged: {} <{}>",
            topic.key.repository,
            topic.key.number,
            text::plain(&topic.title),
            topic.url
        );
        let key = format!("{} {} merged", topic.key.repository, topic.key.number);
        self.feed(&key, &line).await;
    }
}

fn key(repository: &str, tag: &str) -> String {
    format!("{repository} v{}", tag.trim_start_matches('v'))
}
