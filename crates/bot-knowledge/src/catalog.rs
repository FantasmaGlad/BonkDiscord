// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::cmp::Reverse;

use serde::Deserialize;

use crate::program::{Bonk, ReadError};

#[derive(Debug, Clone, Deserialize)]
pub struct Download {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Image {
    pub id: String,
    pub name: String,
    pub family: String,
    pub version: String,
    pub arch: String,
    #[serde(default)]
    pub edition: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub released: Option<String>,
    pub homepage: String,
    #[serde(default)]
    pub official_page: Option<String>,
    #[serde(flatten)]
    pub download: Option<Download>,
    pub usb_boot: bool,
}

impl Image {
    #[must_use]
    pub fn title(&self) -> String {
        let parts = [
            Some(self.name.as_str()),
            Some(&self.version),
            self.edition.as_deref(),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Catalog {
    images: Vec<Image>,
}

impl Catalog {
    pub async fn read(bonk: &Bonk) -> Result<Self, ReadError> {
        Self::parse(
            &bonk
                .output(&["catalog", "list", "--json", "--quiet"])
                .await?,
        )
    }

    pub fn parse(text: &str) -> Result<Self, ReadError> {
        serde_json::from_str(text).map_err(ReadError::new)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.images.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Image> {
        self.images.iter().find(|image| image.id == id)
    }

    #[must_use]
    pub fn search(&self, typed: &str, limit: usize) -> Vec<&Image> {
        let typed = typed.to_lowercase();
        let words: Vec<&str> = typed.split_whitespace().collect();
        let mut found: Vec<(u8, &Image)> = self
            .images
            .iter()
            .filter_map(|image| rank(image, &words).map(|rank| (rank, image)))
            .collect();
        found.sort_by_key(|(rank, _)| Reverse(*rank));
        found
            .into_iter()
            .take(limit)
            .map(|(_, image)| image)
            .collect()
    }
}

fn rank(image: &Image, words: &[&str]) -> Option<u8> {
    let name = image.name.to_lowercase();
    let text = format!("{name} {} {} {}", image.id, image.version, image.arch);
    if !words.iter().all(|word| text.contains(word)) {
        return None;
    }
    let first = words.first().copied().unwrap_or_default();
    let exact = u8::from(name == first || image.family == first) * 4;
    let starts = u8::from(name.starts_with(first)) * 2;
    let common = u8::from(image.arch == "x86_64");
    Some(exact + starts + common)
}
