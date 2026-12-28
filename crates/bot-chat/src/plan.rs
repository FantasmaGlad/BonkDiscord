// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::Filter;
use bot_core::moment;

use crate::bot::Bot;
use crate::delivery::{Topic, concerned};
use crate::publication::{is_recent, recent};

const WEEK: u64 = 7 * 24 * 3600;
const LASTING_MINUTES: u64 = 10;

impl Bot {
    pub fn plan(&self) {
        let now = moment::now();
        let new = self.plan_catalog(now) + self.plan_release(now) + self.plan_incidents(now);
        if new > 0 {
            tracing::info!(new, "announcements are planned");
            self.mail.notify_one();
        }
    }

    fn plan_catalog(&self, now: u64) -> usize {
        let history = self.knowledge.history();
        let recent = recent(&history, now);
        let mut new = 0;
        for listener in self.store.listeners(Topic::Catalog.id()) {
            let filters = Filter::decode(&listener.filter);
            for publication in recent
                .iter()
                .filter(|known| known.sequence > listener.since)
            {
                if !concerned(publication, &filters).is_empty() {
                    let event = format!("catalog {}", publication.sequence);
                    new += usize::from(self.store.enqueue(&event, listener.id, now));
                }
            }
        }
        new
    }

    fn plan_release(&self, now: u64) -> usize {
        let Some(release) = self.knowledge.release() else {
            return 0;
        };
        let published = release.published();
        if published + WEEK < now {
            return 0;
        }
        let event = format!("release {}", release.tag_name);
        let listeners = self.store.listeners(Topic::Release.id());
        let listeners = listeners.iter().filter(|known| published > known.since);
        listeners
            .filter(|known| self.store.enqueue(&event, known.id, now))
            .count()
    }

    fn plan_incidents(&self, now: u64) -> usize {
        let minute = now / 60;
        let health = self.store.health();
        let mut events = Vec::new();
        for incident in health.incidents() {
            let end = incident.ended.unwrap_or(minute);
            let lasting = end.saturating_sub(incident.started) >= LASTING_MINUTES;
            let news = incident.ended.unwrap_or(incident.started);
            if lasting && is_recent(news * 60, now) {
                let state = if incident.ended.is_some() {
                    "closed"
                } else {
                    "open"
                };
                let name = format!(
                    "incident {} {} {state}",
                    incident.component, incident.started
                );
                events.push((name, end * 60));
            }
        }
        let mut new = 0;
        for listener in self.store.listeners(Topic::Incident.id()) {
            for (event, _) in events.iter().filter(|(_, at)| *at > listener.since) {
                new += usize::from(self.store.enqueue(event, listener.id, now));
            }
        }
        new
    }
}
