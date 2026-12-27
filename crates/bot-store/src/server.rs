// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

use rusqlite::{Connection, Transaction, params};

use crate::tables::{Applied, Write, run};
use crate::{State, Store};

const KEPT_LEFT_HOURS: u64 = 30 * 24;
const KEPT_DONE_SECONDS: u64 = 8 * 24 * 3600;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subscription {
    pub id: u64,
    pub server: u64,
    pub topic: String,
    pub channel: u64,
    pub role: Option<u64>,
    pub filter: String,
    pub since: u64,
    pub refused: u64,
    pub paused: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Server {
    pub(crate) language: String,
    pub(crate) left: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Delivery {
    pub(crate) tries: u64,
    pub(crate) next: u64,
    pub(crate) done: bool,
}

pub(crate) type Outbox = BTreeMap<(String, u64), Delivery>;

#[derive(Default)]
pub(crate) struct Servers {
    pub(crate) known: BTreeMap<u64, Server>,
    pub(crate) subscriptions: BTreeMap<u64, Subscription>,
    pub(crate) outbox: Outbox,
}

pub(crate) enum ServerWrite {
    Known(u64, Server),
    Forget(u64),
    Save(Box<Subscription>),
    Remove(u64),
    Queue(String, u64, Delivery),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub event: String,
    pub subscription: Subscription,
    pub tries: u64,
}

impl Store {
    fn send(&self, write: ServerWrite) {
        self.write(Write::Server(write));
    }

    #[must_use]
    pub fn server_language(&self, server: u64) -> Option<String> {
        let state = self.state();
        let known = state.servers.known.get(&server);
        known.map(|known| known.language.clone())
    }

    pub fn set_server_language(&self, server: u64, language: &str) {
        let known = Server {
            language: language.to_owned(),
            left: None,
        };
        self.state().servers.known.insert(server, known.clone());
        self.send(ServerWrite::Known(server, known));
    }

    pub fn note_presence(&self, server: u64, left: Option<u64>) {
        let mut state = self.state();
        let Some(known) = state.servers.known.get_mut(&server) else {
            return;
        };
        if known.left.is_some() == left.is_some() {
            return;
        }
        known.left = left;
        let known = known.clone();
        drop(state);
        self.send(ServerWrite::Known(server, known));
    }

    #[must_use]
    pub fn known_servers(&self) -> Vec<u64> {
        self.state().servers.known.keys().copied().collect()
    }

    pub fn erase_server(&self, server: u64) {
        let mut state = self.state();
        forget(&mut state, server);
        drop(state);
        self.send(ServerWrite::Forget(server));
    }

    #[must_use]
    pub fn subscriptions(&self, server: u64) -> Vec<Subscription> {
        let state = self.state();
        let all = state.servers.subscriptions.values();
        all.filter(|known| known.server == server)
            .cloned()
            .collect()
    }

    #[must_use]
    pub fn subscription(&self, id: u64) -> Option<Subscription> {
        self.state().servers.subscriptions.get(&id).cloned()
    }

    #[must_use]
    pub fn listeners(&self, topic: &str) -> Vec<Subscription> {
        let state = self.state();
        let present = |server: &u64| {
            let known = state.servers.known.get(server);
            known.is_some_and(|known| known.left.is_none())
        };
        let all = state.servers.subscriptions.values();
        all.filter(|known| known.topic == topic && known.paused.is_none() && present(&known.server))
            .cloned()
            .collect()
    }

    pub fn save_subscription(&self, mut new: Subscription) -> u64 {
        let mut state = self.state();
        let all = &mut state.servers.subscriptions;
        let is_own = |known: &Subscription| known.server == new.server;
        if !all.get(&new.id).is_some_and(is_own) {
            new.id = all.keys().next_back().map_or(1, |last| last + 1);
        }
        all.insert(new.id, new.clone());
        drop(state);
        let id = new.id;
        self.send(ServerWrite::Save(Box::new(new)));
        id
    }

    pub fn note_refusal(&self, id: u64, refused: u64, paused: Option<&str>) {
        let mut state = self.state();
        let Some(known) = state.servers.subscriptions.get_mut(&id) else {
            return;
        };
        known.refused = refused;
        known.paused = paused.map(str::to_owned);
        let known = known.clone();
        drop(state);
        self.send(ServerWrite::Save(Box::new(known)));
    }

    pub fn remove_subscription(&self, server: u64, id: u64) {
        let mut state = self.state();
        let all = &mut state.servers.subscriptions;
        if all.get(&id).is_none_or(|known| known.server != server) {
            return;
        }
        all.remove(&id);
        state.servers.outbox.retain(|(_, known), _| *known != id);
        drop(state);
        self.send(ServerWrite::Remove(id));
    }

    pub fn enqueue(&self, event: &str, subscription: u64, now: u64) -> bool {
        let key = (event.to_owned(), subscription);
        let mut state = self.state();
        if state.servers.outbox.contains_key(&key) {
            return false;
        }
        let delivery = Delivery {
            tries: 0,
            next: now,
            done: false,
        };
        state.servers.outbox.insert(key, delivery);
        drop(state);
        self.send(ServerWrite::Queue(event.to_owned(), subscription, delivery));
        true
    }

    #[must_use]
    pub fn due(&self, now: u64, limit: usize) -> Vec<Due> {
        let state = self.state();
        let waiting = state.servers.outbox.iter();
        let waiting = waiting.filter(|(_, delivery)| !delivery.done && delivery.next <= now);
        waiting
            .filter_map(|((event, id), delivery)| {
                let subscription = state.servers.subscriptions.get(id)?.clone();
                subscription.paused.is_none().then(|| Due {
                    event: event.clone(),
                    subscription,
                    tries: delivery.tries,
                })
            })
            .take(limit)
            .collect()
    }

    pub fn settle(&self, event: &str, subscription: u64, now: u64) {
        self.update(event, subscription, |delivery| {
            delivery.next = now;
            delivery.done = true;
        });
    }

    pub fn postpone(&self, event: &str, subscription: u64, next: u64) {
        self.update(event, subscription, |delivery| {
            delivery.next = next;
            delivery.tries += 1;
        });
    }

    fn update(&self, event: &str, subscription: u64, change: impl FnOnce(&mut Delivery)) {
        let mut state = self.state();
        let key = (event.to_owned(), subscription);
        let Some(delivery) = state.servers.outbox.get_mut(&key) else {
            return;
        };
        change(delivery);
        let delivery = *delivery;
        drop(state);
        self.send(ServerWrite::Queue(key.0, subscription, delivery));
    }

    #[must_use]
    pub fn waiting(&self) -> usize {
        let state = self.state();
        let all = state.servers.outbox.values();
        all.filter(|delivery| !delivery.done).count()
    }
}

fn forget(state: &mut State, server: u64) {
    let servers = &mut state.servers;
    servers.known.remove(&server);
    servers
        .subscriptions
        .retain(|_, known| known.server != server);
    let kept = &servers.subscriptions;
    servers.outbox.retain(|(_, id), _| kept.contains_key(id));
}

pub(crate) fn tidy(state: &mut State, hour: u64) {
    let oldest = hour.saturating_sub(KEPT_LEFT_HOURS);
    let gone = |known: &Server| known.left.is_some_and(|left| left < oldest);
    let known = state.servers.known.iter();
    let gone: Vec<u64> = known.filter(|(_, k)| gone(k)).map(|(id, _)| *id).collect();
    for server in gone {
        forget(state, server);
    }
    let oldest = (hour * 3600).saturating_sub(KEPT_DONE_SECONDS);
    let kept = |delivery: &Delivery| !delivery.done || delivery.next >= oldest;
    state.servers.outbox.retain(|_, delivery| kept(delivery));
}

pub(crate) fn prune(connection: &Connection, hour: u64) -> rusqlite::Result<()> {
    let left = hour.saturating_sub(KEPT_LEFT_HOURS);
    connection.execute("DELETE FROM servers WHERE left < ?1", [left])?;
    let done = (hour * 3600).saturating_sub(KEPT_DONE_SECONDS);
    connection.execute("DELETE FROM outbox WHERE done = 1 AND next < ?1", [done])?;
    connection.execute(
        "DELETE FROM subscriptions WHERE server NOT IN (SELECT id FROM servers)",
        [],
    )?;
    connection.execute(
        "DELETE FROM outbox WHERE subscription NOT IN (SELECT id FROM subscriptions)",
        [],
    )?;
    Ok(())
}

pub(crate) fn load(connection: &Connection) -> rusqlite::Result<Servers> {
    let known = connection
        .prepare("SELECT id, language, left FROM servers")?
        .query_map([], |row| {
            let (language, left) = (row.get(1)?, row.get(2)?);
            Ok((row.get(0)?, Server { language, left }))
        })?
        .collect::<Result<_, _>>()?;
    let subscriptions = connection
        .prepare("SELECT id, server, topic, channel, role, filter, since, refused, paused FROM subscriptions")?
        .query_map([], |row| {
            let id = row.get(0)?;
            let subscription = Subscription {
                id,
                server: row.get(1)?,
                topic: row.get(2)?,
                channel: row.get(3)?,
                role: row.get(4)?,
                filter: row.get(5)?,
                since: row.get(6)?,
                refused: row.get(7)?,
                paused: row.get(8)?,
            };
            Ok((id, subscription))
        })?
        .collect::<Result<_, _>>()?;
    let outbox = connection
        .prepare("SELECT event, subscription, tries, next, done FROM outbox")?
        .query_map([], |row| {
            let delivery = Delivery {
                tries: row.get(2)?,
                next: row.get(3)?,
                done: row.get(4)?,
            };
            Ok(((row.get(0)?, row.get(1)?), delivery))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Servers {
        known,
        subscriptions,
        outbox,
    })
}

pub(crate) fn apply(to: &Transaction<'_>, write: &ServerWrite) -> Applied {
    match write {
        ServerWrite::Known(id, known) => run(
            to,
            "INSERT OR REPLACE INTO servers VALUES (?1, ?2, ?3)",
            params![id, known.language, known.left],
        ),
        ServerWrite::Forget(id) => {
            run(
                to,
                "DELETE FROM outbox WHERE subscription IN (SELECT id FROM subscriptions WHERE server = ?1)",
                params![id],
            )?;
            run(
                to,
                "DELETE FROM subscriptions WHERE server = ?1",
                params![id],
            )?;
            run(to, "DELETE FROM servers WHERE id = ?1", params![id])
        }
        ServerWrite::Save(new) => run(
            to,
            "INSERT OR REPLACE INTO subscriptions VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                new.id,
                new.server,
                new.topic,
                new.channel,
                new.role,
                new.filter,
                new.since,
                new.refused,
                new.paused
            ],
        ),
        ServerWrite::Remove(id) => {
            run(
                to,
                "DELETE FROM outbox WHERE subscription = ?1",
                params![id],
            )?;
            run(to, "DELETE FROM subscriptions WHERE id = ?1", params![id])
        }
        ServerWrite::Queue(event, id, delivery) => run(
            to,
            "INSERT OR REPLACE INTO outbox VALUES (?1, ?2, ?3, ?4, ?5)",
            params![event, id, delivery.tries, delivery.next, delivery.done],
        ),
    }
}
