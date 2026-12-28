// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rusqlite::{Connection, Transaction, params};

use crate::follow::Follow;
use crate::health::{Health, Incident, WINDOW_MINUTES};
use crate::server::{self, ServerWrite};
use crate::usage::{KEPT_HOURS, Usage};
use crate::{Post, Recorded, State, TopicId};

pub(crate) const KEPT_PUBLICATIONS: u64 = 24 * 400;
pub(crate) const KEPT_INCIDENTS: u64 = 24 * 400;
pub(crate) const TIDIED: &str = "tidied";
const FORGET: [&str; 2] = [
    "DELETE FROM told WHERE member NOT IN (SELECT member FROM follows)",
    "DELETE FROM speech WHERE member NOT IN (SELECT member FROM follows)",
];
pub(crate) const SCHEMA: &str = include_str!("schema.sql");

pub(crate) enum Write {
    Count { command: &'static str, hour: u64 },
    Answered { hour: u64, bound: u64 },
    Beat { minute: u64, up: bool },
    Incident(Incident),
    Prune(u64),
    Mark { name: &'static str, minute: u64 },
    Topic(TopicWrite),
    Catalog(CatalogWrite),
    Follow(FollowWrite),
    Server(ServerWrite),
    Backup(PathBuf),
}

pub(crate) enum TopicWrite {
    Save(TopicId, Post),
    Forget(TopicId),
    Announced(String),
}

pub(crate) enum CatalogWrite {
    Snapshot(String),
    Publication(Recorded),
}

pub(crate) enum FollowWrite {
    Start(Follow),
    Stop { member: u64, system: Option<String> },
    Told { member: u64, sequence: u64 },
    Speak { member: u64, language: String },
}

pub(crate) fn prune(connection: &Connection, hour: u64) -> rusqlite::Result<()> {
    let window = hour.saturating_sub(WINDOW_MINUTES / 60);
    for (table, oldest) in [
        ("usage", hour.saturating_sub(KEPT_HOURS)),
        ("publications", hour.saturating_sub(KEPT_PUBLICATIONS)),
        ("minutes", window),
        ("latency", window),
    ] {
        connection.execute(&format!("DELETE FROM {table} WHERE hour < ?1"), [oldest])?;
    }
    let oldest = hour.saturating_sub(KEPT_INCIDENTS) * 60;
    connection.execute("DELETE FROM incidents WHERE ended < ?1", [oldest])?;
    let oldest = hour.saturating_sub(KEPT_PUBLICATIONS) * 3600;
    connection.execute(
        "DELETE FROM announced WHERE release GLOB 'catalog [0-9]*' AND CAST(substr(release, 9) AS INTEGER) < ?1",
        [oldest],
    )?;
    for forget in FORGET {
        connection.execute(forget, [])?;
    }
    server::prune(connection, hour)?;
    Ok(())
}

pub(crate) fn load(connection: &Connection, hour: u64) -> rusqlite::Result<State> {
    connection.execute_batch(include_str!("takeover.sql"))?;
    prune(connection, hour)?;
    let follows = connection
        .prepare("SELECT member, system, arch FROM follows")?
        .query_map([], |row| {
            Ok(Follow {
                member: row.get(0)?,
                system: row.get(1)?,
                arch: Some(row.get(2)?).filter(|arch: &String| !arch.is_empty()),
            })
        })?
        .collect::<Result<_, _>>()?;
    let publications = connection
        .prepare("SELECT sequence, hour, changes FROM publications ORDER BY sequence")?
        .query_map([], |row| {
            Ok(Recorded {
                sequence: row.get(0)?,
                hour: row.get(1)?,
                changes: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(State {
        usage: usage(connection)?,
        posts: posts(connection)?,
        announced: announced(connection)?,
        publications,
        follows,
        told: pairs(connection, "SELECT member, sequence FROM told")?,
        speech: pairs(connection, "SELECT member, language FROM speech")?,
        health: health(connection, hour)?,
        tidied: mark(connection, TIDIED)?,
        servers: server::load(connection)?,
    })
}

fn usage(connection: &Connection) -> rusqlite::Result<Usage> {
    let hours = connection
        .prepare("SELECT hour, SUM(runs) FROM usage GROUP BY hour")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let totals = connection
        .prepare("SELECT command, runs FROM totals")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let since: Option<u64> = mark(connection, "counting")?;
    Ok(Usage::restore(
        hours,
        totals,
        since.map(|minute| minute / 60),
    ))
}

pub(crate) fn mark(connection: &Connection, name: &str) -> rusqlite::Result<Option<u64>> {
    connection
        .prepare("SELECT minute FROM marks WHERE name = ?1")?
        .query_map([name], |row| row.get(0))?
        .next()
        .transpose()
}

fn posts(connection: &Connection) -> rusqlite::Result<HashMap<TopicId, Post>> {
    connection
        .prepare("SELECT repository, number, thread, digest FROM posts")?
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
        .collect()
}

fn announced(connection: &Connection) -> rusqlite::Result<HashSet<String>> {
    connection
        .prepare("SELECT release FROM announced")?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn pairs<T: rusqlite::types::FromSql>(
    connection: &Connection,
    sql: &str,
) -> rusqlite::Result<HashMap<u64, T>> {
    connection
        .prepare(sql)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

fn health(connection: &Connection, hour: u64) -> rusqlite::Result<Health> {
    let incidents = connection
        .prepare("SELECT component, started, ended FROM incidents ORDER BY started")?
        .query_map([], |row| {
            Ok(Incident {
                component: row.get(0)?,
                started: row.get(1)?,
                ended: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let minutes = connection
        .prepare("SELECT hour, up FROM minutes")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let latency = connection
        .prepare("SELECT hour, bound, answers FROM latency")?
        .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(Health {
        first: mark(connection, "first")?,
        last: mark(connection, "last")?.filter(|last| *last < (hour + 1) * 60),
        minutes,
        latency,
        incidents,
    })
}

pub(crate) fn snapshot(connection: &Connection) -> rusqlite::Result<Option<String>> {
    connection
        .prepare("SELECT content FROM snapshot")?
        .query_map([], |row| row.get(0))?
        .next()
        .transpose()
}

pub(crate) type Applied = rusqlite::Result<()>;

pub(crate) fn run(
    transaction: &Transaction<'_>,
    sql: &str,
    values: &[&dyn rusqlite::ToSql],
) -> Applied {
    transaction.prepare_cached(sql)?.execute(values).map(|_| ())
}

pub(crate) fn apply(to: &Transaction<'_>, write: &Write) -> Applied {
    match write {
        Write::Count { command, hour } => count(to, command, *hour),
        Write::Answered { hour, bound } => run(
            to,
            "INSERT INTO latency VALUES (?1, ?2, 1) ON CONFLICT DO UPDATE SET answers = answers + 1",
            params![hour, bound],
        ),
        Write::Beat { minute, up } => beat(to, *minute, *up),
        Write::Incident(new) => run(
            to,
            "INSERT OR REPLACE INTO incidents VALUES (?1, ?2, ?3)",
            params![new.component, new.started, new.ended],
        ),
        Write::Prune(hour) => prune(to, *hour),
        Write::Mark { name, minute } => run(
            to,
            "INSERT OR REPLACE INTO marks VALUES (?1, ?2)",
            params![name, minute],
        ),
        Write::Topic(write) => topic(to, write),
        Write::Catalog(write) => catalog(to, write),
        Write::Follow(write) => follow(to, write),
        Write::Server(write) => server::apply(to, write),
        Write::Backup(_) => Ok(()),
    }
}

fn count(to: &Transaction<'_>, command: &str, hour: u64) -> Applied {
    run(
        to,
        "INSERT INTO usage VALUES (?1, ?2, 1) ON CONFLICT DO UPDATE SET runs = runs + 1",
        params![hour, command],
    )?;
    run(
        to,
        "INSERT INTO totals VALUES (?1, 1) ON CONFLICT DO UPDATE SET runs = runs + 1",
        params![command],
    )?;
    run(
        to,
        "INSERT OR IGNORE INTO marks VALUES ('counting', ?1)",
        params![hour * 60],
    )
}

fn beat(to: &Transaction<'_>, minute: u64, up: bool) -> Applied {
    run(
        to,
        "INSERT OR IGNORE INTO marks VALUES ('first', ?1)",
        params![minute],
    )?;
    run(
        to,
        "INSERT OR REPLACE INTO marks VALUES ('last', ?1)",
        params![minute],
    )?;
    run(
        to,
        "INSERT INTO minutes VALUES (?1, ?2) ON CONFLICT DO UPDATE SET up = up + ?2",
        params![minute / 60, u64::from(up)],
    )
}

fn topic(to: &Transaction<'_>, write: &TopicWrite) -> Applied {
    match write {
        TopicWrite::Save(id, post) => run(
            to,
            "INSERT OR REPLACE INTO posts VALUES (?1, ?2, ?3, ?4)",
            params![id.repository, id.number, post.thread, post.digest],
        ),
        TopicWrite::Forget(id) => run(
            to,
            "DELETE FROM posts WHERE repository = ?1 AND number = ?2",
            params![id.repository, id.number],
        ),
        TopicWrite::Announced(release) => run(
            to,
            "INSERT OR IGNORE INTO announced VALUES (?1)",
            params![release],
        ),
    }
}

fn catalog(to: &Transaction<'_>, write: &CatalogWrite) -> Applied {
    match write {
        CatalogWrite::Snapshot(content) => run(
            to,
            "INSERT OR REPLACE INTO snapshot VALUES (0, ?1)",
            params![content],
        ),
        CatalogWrite::Publication(new) => run(
            to,
            "INSERT OR REPLACE INTO publications VALUES (?1, ?2, ?3)",
            params![new.sequence, new.hour, new.changes],
        ),
    }
}

fn follow(to: &Transaction<'_>, write: &FollowWrite) -> Applied {
    match write {
        FollowWrite::Start(new) => run(
            to,
            "INSERT OR IGNORE INTO follows VALUES (?1, ?2, ?3)",
            params![
                new.member,
                new.system,
                new.arch.as_deref().unwrap_or_default()
            ],
        ),
        FollowWrite::Stop { member, system } => {
            run(
                to,
                "DELETE FROM follows WHERE member = ?1 AND (?2 IS NULL OR system = ?2)",
                params![member, system],
            )?;
            FORGET
                .iter()
                .try_for_each(|forget| run(to, forget, params![]))
        }
        FollowWrite::Speak { member, language } => run(
            to,
            "INSERT INTO speech SELECT ?1, ?2 WHERE ?1 IN (SELECT member FROM follows)
                ON CONFLICT DO UPDATE SET language = excluded.language",
            params![member, language],
        ),
        FollowWrite::Told { member, sequence } => run(
            to,
            "INSERT INTO told SELECT ?1, ?2 WHERE ?1 IN (SELECT member FROM follows)
                ON CONFLICT DO UPDATE SET sequence = excluded.sequence",
            params![member, sequence],
        ),
    }
}
