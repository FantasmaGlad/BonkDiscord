// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::{Catalog, Change, Publication, changes};
use bot_knowledge::ReadError;
use bot_store::Recorded;

use crate::bot::Bot;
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
        self.plan();
        let oldest = moment::now().saturating_sub(RECENT);
        let history = self.knowledge.history();
        let recent = history.iter().filter(|known| known.sequence >= oldest);
        let recent: Vec<&Publication> = recent.collect();
        self.notify_followers(&recent).await;
    }

    pub(crate) fn publication_page(&self, sequence: u64) -> String {
        format!("{}/catalog/{sequence}", self.settings.site)
    }
}
