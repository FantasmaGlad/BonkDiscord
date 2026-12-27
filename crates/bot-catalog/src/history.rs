// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::ops::Deref;

use crate::change::{Change, Publication};

#[derive(Debug, Clone, Default)]
pub struct History {
    publications: Vec<Publication>,
    replaced: HashMap<String, (usize, usize)>,
}

impl History {
    pub fn push(&mut self, publication: Publication) {
        let at = self.publications.len();
        for (index, change) in publication.changes.iter().enumerate() {
            for hash in change.was_sha256.iter().chain(&change.former) {
                self.replaced.insert(hash.clone(), (at, index));
            }
        }
        self.publications.push(publication);
    }

    pub(crate) fn replaced(&self, sha256: &str) -> Option<(&Publication, &Change)> {
        let (at, index) = *self.replaced.get(sha256)?;
        let publication = self.publications.get(at)?;
        Some((publication, publication.changes.get(index)?))
    }
}

impl FromIterator<Publication> for History {
    fn from_iter<T: IntoIterator<Item = Publication>>(publications: T) -> Self {
        let mut history = Self::default();
        for publication in publications {
            history.push(publication);
        }
        history
    }
}

impl Deref for History {
    type Target = [Publication];

    fn deref(&self) -> &Self::Target {
        &self.publications
    }
}
