// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode};

use crate::State;
use crate::tables::{self, Write};

const FIRST_WAIT: Duration = Duration::from_millis(250);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const BATCH: Duration = Duration::from_millis(500);
const KEPT_COPIES: usize = 7;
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

    pub(crate) fn follow(mut self, queue: &Receiver<Write>, failing: &AtomicBool) {
        while let Ok(first) = queue.recv() {
            let batch = gather(first, queue);
            self.keep(&batch, failing);
            for write in &batch {
                if let Write::Backup(path) = write {
                    self.back_up(path);
                }
            }
        }
    }

    fn keep(&mut self, batch: &[Write], failing: &AtomicBool) {
        let mut wait = FIRST_WAIT;
        loop {
            match self.save(batch) {
                Ok(()) => return failing.store(false, Ordering::Relaxed),
                Err(error) if is_passing(&error) => {
                    failing.store(true, Ordering::Relaxed);
                    tracing::error!(%error, writes = batch.len(), "a batch waits");
                    std::thread::sleep(wait);
                    wait = (wait * 2).min(LONGEST_WAIT);
                }
                Err(error) if batch.len() == 1 => {
                    return tracing::error!(%error, "a write is refused");
                }
                Err(_) => {
                    let (first, second) = batch.split_at(batch.len() / 2);
                    self.keep(first, failing);
                    return self.keep(second, failing);
                }
            }
        }
    }

    fn back_up(&self, path: &Path) {
        let part = path.with_extension("part");
        let copy = || -> Result<(), StoreError> {
            if part.exists() {
                fs::remove_file(&part)?;
            }
            self.0.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
            fs::rename(&part, path)?;
            forget_old_copies(path)?;
            Ok(())
        };
        match copy() {
            Ok(()) => tracing::info!(path = %path.display(), "the database is copied"),
            Err(error) => tracing::error!(%error, "the database is not copied"),
        }
    }

    fn save(&mut self, batch: &[Write]) -> rusqlite::Result<()> {
        let transaction = self.0.transaction()?;
        for write in batch {
            tables::apply(&transaction, write)?;
        }
        transaction.commit()
    }
}

fn forget_old_copies(path: &Path) -> io::Result<()> {
    let Some(folder) = path.parent() else {
        return Ok(());
    };
    let mut copies = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "sqlite") {
            copies.push(path);
        }
    }
    copies.sort();
    let extra = copies.len().saturating_sub(KEPT_COPIES);
    copies.iter().take(extra).try_for_each(fs::remove_file)
}

fn is_passing(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(
            ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::DiskFull
                | ErrorCode::SystemIoFailure
                | ErrorCode::CannotOpen
                | ErrorCode::ReadOnly
        )
    )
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
