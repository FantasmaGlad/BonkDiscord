// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod database;
mod follow;
mod health;
mod tables;
mod usage;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

pub use database::StoreError;
pub use follow::Follow;
pub use health::{Health, Incident};
pub use usage::Usage;

use database::Database;
use tables::{CatalogWrite, TopicWrite, Write};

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
    pub(crate) health: Health,
}

pub struct Store {
    state: Mutex<State>,
    writes: Mutex<Option<Sender<Write>>>,
    writer: Mutex<Option<JoinHandle<()>>>,
    snapshot: Mutex<Option<String>>,
}

impl Store {
    pub fn open(path: &Path, hour: u64) -> Result<Self, StoreError> {
        let database = Database::open(path)?;
        let state = database.load(hour)?;
        let snapshot = database.snapshot()?;
        let (writes, queue) = mpsc::channel();
        let writer = std::thread::Builder::new()
            .name("store".to_owned())
            .spawn(move || database.follow(&queue))?;
        Ok(Self {
            state: Mutex::new(state),
            writes: Mutex::new(Some(writes)),
            writer: Mutex::new(Some(writer)),
            snapshot: Mutex::new(snapshot),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, write: Write) {
        let writes = self.writes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(writes) = writes.as_ref()
            && writes.send(write).is_err()
        {
            tracing::error!("the store writer has stopped");
        }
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
    pub fn announce_once(&self, release: &str) -> bool {
        let new = self.state().announced.insert(release.to_owned());
        if new {
            self.write(Write::Topic(TopicWrite::Announced(release.to_owned())));
        }
        new
    }

    #[must_use]
    pub fn has_announced(&self) -> bool {
        !self.state().announced.is_empty()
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
        self.state().health.beat(minute, up);
        self.write(Write::Beat { minute, up });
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

impl Drop for Store {
    fn drop(&mut self) {
        self.close();
    }
}
