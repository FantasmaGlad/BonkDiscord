// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use bot_simulation::Script;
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
}

impl Component {
    pub const ALL: [Self; 4] = [Self::Discord, Self::Simulation, Self::Catalog, Self::GitHub];

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Simulation => "simulation",
            Self::Catalog => "catalog",
            Self::GitHub => "github",
        }
    }

    #[must_use]
    pub fn title(id: &str) -> &'static str {
        match id {
            "discord" => "Discord",
            "simulation" => "Simulation",
            "catalog" => "Catalog",
            "github" => "GitHub",
            _ => "Service",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    pub works: bool,
    pub minute: u64,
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
        let check = Check {
            works,
            minute,
            since,
        };
        checks.insert(component, check);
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
        let machine = Some(self.settings.default_machine.as_str());
        let works = match Script::parse("list --all") {
            Ok(script) => match self.simulator.probe(machine, &script).await {
                Ok(outcome) => outcome.steps.iter().all(|(_, step)| step.code == Some(0)),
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
