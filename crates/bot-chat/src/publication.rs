// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::{Catalog, Change, Publication, changes};
use bot_knowledge::ReadError;
use bot_store::Recorded;
use bot_text::Language;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::attachment::Attachment;

use crate::bot::Bot;
use crate::digest;
use bot_core::moment;

const RECENT: u64 = 24 * 3600;

impl Bot {
    pub fn restore_catalog(&self) {
        for recorded in self.store.publications() {
            match serde_json::from_str::<Vec<Change>>(&recorded.changes) {
                Ok(changes) => self.knowledge.record(Publication {
                    sequence: recorded.sequence,
                    changes,
                }),
                Err(error) => tracing::error!(%error, "a publication is not readable"),
            }
        }
        match self.store.take_snapshot().map(|text| Catalog::parse(&text)) {
            Some(Ok(catalog)) => self.knowledge.set_catalog(catalog),
            Some(Err(error)) => tracing::error!(%error, "the kept catalog is not readable"),
            None => {}
        }
    }

    pub fn take_catalog(&self, text: String) -> Result<bool, ReadError> {
        let new = Catalog::parse(&text)?;
        let old = self.knowledge.catalog();
        if new.sequence() <= old.sequence() {
            return Ok(false);
        }
        let found = if old.sequence() == 0 {
            Vec::new()
        } else {
            changes(&old, &new)
        };
        let sequence = new.sequence();
        tracing::info!(
            sequence,
            images = new.images().len(),
            changes = found.len(),
            "catalog"
        );
        let recorded = if found.is_empty() {
            None
        } else {
            Some(Recorded {
                sequence,
                hour: sequence / 3600,
                changes: serde_json::to_string(&found).map_err(ReadError::new)?,
            })
        };
        self.store.save_catalog(text, recorded);
        self.knowledge.set_catalog(new);
        if !found.is_empty() {
            self.knowledge.record(Publication {
                sequence,
                changes: found,
            });
        }
        Ok(true)
    }

    pub async fn announce_catalog(&self) {
        let oldest = moment::now().saturating_sub(RECENT);
        let history = self.knowledge.history();
        let recent = history.iter().filter(|known| known.sequence >= oldest);
        let recent: Vec<&Publication> = recent.collect();
        for publication in &recent {
            let key = format!("catalog {}", publication.sequence);
            if !self.store.is_announced(&key) && self.announce_publication(publication).await {
                self.store.announced(&key);
            }
        }
        self.notify_followers(&recent).await;
    }

    pub(crate) fn publication_page(&self, sequence: u64) -> String {
        format!("{}/catalog/{sequence}", self.settings.site)
    }

    async fn announce_publication(&self, publication: &Publication) -> bool {
        let Some(channel) = self.settings.channels.catalog else {
            return true;
        };
        let changes: Vec<&Change> = publication.changes.iter().collect();
        let page = self.publication_page(publication.sequence);
        let mut content = digest::short(&changes, &page, publication.sequence, Language::English);
        let news = changes.iter().any(|change| !change.kind.is_about_a_link());
        let role = self.settings.roles.catalog.filter(|_| news);
        if let Some(role) = role {
            content.push_str(&format!("\n<@&{role}>"));
        }
        let mentions = AllowedMentions {
            roles: role.into_iter().collect(),
            ..AllowedMentions::default()
        };
        let files: Vec<Attachment> = digest::hashes(&changes)
            .map(|list| Attachment::from_bytes("SHA256SUMS.txt".to_owned(), list.into_bytes(), 1))
            .into_iter()
            .collect();
        let sent = self
            .http
            .create_message(channel)
            .content(&content)
            .attachments(&files)
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&mentions))
            .await;
        if let Err(error) = &sent {
            tracing::error!(%error, "a publication is not announced");
        }
        sent.is_ok()
    }
}
