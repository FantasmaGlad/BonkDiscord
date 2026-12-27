// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

use crate::program::ReadError;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub command: String,
    pub machine: String,
    pub run: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Examples {
    examples: Vec<Example>,
}

impl Examples {
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        toml::from_str(text).map_err(ReadError::new)
    }

    #[must_use]
    pub fn all(&self) -> &[Example] {
        &self.examples
    }

    #[must_use]
    pub fn of(&self, command: &str) -> Option<&Example> {
        self.examples.iter().find(|known| known.command == command)
    }
}
