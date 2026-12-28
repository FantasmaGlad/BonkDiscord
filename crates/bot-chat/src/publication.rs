// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::{Catalog, Change, History, Publication, changes};
use bot_knowledge::ReadError;
use bot_store::Recorded;

use crate::bot::Bot;

const RECENT: u64 = 24 * 3600;

pub(crate) fn is_recent(at: u64, now: u64) -> bool {
    at + RECENT >= now
}

pub(crate) fn recent(history: &History, now: u64) -> Vec<&Publication> {
    let all = history.iter();
    all.filter(|known| is_recent(known.sequence, now)).collect()
}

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
        let found = if old.is_loaded() {
            changes(&old, &new)
        } else {
            Vec::new()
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

    pub(crate) fn publication_page(&self, sequence: u64) -> String {
        format!("{}/catalog/{sequence}", self.settings.site)
    }
}
