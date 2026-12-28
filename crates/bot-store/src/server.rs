// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

use rusqlite::{Connection, Transaction, params};

use crate::outbox::{Delivery, Outbox};
use crate::tables::{Applied, Write, mark, run};
use crate::{State, Store};

const KEPT_LEFT_HOURS: u64 = 30 * 24;
const KEPT_DONE_SECONDS: u64 = 8 * 24 * 3600;
const HOME: &str = "home";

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

#[derive(Default)]
pub(crate) struct Servers {
    pub(crate) known: BTreeMap<u64, Server>,
    pub(crate) subscriptions: BTreeMap<u64, Subscription>,
    pub(crate) outbox: Outbox,
    last_subscription: u64,
    has_home: bool,
}

pub(crate) enum ServerWrite {
    Known(u64, Server),
    Forget(u64),
    Save(Box<Subscription>),
    Remove(u64),
    Queue(String, u64, Delivery),
}

impl Store {
    pub(crate) fn send(&self, write: ServerWrite) {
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
        let mut state = self.state();
        state.servers.known.insert(server, known.clone());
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
        self.send(ServerWrite::Known(server, known.clone()));
    }

    #[must_use]
    pub fn has_home(&self) -> bool {
        self.state().servers.has_home
    }

    pub fn note_home(&self, minute: u64) {
        let mut state = self.state();
        state.servers.has_home = true;
        self.write(Write::Mark { name: HOME, minute });
    }

    #[must_use]
    pub fn known_servers(&self) -> Vec<u64> {
        self.state().servers.known.keys().copied().collect()
    }

    pub fn erase_server(&self, server: u64) {
        let mut state = self.state();
        forget(&mut state, server);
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

    pub fn save_subscription(&self, new: Subscription, now: u64) -> u64 {
        self.put_subscription(&mut self.state(), new, now)
    }

    #[must_use]
    pub fn save_subscription_within(
        &self,
        limit: usize,
        new: Subscription,
        now: u64,
    ) -> Option<u64> {
        let mut state = self.state();
        let all = state.servers.subscriptions.values();
        let own: Vec<u64> = all
            .filter(|known| known.server == new.server)
            .map(|known| known.id)
            .collect();
        if own.len() >= limit && !own.contains(&new.id) {
            return None;
        }
        Some(self.put_subscription(&mut state, new, now))
    }

    fn put_subscription(&self, state: &mut State, mut new: Subscription, now: u64) -> u64 {
        let servers = &mut state.servers;
        let known = servers.subscriptions.get(&new.id);
        let known = known.filter(|known| known.server == new.server);
        let starts_over = new.id != 0 && known.is_none_or(|known| known.paused.is_some());
        if known.is_none() {
            servers.last_subscription += 1;
            new.id = servers.last_subscription;
        }
        if starts_over {
            new.since = now;
            self.settle_all(&mut servers.outbox, new.id, now);
        }
        let id = new.id;
        servers.subscriptions.insert(id, new.clone());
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
        self.send(ServerWrite::Save(Box::new(known.clone())));
    }

    pub fn remove_subscription(&self, server: u64, id: u64) {
        let mut state = self.state();
        let all = &mut state.servers.subscriptions;
        if all.get(&id).is_none_or(|known| known.server != server) {
            return;
        }
        all.remove(&id);
        state.servers.outbox.retain(|(_, known), _| *known != id);
        self.send(ServerWrite::Remove(id));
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
    let last_subscription = connection.query_row(
        "SELECT COALESCE(MAX(last), 0) FROM numbers WHERE name = 'subscription'",
        [],
        |row| row.get(0),
    )?;
    Ok(Servers {
        known,
        subscriptions,
        outbox,
        last_subscription,
        has_home: mark(connection, HOME)?.is_some(),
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
        ServerWrite::Save(new) => save(to, new),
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

fn save(to: &Transaction<'_>, new: &Subscription) -> Applied {
    run(
        to,
        "INSERT INTO numbers VALUES ('subscription', ?1)
            ON CONFLICT DO UPDATE SET last = MAX(last, excluded.last)",
        params![new.id],
    )?;
    run(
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
    )
}
