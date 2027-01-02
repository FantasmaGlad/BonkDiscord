// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::{Arc, PoisonError, RwLock};

use bot_catalog::{Catalog, History, Publication};
use bot_github::Release;
use bot_knowledge::{Codes, Examples, Guides, Reference, Setup};

pub struct Knowledge {
    pub version: String,
    pub codes: Codes,
    pub reference: Reference,
    pub setup: Setup,
    pub examples: Examples,
    pub guides: Guides,
    catalog: RwLock<Arc<Catalog>>,
    history: RwLock<Arc<History>>,
    release: RwLock<Option<Arc<Release>>>,
}

impl Knowledge {
    #[must_use]
    pub fn new(
        version: String,
        codes: Codes,
        reference: Reference,
        setup: Setup,
        examples: Examples,
        guides: Guides,
    ) -> Self {
        Self {
            version,
            codes,
            reference,
            setup,
            examples,
            guides,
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
    pub fn history(&self) -> Arc<History> {
        Arc::clone(&self.history.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn record(&self, publication: Publication) {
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

    pub fn set_release(&self, release: Release) {
        *self.release.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(release));
    }
}
