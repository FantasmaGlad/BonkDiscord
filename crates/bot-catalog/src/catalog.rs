// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;

use bot_knowledge::ReadError;
use serde::Deserialize;

use crate::image::Image;

#[derive(Debug, Clone, Deserialize)]
pub struct Family {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub uses: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Term {
    pub(crate) id: String,
    #[serde(flatten)]
    pub(crate) names: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Default, Deserialize)]
struct Taxonomy {
    #[serde(default)]
    uses: Vec<Term>,
}

#[derive(Debug, Default, Deserialize)]
struct Content {
    sequence: u64,
    #[serde(default)]
    expires_unix: u64,
    families: Vec<Family>,
    images: Vec<Image>,
    #[serde(default)]
    taxonomy: Taxonomy,
}

#[derive(Debug, Default)]
pub struct Catalog {
    content: Content,
    hashes: HashMap<String, usize>,
    files: HashMap<String, usize>,
}

fn squeezed(text: &str) -> String {
    let kept = text.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        let content: Content = serde_json::from_str(text).map_err(ReadError::new)?;
        let images = || content.images.iter().enumerate();
        let hashes = images()
            .filter_map(|(at, image)| Some((image.download.as_ref()?.sha256.clone(), at)))
            .collect();
        let files = images()
            .rev()
            .filter_map(|(at, image)| Some((image.file_name()?, at)))
            .collect();
        Ok(Self {
            content,
            hashes,
            files,
        })
    }

    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.sequence() > 0
    }

    #[must_use]
    pub fn sequence(&self) -> u64 {
        self.content.sequence
    }

    #[must_use]
    pub fn expires(&self) -> u64 {
        self.content.expires_unix
    }

    #[must_use]
    pub fn is_expired(&self, now: u64) -> bool {
        self.expires() <= now
    }

    #[must_use]
    pub fn images(&self) -> &[Image] {
        &self.content.images
    }

    #[must_use]
    pub fn families(&self) -> &[Family] {
        &self.content.families
    }

    pub(crate) fn uses(&self) -> &[Term] {
        &self.content.taxonomy.uses
    }

    #[must_use]
    pub fn stale(&self) -> usize {
        self.images()
            .iter()
            .filter(|image| image.is_stale())
            .count()
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Image> {
        self.images().iter().find(|image| image.id == id)
    }

    #[must_use]
    pub fn has(&self, family: &str, arch: &str) -> bool {
        let mut images = self.images().iter();
        images.any(|image| image.family == family && image.arch == arch)
    }

    #[must_use]
    pub fn family(&self, typed: &str) -> Option<&Family> {
        let known = || self.families().iter();
        let exact = known().find(|family| family.id == typed);
        let typed = squeezed(typed);
        let same = |text: &str| squeezed(text) == typed;
        exact.or_else(|| known().find(|family| same(&family.id) || same(&family.name)))
    }

    #[must_use]
    pub fn by_hash(&self, sha256: &str) -> Option<&Image> {
        let at = self.hashes.get(&sha256.to_ascii_lowercase())?;
        self.images().get(*at)
    }

    #[must_use]
    pub fn by_file_name(&self, name: &str) -> Option<&Image> {
        self.images().get(*self.files.get(name)?)
    }
}
