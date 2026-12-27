// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use rusqlite::{Connection, Transaction, params};

use crate::usage::Usage;
use crate::{Post, State, TopicId};

const BATCH: Duration = Duration::from_millis(500);
const KEPT_HOURS: u64 = 24 * 90;
const SCHEMA_VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE usage (
    hour INTEGER NOT NULL,
    command TEXT NOT NULL,
    runs INTEGER NOT NULL,
    PRIMARY KEY (hour, command)
) STRICT, WITHOUT ROWID;
CREATE TABLE posts (
    repository TEXT NOT NULL,
    number INTEGER NOT NULL,
    thread INTEGER NOT NULL,
    digest INTEGER NOT NULL,
    PRIMARY KEY (repository, number)
) STRICT, WITHOUT ROWID;
CREATE TABLE announced (release TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;
";

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    Thread(io::Error),
    Version(i64),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "database: {error}"),
            Self::Thread(error) => write!(f, "database writer: {error}"),
            Self::Version(found) => write!(
                f,
                "database: schema {found}, and this version reads schema {SCHEMA_VERSION}"
            ),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Thread(error)
    }
}

pub(crate) enum Write {
    Count { command: &'static str, hour: u64 },
    Post(TopicId, Post),
    Forget(TopicId),
    Announced(String),
}

pub(crate) struct Database(Connection);

impl Database {
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let version = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        match version {
            0 => {
                let transaction = connection.transaction()?;
                transaction.execute_batch(SCHEMA)?;
                transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
                transaction.commit()?;
            }
            SCHEMA_VERSION => {}
            other => return Err(StoreError::Version(other)),
        }
        Ok(Self(connection))
    }

    pub(crate) fn load(&self, hour: u64) -> Result<State, StoreError> {
        self.0.execute(
            "DELETE FROM usage WHERE hour < ?1",
            [hour.saturating_sub(KEPT_HOURS)],
        )?;
        let mut usage = Usage::default();
        let mut statement = self.0.prepare("SELECT hour, command, runs FROM usage")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            usage.restore(row.get(1)?, row.get(0)?, row.get(2)?);
        }
        let mut statement = self
            .0
            .prepare("SELECT repository, number, thread, digest FROM posts")?;
        let posts = statement
            .query_map([], |row| {
                let id = TopicId {
                    repository: row.get(0)?,
                    number: row.get(1)?,
                };
                let post = Post {
                    thread: row.get(2)?,
                    digest: row.get(3)?,
                };
                Ok((id, post))
            })?
            .collect::<Result<HashMap<_, _>, _>>()?;
        let mut statement = self.0.prepare("SELECT release FROM announced")?;
        let announced = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        Ok(State {
            usage,
            posts,
            announced,
        })
    }

    pub(crate) fn follow(mut self, queue: &Receiver<Write>) {
        while let Ok(first) = queue.recv() {
            let batch = gather(first, queue);
            let count = batch.len();
            if let Err(error) = self.save(batch) {
                tracing::error!(%error, writes = count, "a batch is lost");
            }
        }
    }

    fn save(&mut self, batch: Vec<Write>) -> rusqlite::Result<()> {
        let transaction = self.0.transaction()?;
        for write in batch {
            apply(&transaction, write)?;
        }
        transaction.commit()
    }
}

fn gather(first: Write, queue: &Receiver<Write>) -> Vec<Write> {
    let mut batch = vec![first];
    let end = Instant::now() + BATCH;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match queue.recv_timeout(left) {
            Ok(write) => batch.push(write),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return batch,
        }
    }
}

fn apply(transaction: &Transaction<'_>, write: Write) -> rusqlite::Result<()> {
    match write {
        Write::Count { command, hour } => transaction
            .prepare_cached(
                "INSERT INTO usage VALUES (?1, ?2, 1)
                 ON CONFLICT DO UPDATE SET runs = runs + 1",
            )?
            .execute(params![hour, command]),
        Write::Post(id, post) => transaction
            .prepare_cached("INSERT OR REPLACE INTO posts VALUES (?1, ?2, ?3, ?4)")?
            .execute(params![id.repository, id.number, post.thread, post.digest]),
        Write::Forget(id) => transaction
            .prepare_cached("DELETE FROM posts WHERE repository = ?1 AND number = ?2")?
            .execute(params![id.repository, id.number]),
        Write::Announced(release) => transaction
            .prepare_cached("INSERT OR IGNORE INTO announced VALUES (?1)")?
            .execute([release]),
    }
    .map(|_| ())
}
