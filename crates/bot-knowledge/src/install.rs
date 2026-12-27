// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

use crate::program::ReadError;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Install {
    pub page: String,
    pub guides: Vec<InstallGuide>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallGuide {
    pub id: String,
    pub title: String,
    pub shell: String,
    pub command: String,
    pub note: String,
}

impl Install {
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        toml::from_str(text).map_err(ReadError::new)
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&InstallGuide> {
        self.guides.iter().find(|guide| guide.id == id)
    }
}
