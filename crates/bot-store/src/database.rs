// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::io;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::State;
use crate::tables::{self, Write};

const BATCH: Duration = Duration::from_millis(500);
const SCHEMA_VERSION: i64 = 1;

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

pub(crate) struct Database(Connection);

impl Database {
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let version = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if !matches!(version, 0 | SCHEMA_VERSION) {
            return Err(StoreError::Version(version));
        }
        let transaction = connection.transaction()?;
        transaction.execute_batch(tables::SCHEMA)?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        transaction.commit()?;
        Ok(Self(connection))
    }

    pub(crate) fn load(&self, hour: u64) -> Result<State, StoreError> {
        Ok(tables::load(&self.0, hour)?)
    }

    pub(crate) fn snapshot(&self) -> Result<Option<String>, StoreError> {
        Ok(tables::snapshot(&self.0)?)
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
            tables::apply(&transaction, write)?;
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
