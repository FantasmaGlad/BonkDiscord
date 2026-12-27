// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Component {
    Discord,
    Simulation,
    Catalog,
    GitHub,
    Storage,
}

impl Component {
    pub const ALL: [Self; 5] = [
        Self::Discord,
        Self::Simulation,
        Self::Catalog,
        Self::GitHub,
        Self::Storage,
    ];

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Simulation => "simulation",
            Self::Catalog => "catalog",
            Self::GitHub => "github",
            Self::Storage => "storage",
        }
    }

    #[must_use]
    pub fn title(id: &str) -> &'static str {
        match id {
            "discord" => "Discord",
            "simulation" => "Simulation",
            "catalog" => "Catalog",
            "github" => "GitHub",
            "storage" => "Storage",
            _ => "Service",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    pub works: bool,
    pub since: u64,
}

#[derive(Default)]
pub struct Checks(Mutex<BTreeMap<Component, Check>>);

impl Checks {
    pub fn note(&self, component: Component, works: bool, minute: u64) {
        let mut checks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let since = checks
            .get(&component)
            .filter(|known| known.works == works)
            .map_or(minute, |known| known.since);
        checks.insert(component, Check { works, since });
    }

    #[must_use]
    pub fn read(&self) -> BTreeMap<Component, Check> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
