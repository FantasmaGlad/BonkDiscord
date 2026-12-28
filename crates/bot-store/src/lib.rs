// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod database;
mod follow;
mod health;
mod outbox;
mod server;
mod tables;
mod usage;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

pub use database::StoreError;
pub use follow::Follow;
pub use health::{Health, Incident};
pub use outbox::Due;
pub use server::Subscription;
pub use usage::Usage;

use database::Database;
use tables::{CatalogWrite, TopicWrite, Write};

const QUEUE: usize = 1 << 16;
const TIDY_MINUTES: u64 = 24 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TopicId {
    pub repository: String,
    pub number: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Post {
    pub thread: u64,
    pub digest: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub sequence: u64,
    pub hour: u64,
    pub changes: String,
}

pub(crate) struct State {
    pub(crate) usage: Usage,
    pub(crate) posts: HashMap<TopicId, Post>,
    pub(crate) announced: HashSet<String>,
    pub(crate) publications: Vec<Recorded>,
    pub(crate) follows: Vec<Follow>,
    pub(crate) told: HashMap<u64, u64>,
    pub(crate) speech: HashMap<u64, String>,
    pub(crate) health: Health,
    pub(crate) servers: server::Servers,
    pub(crate) tidied: Option<u64>,
}

pub struct Store {
    state: Mutex<State>,
    writes: Mutex<Option<SyncSender<Write>>>,
    writer: Mutex<Option<JoinHandle<()>>>,
    snapshot: Mutex<Option<String>>,
    failing: Arc<AtomicBool>,
}

impl Store {
    pub fn open(path: &Path, hour: u64) -> Result<Self, StoreError> {
        let database = Database::open(path)?;
        let state = database.load(hour)?;
        let snapshot = database.snapshot()?;
        let failing = Arc::new(AtomicBool::new(false));
        let watched = Arc::clone(&failing);
        let (writes, queue) = mpsc::sync_channel(QUEUE);
        let writer = std::thread::Builder::new()
            .name("store".to_owned())
            .spawn(move || database.follow(&queue, &watched))?;
        Ok(Self {
            state: Mutex::new(state),
            writes: Mutex::new(Some(writes)),
            writer: Mutex::new(Some(writer)),
            snapshot: Mutex::new(snapshot),
            failing,
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, write: Write) {
        let writes = self.writes.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = writes.as_ref().map(|writes| writes.try_send(write));
        match sent {
            Some(Ok(())) => {}
            Some(Err(error)) => {
                self.failing.store(true, Ordering::Relaxed);
                tracing::error!(%error, "a write is lost");
            }
            None => tracing::error!("a write comes after the store is closed"),
        }
    }

    #[must_use]
    pub fn is_writing(&self) -> bool {
        let writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer.as_ref().is_some_and(|writer| !writer.is_finished())
    }

    #[must_use]
    pub fn is_failing(&self) -> bool {
        self.failing.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn is_untidy(&self, minute: u64) -> bool {
        let tidied = self.state().tidied;
        tidied.is_none_or(|tidied| minute < tidied || minute >= tidied + TIDY_MINUTES)
    }

    pub fn tidy(&self, minute: u64) {
        let hour = minute / 60;
        let mut state = self.state();
        state.tidied = Some(minute);
        let oldest = hour.saturating_sub(tables::KEPT_PUBLICATIONS);
        state.publications.retain(|known| known.hour >= oldest);
        state
            .announced
            .retain(|key| publication(key).is_none_or(|sequence| sequence >= oldest * 3600));
        let oldest = hour.saturating_sub(tables::KEPT_INCIDENTS) * 60;
        let recent = |known: &Incident| known.ended.is_none_or(|ended| ended >= oldest);
        state.health.incidents.retain(recent);
        server::tidy(&mut state, hour);
        self.write(Write::Prune(hour));
        self.write(Write::Mark {
            name: tables::TIDIED,
            minute,
        });
    }

    pub fn back_up(&self, folder: &Path, day: &str) {
        let path = folder.join(format!("bot-{day}.sqlite"));
        self.write(Write::Backup(path));
    }

    pub fn count(&self, command: &'static str, hour: u64) {
        self.state().usage.add(command, hour);
        self.write(Write::Count { command, hour });
    }

    #[must_use]
    pub fn usage(&self) -> Usage {
        self.state().usage.clone()
    }

    #[must_use]
    pub fn post(&self, topic: &TopicId) -> Option<Post> {
        self.state().posts.get(topic).copied()
    }

    #[must_use]
    pub fn posts(&self) -> Vec<(TopicId, Post)> {
        let state = self.state();
        state
            .posts
            .iter()
            .map(|(id, post)| (id.clone(), *post))
            .collect()
    }

    pub fn save_post(&self, topic: &TopicId, post: Post) {
        self.state().posts.insert(topic.clone(), post);
        self.write(Write::Topic(TopicWrite::Save(topic.clone(), post)));
    }

    pub fn forget_post(&self, topic: &TopicId) {
        self.state().posts.remove(topic);
        self.write(Write::Topic(TopicWrite::Forget(topic.clone())));
    }

    #[must_use]
    pub fn is_announced(&self, key: &str) -> bool {
        self.state().announced.contains(key)
    }

    pub fn announced(&self, key: &str) {
        if self.state().announced.insert(key.to_owned()) {
            self.write(Write::Topic(TopicWrite::Announced(key.to_owned())));
        }
    }

    pub fn take_snapshot(&self) -> Option<String> {
        let mut snapshot = self.snapshot.lock().unwrap_or_else(PoisonError::into_inner);
        snapshot.take()
    }

    pub fn save_catalog(&self, snapshot: String, publication: Option<Recorded>) {
        if let Some(new) = publication {
            self.state().publications.push(new.clone());
            self.write(Write::Catalog(CatalogWrite::Publication(new)));
        }
        self.write(Write::Catalog(CatalogWrite::Snapshot(snapshot)));
    }

    #[must_use]
    pub fn publications(&self) -> Vec<Recorded> {
        self.state().publications.clone()
    }

    pub fn beat(&self, minute: u64, up: bool) {
        if self.state().health.beat(minute, up) {
            self.write(Write::Beat { minute, up });
        }
    }

    pub fn answered(&self, hour: u64, millis: u64) {
        let bound = health::bound(millis);
        *self
            .state()
            .health
            .latency
            .entry((hour, bound))
            .or_default() += 1;
        self.write(Write::Answered { hour, bound });
    }

    pub fn note_incident(&self, incident: Incident) {
        self.state().health.note(&incident);
        self.write(Write::Incident(incident));
    }

    #[must_use]
    pub fn health(&self) -> Health {
        self.state().health.clone()
    }

    pub fn close(&self) {
        drop(
            self.writes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
        let writer = self
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if writer.is_some_and(|writer| writer.join().is_err()) {
            tracing::error!("the store writer panicked");
        }
    }
}

fn publication(key: &str) -> Option<u64> {
    key.strip_prefix("catalog ")?.parse().ok()
}

impl Drop for Store {
    fn drop(&mut self) {
        self.close();
    }
}
