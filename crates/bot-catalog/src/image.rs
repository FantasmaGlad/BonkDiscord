// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

const STALE: &str = "stale";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Download {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Image {
    pub id: String,
    pub name: String,
    pub family: String,
    pub version: String,
    pub arch: String,
    pub channel: String,
    pub homepage: String,
    #[serde(default)]
    pub edition: Option<String>,
    #[serde(default)]
    pub desktop: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub released: Option<String>,
    #[serde(default)]
    pub ram_mb: Option<u64>,
    #[serde(default)]
    pub official_page: Option<String>,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(flatten)]
    pub download: Option<Download>,
    #[serde(default = "boots")]
    pub usb_boot: bool,
    #[serde(default)]
    pub status: Option<String>,
}

fn boots() -> bool {
    true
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

    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.status.as_deref() == Some(STALE)
    }

    #[must_use]
    pub fn is_supported(&self) -> bool {
        matches!(self.channel.as_str(), "stable" | "lts")
    }

    #[must_use]
    pub fn file_name(&self) -> Option<String> {
        let last = |download: &Download| {
            let name = download.url.rsplit('/').next().unwrap_or_default();
            name.replace("%20", " ")
        };
        let known = self.file_name.clone();
        known.or_else(|| self.download.as_ref().map(last))
    }

    #[must_use]
    pub fn page(&self) -> &str {
        self.official_page.as_ref().unwrap_or(&self.homepage)
    }

    pub(crate) fn slot(&self) -> [&str; 5] {
        [
            &self.family,
            &self.arch,
            self.edition.as_deref().unwrap_or_default(),
            self.desktop.as_deref().unwrap_or_default(),
            self.kind.as_deref().unwrap_or_default(),
        ]
    }
}
