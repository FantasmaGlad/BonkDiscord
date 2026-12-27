// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use bot_simulation::{Script, SimulatorError};
use bot_store::Incident;

use crate::bot::Bot;

const TOLERATED_MINUTES: u64 = 2;
const UNSEEN_MINUTES: u64 = 3;
const SERVICE: &str = "service";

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
    since: u64,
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

impl Bot {
    pub fn resume_health(&self, minute: u64) {
        let last = self.store.health().last_beat();
        if let Some(last) = last.filter(|last| minute.saturating_sub(*last) > UNSEEN_MINUTES) {
            self.store.note_incident(Incident {
                component: SERVICE.to_owned(),
                started: last,
                ended: Some(minute),
            });
        }
    }

    pub fn beat(&self, minute: u64) {
        self.checks
            .note(Component::Discord, self.is_connected(), minute);
        let stored = self.store.is_writing() && !self.store.is_failing();
        self.checks.note(Component::Storage, stored, minute);
        let health = self.store.health();
        for (component, check) in self.checks.read() {
            let open = health.open(component.id());
            let lasted = minute.saturating_sub(check.since);
            let (started, ended) = match (check.works, open) {
                (true, Some(incident)) => (incident.started, Some(check.since)),
                (false, None) if lasted >= TOLERATED_MINUTES => (check.since, None),
                _ => continue,
            };
            self.store.note_incident(Incident {
                component: component.id().to_owned(),
                started,
                ended,
            });
        }
        self.store.beat(minute, self.is_connected());
    }

    pub async fn check_simulation(&self, minute: u64) {
        let machine = self.settings.default_machine.as_str();
        let works = match Script::parse("list --all") {
            Ok(script) => match self.simulator.probe(machine, &script).await {
                Ok(outcome) => outcome.works(),
                Err(SimulatorError::Busy) => return,
                Err(error) => {
                    tracing::error!(%error, "the simulation does not work");
                    false
                }
            },
            Err(refusal) => {
                tracing::error!(%refusal, "the simulation is not checked");
                false
            }
        };
        self.checks.note(Component::Simulation, works, minute);
    }
}
