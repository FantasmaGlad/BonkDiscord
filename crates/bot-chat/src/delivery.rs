// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use bot_catalog::{Change, Filter, Publication};
use bot_core::moment;
use bot_github::Release;
use bot_store::{Due, Subscription};
use bot_text::Language;
use serde_json::json;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use twilight_model::http::attachment::Attachment;
use twilight_model::id::Id;

use crate::announce;
use crate::bot::Bot;
use crate::digest;
use crate::refused::{Failure, failure};
use crate::text;

const DAY: u64 = 24 * 3600;
const WEEK: u64 = 7 * DAY;
const LASTING_MINUTES: u64 = 10;
const BATCH: usize = 200;
const AT_ONCE: usize = 10;
const MAX_TRIES: u64 = 26;
const MAX_REFUSALS: u64 = 3;
const LONGEST_WAIT: u64 = 3600;
const FILE: &str = "SHA256SUMS.txt";
const LIMIT: usize = 1990;
const EXAMPLES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Topic {
    Catalog,
    Release,
    Incident,
}

impl Topic {
    pub(crate) const ALL: [Self; 3] = [Self::Catalog, Self::Release, Self::Incident];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Release => "release",
            Self::Incident => "incident",
        }
    }

    pub(crate) fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|topic| topic.id() == id)
    }
}

pub(crate) struct Message {
    pub(crate) text: String,
    file: Option<String>,
    notifies: bool,
}

fn concerned<'a>(publication: &'a Publication, filters: &[Filter]) -> Vec<&'a Change> {
    let all = publication.changes.iter();
    let wanted =
        |change: &&Change| filters.is_empty() || filters.iter().any(|f| f.concerns(change));
    all.filter(wanted).collect()
}

impl Bot {
    pub(crate) fn language_of(&self, server: u64) -> Language {
        let known = self.store.server_language(server);
        known
            .as_deref()
            .and_then(Language::named)
            .unwrap_or_default()
    }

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
        let recent = history.iter().filter(|known| known.sequence + DAY >= now);
        let recent: Vec<&Publication> = recent.collect();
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
            if lasting && end * 60 + DAY >= now {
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

    fn compose(
        &self,
        event: &str,
        subscription: &Subscription,
        language: Language,
    ) -> Option<Message> {
        let (topic, about) = event.split_once(' ')?;
        match Topic::named(topic)? {
            Topic::Catalog => self.compose_publication(about.parse().ok()?, subscription, language),
            Topic::Release => {
                let release = self.knowledge.release();
                let release = release.filter(|release| release.tag_name == about)?;
                Some(Message {
                    text: release_text(&release),
                    file: None,
                    notifies: true,
                })
            }
            Topic::Incident => self.compose_incident(about, language),
        }
    }

    fn compose_publication(
        &self,
        sequence: u64,
        subscription: &Subscription,
        language: Language,
    ) -> Option<Message> {
        let history = self.knowledge.history();
        let publication = history.iter().find(|known| known.sequence == sequence)?;
        let changes = concerned(publication, &Filter::decode(&subscription.filter));
        let page = self.publication_page(sequence);
        Some(Message {
            text: digest::short(&changes, &page, sequence, language),
            file: digest::hashes(&changes),
            notifies: changes.iter().any(|change| !change.kind.is_about_a_link()),
        })
    }

    fn compose_incident(&self, about: &str, language: Language) -> Option<Message> {
        let mut parts = about.split(' ');
        let (component, started, state) = (parts.next()?, parts.next()?, parts.next()?);
        let started: u64 = started.parse().ok()?;
        let health = self.store.health();
        let mut known = health.incidents().iter();
        let incident = known.find(|i| i.component == component && i.started == started)?;
        let part = language.text(&format!("incident.{component}"));
        let start = moment::stamp(started * 60);
        let text = match (state, incident.ended) {
            ("open", None) => {
                let page = format!("{}/incidents", self.settings.site);
                let values: [(&str, &dyn std::fmt::Display); 3] =
                    [("part", &part), ("start", &start), ("page", &page)];
                language.fill("incident.open", &values)
            }
            ("closed", Some(ended)) => {
                let end = moment::stamp(ended * 60);
                let values: [(&str, &dyn std::fmt::Display); 3] =
                    [("part", &part), ("start", &start), ("end", &end)];
                language.fill("incident.closed", &values)
            }
            _ => return None,
        };
        Some(Message {
            text,
            file: None,
            notifies: state == "open",
        })
    }

    pub async fn deliver(self: &Arc<Self>, now: u64) -> usize {
        let due = self.store.due(now, BATCH);
        let count = due.len();
        let turns = Arc::new(Semaphore::new(AT_ONCE));
        let mut tasks = JoinSet::new();
        for due in due {
            let (bot, turns) = (Arc::clone(self), Arc::clone(&turns));
            tasks.spawn(async move {
                if let Ok(_turn) = turns.acquire_owned().await {
                    bot.deliver_one(&due, now).await;
                }
            });
        }
        while let Some(done) = tasks.join_next().await {
            if let Err(error) = done {
                tracing::error!(%error, "a delivery failed");
            }
        }
        count
    }

    async fn deliver_one(&self, due: &Due, now: u64) {
        let (event, own) = (due.event.as_str(), &due.subscription);
        let language = self.language_of(own.server);
        let Some(message) = self.compose(event, own, language) else {
            self.store.settle(event, own.id, now);
            return;
        };
        let role = own.role.filter(|_| message.notifies);
        match self
            .send(own.channel, &message, role, once(event, own.id))
            .await
        {
            Ok(()) => {
                self.store.settle(event, own.id, now);
                if own.refused > 0 {
                    self.save_state(own, 0, None);
                }
            }
            Err(error) => self.fail(due, &error, now),
        }
    }

    fn fail(&self, due: &Due, error: &twilight_http::Error, now: u64) {
        let (event, own) = (due.event.as_str(), &due.subscription);
        tracing::warn!(%error, event, subscription = own.id, "an announcement is not sent");
        match failure(error) {
            Failure::Gone => self.save_state(own, own.refused + 1, Some("channel")),
            Failure::Refused if own.refused + 1 >= MAX_REFUSALS => {
                self.save_state(own, own.refused + 1, Some("access"));
            }
            Failure::Refused => {
                self.save_state(own, own.refused + 1, None);
                self.store
                    .postpone(event, own.id, now + 600 * (own.refused + 1));
            }
            Failure::Passing if due.tries >= MAX_TRIES => self.store.settle(event, own.id, now),
            Failure::Passing => {
                let wait = (30_u64 << due.tries.min(7)).min(LONGEST_WAIT);
                self.store.postpone(event, own.id, now + wait);
            }
        }
    }

    fn save_state(&self, own: &Subscription, refused: u64, paused: Option<&str>) {
        if let Some(mut known) = self.store.subscription(own.id) {
            known.refused = refused;
            known.paused = paused.map(str::to_owned);
            self.store.save_subscription(known);
        }
    }

    pub(crate) async fn send(
        &self,
        channel: u64,
        message: &Message,
        role: Option<u64>,
        once: u64,
    ) -> Result<(), twilight_http::Error> {
        let mut content = text::cut(&message.text, LIMIT - 30);
        if let Some(role) = role {
            content.push_str(&format!("\n<@&{role}>"));
        }
        let roles: Vec<String> = role.iter().map(u64::to_string).collect();
        let file = message.file.as_ref();
        let file =
            file.map(|list| Attachment::from_bytes(FILE.to_owned(), list.clone().into_bytes(), 1));
        let files: Vec<Attachment> = file.into_iter().collect();
        let listed: Vec<_> = files
            .iter()
            .map(|_| json!({"id": 1, "filename": FILE}))
            .collect();
        let body = json!({"content": content, "flags": 4, "attachments": listed,
            "allowed_mentions": {"parse": [], "roles": roles},
            "nonce": once.to_string(), "enforce_nonce": true});
        let body = body.to_string();
        let Some(channel) = Id::new_checked(channel) else {
            return Ok(());
        };
        let request = self.http.create_message(channel).attachments(&files);
        request.payload_json(body.as_bytes()).await.map(|_| ())
    }

    pub(crate) fn sample(
        &self,
        subscription: &Subscription,
        member: u64,
        language: Language,
    ) -> Message {
        let shown = match Topic::named(&subscription.topic) {
            Some(Topic::Catalog) => {
                let catalog = self.knowledge.catalog();
                let changes = catalog.example(&Filter::decode(&subscription.filter), EXAMPLES);
                let changes: Vec<&Change> = changes.iter().collect();
                let page = format!("{}/catalog", self.settings.site);
                Some(digest::short(&changes, &page, catalog.sequence(), language))
            }
            Some(Topic::Release) => {
                let release = self.knowledge.release();
                release.map(|release| release_text(&release))
            }
            _ => {
                let start = moment::stamp(moment::now());
                let part = language.text("incident.simulation");
                let page = format!("{}/incidents", self.settings.site);
                let values: [(&str, &dyn std::fmt::Display); 3] =
                    [("part", &part), ("start", &start), ("page", &page)];
                Some(language.fill("incident.open", &values))
            }
        };
        let intro = language.fill("draft.sample", &[("member", &member)]);
        let body = shown.unwrap_or_else(|| language.text("release.missing").to_owned());
        Message {
            text: format!("{intro}\n\n{body}"),
            file: None,
            notifies: false,
        }
    }
}

fn release_text(release: &Release) -> String {
    format!("{}\n<{}>", announce::describe(release), release.html_url)
}

fn once(event: &str, subscription: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (event, subscription).hash(&mut hasher);
    hasher.finish()
}
