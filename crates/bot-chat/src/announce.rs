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
    format!("**{title}**\n{}", text::cut(notes, NOTES))
}

impl Bot {
    pub async fn refresh_release(&self) -> bool {
        let product = self.settings.product.clone();
        match self.github.latest_release(&product).await {
            Ok(release) => {
                let first = !self.store.has_announced();
                self.checks
                    .note(Component::GitHub, true, moment::now() / 60);
                self.knowledge.set_release(release.clone());
                if first {
                    let _ = self.store.announce_once(&key(&product, &release));
                } else {
                    self.announce(&product, &release).await;
                }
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
            self.knowledge.set_release(release.clone());
            self.announce(repository, &release).await;
        } else if self.store.announce_once(&key(repository, &release)) {
            let line = format!(
                "**{repository} {}** is released: <{}>",
                release.tag_name, release.html_url
            );
            self.post(self.settings.channels.github_feed, &line).await;
        }
    }

    async fn announce(&self, repository: &str, release: &Release) {
        if !self.store.announce_once(&key(repository, release)) {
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
        if let Err(error) = sent {
            tracing::error!(%error, "a release is not announced");
            self.log(&format!("{} is not announced: {error}", release.tag_name))
                .await;
        }
    }

    pub(crate) async fn merged(&self, topic: &Topic) {
        let line = format!(
            "**{} {}** is merged: {} <{}>",
            topic.key.repository, topic.key.number, topic.title, topic.url
        );
        self.post(self.settings.channels.github_feed, &line).await;
    }
}

fn key(repository: &str, release: &Release) -> String {
    format!("{repository} {}", release.tag_name)
}
