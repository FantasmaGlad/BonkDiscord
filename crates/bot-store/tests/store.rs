// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::PathBuf;

use bot_store::{Follow, Incident, Post, Recorded, Store, TopicId};

type Checked = Result<(), Box<dyn Error>>;

fn fresh(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join("bot.sqlite"))
}

#[test]
fn everything_comes_back_after_a_restart() -> Checked {
    let path = fresh("restart")?;
    let topic = TopicId {
        repository: "Bonk".to_owned(),
        number: 7,
    };
    let post = Post {
        thread: 42,
        digest: -3,
    };
    let store = Store::open(&path, 1000)?;
    assert!(!store.has_announced("Bonk "));
    store.count("run", 1000);
    store.count("run", 1000);
    store.count("explain", 999);
    store.save_post(&topic, post);
    store.announced("catalog 9");
    assert!(!store.has_announced("Bonk "), "a catalog is no release");
    store.announced("Bonk v1.0.0");
    store.close();

    let store = Store::open(&path, 1000)?;
    let day = store.usage().series(1000, 24, 1);
    assert_eq!((day[23], day[22], day[0]), (2, 1, 0));
    assert_eq!(store.usage().all_time(), 3);
    assert_eq!(store.post(&topic), Some(post));
    assert!(store.is_announced("Bonk v1.0.0") && store.has_announced("Bonk "));
    store.forget_post(&topic);
    assert!(store.posts().is_empty());
    Ok(())
}

#[test]
fn old_counts_leave_the_day_then_the_database() -> Checked {
    let path = fresh("old")?;
    let store = Store::open(&path, 100)?;
    store.count("run", 100);
    assert_eq!(store.usage().series(123, 24, 1)[0], 1);
    assert_eq!(store.usage().series(124, 24, 1), [0; 24]);
    store.close();
    let store = Store::open(&path, 100 + 24 * 91)?;
    assert_eq!(store.usage().series(123, 24, 1), [0; 24]);
    assert_eq!(store.usage().all_time(), 1, "the total never goes down");
    assert_eq!(store.usage().since(), Some(100));
    Ok(())
}

#[test]
fn a_database_of_a_later_version_is_refused() -> Checked {
    let path = fresh("later")?;
    rusqlite::Connection::open(&path)?.pragma_update(None, "user_version", 99)?;
    assert!(Store::open(&path, 1).is_err());
    Ok(())
}

#[test]
fn days_are_cut_at_midnight_utc() -> Checked {
    let store = Store::open(&fresh("days")?, 100)?;
    for hour in [71, 72, 95, 96] {
        store.count("run", hour);
    }
    assert_eq!(store.usage().series(100, 4, 24), [0, 1, 2, 1]);
    assert_eq!(store.usage().series(10, 2, 24), [0, 0]);
    Ok(())
}

#[test]
fn follows_belong_to_their_member_and_go_with_them() -> Checked {
    let path = fresh("follows")?;
    let follow = |member, system: &str, arch: Option<&str>| Follow {
        member,
        system: system.to_owned(),
        arch: arch.map(str::to_owned),
    };
    let store = Store::open(&path, 1)?;
    store.follow(&follow(1, "debian", Some("aarch64")));
    store.follow(&follow(1, "debian", Some("aarch64")));
    store.follow(&follow(1, "fedora", None));
    store.follow(&follow(2, "debian", None));
    store.mark_told(1, 9);
    store.speak(1, "fr");
    store.speak(3, "fr");
    store.mark_told(3, 9);
    assert_eq!(store.unfollow(1, Some("fedora")), 1);
    store.close();
    let store = Store::open(&path, 1)?;
    assert_eq!(store.followed_by(1), [follow(1, "debian", Some("aarch64"))]);
    assert_eq!((store.told(1), store.told(2), store.told(3)), (9, 0, 0));
    assert_eq!(store.language(1).as_deref(), Some("fr"));
    assert_eq!(store.language(3), None);
    assert_eq!(store.unfollow(1, None), 1);
    assert_eq!((store.told(1), store.language(1)), (0, None));
    store.close();
    let kept: u64 = rusqlite::Connection::open(&path)?.query_row(
        "SELECT (SELECT COUNT(*) FROM told WHERE member <> 2) + (SELECT COUNT(*) FROM speech)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(kept, 0, "nothing stays of a member who left");
    assert_eq!(
        Store::open(&path, 1)?.follows(),
        [follow(2, "debian", None)]
    );
    Ok(())
}

#[test]
fn publications_and_health_come_back_after_a_restart() -> Checked {
    let path = fresh("health")?;
    let publication = Recorded {
        sequence: 5,
        hour: 1000,
        changes: "[]".to_owned(),
    };
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.take_snapshot(), None);
    store.save_catalog("one".to_owned(), None);
    store.save_catalog("two".to_owned(), Some(publication.clone()));
    store.beat(60_000, true);
    store.beat(60_001, false);
    store.answered(1000, 18);
    let mut incident = Incident {
        component: "catalog".to_owned(),
        started: 60_000,
        ended: None,
    };
    store.note_incident(incident.clone());
    incident.ended = Some(60_010);
    store.note_incident(incident.clone());
    store.close();
    let known = store.health();
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.take_snapshot().as_deref(), Some("two"));
    assert_eq!(store.publications(), [publication]);
    assert_eq!(store.health(), known);
    assert_eq!(known.incidents(), [incident]);
    assert_eq!(known.availability(60_001), Some(5_000));
    Ok(())
}

#[test]
fn a_database_of_the_first_release_gains_its_tables_and_stays_readable_by_it() -> Checked {
    let path = fresh("first")?;
    let connection = rusqlite::Connection::open(&path)?;
    connection.execute_batch(
        "CREATE TABLE usage (hour INTEGER NOT NULL, command TEXT NOT NULL, runs INTEGER NOT NULL,
            PRIMARY KEY (hour, command)) STRICT, WITHOUT ROWID;
         CREATE TABLE posts (repository TEXT NOT NULL, number INTEGER NOT NULL, thread INTEGER NOT NULL,
            digest INTEGER NOT NULL, PRIMARY KEY (repository, number)) STRICT, WITHOUT ROWID;
         CREATE TABLE announced (release TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;
         CREATE TABLE follows (member INTEGER NOT NULL, system TEXT NOT NULL, arch TEXT NOT NULL,
            PRIMARY KEY (member, system, arch)) STRICT, WITHOUT ROWID;
         CREATE TABLE publications (sequence INTEGER PRIMARY KEY, hour INTEGER NOT NULL, changes TEXT NOT NULL) STRICT;
         INSERT INTO follows VALUES (5, 'debian', '');
         INSERT INTO publications VALUES (3500000, 990, '[]');
         INSERT INTO usage VALUES (1000, 'run', 3);
         PRAGMA user_version = 1;",
    )?;
    drop(connection);
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.usage().all_time(), 3);
    assert_eq!(store.usage().since(), Some(1000));
    assert_eq!(store.told(5), 3_500_000, "never told twice");
    store.count("run", 1001);
    store.close();
    let store = Store::open(&path, 1001)?;
    assert_eq!(store.usage().all_time(), 4, "taken over once");
    store.close();
    let version: i64 =
        rusqlite::Connection::open(&path)?
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 1);
    Ok(())
}

#[test]
fn a_busy_disk_loses_nothing() -> Checked {
    let path = fresh("busy")?;
    let store = Store::open(&path, 1000)?;
    store.follow(&Follow {
        member: 7,
        system: "debian".to_owned(),
        arch: None,
    });
    std::thread::sleep(std::time::Duration::from_millis(900));
    let other = rusqlite::Connection::open(&path)?;
    other.execute_batch("BEGIN IMMEDIATE")?;
    store.unfollow(7, None);
    store.count("run", 1000);
    std::thread::sleep(std::time::Duration::from_secs(7));
    assert!(store.is_failing() && store.is_writing());
    other.execute_batch("ROLLBACK")?;
    drop(other);
    store.close();
    assert!(!store.is_writing());
    let store = Store::open(&path, 1000)?;
    assert!(store.follows().is_empty());
    assert_eq!(store.usage().all_time(), 1);
    Ok(())
}

#[test]
fn a_refused_write_takes_no_other_with_it() -> Checked {
    let path = fresh("refused")?;
    let store = Store::open(&path, 1000)?;
    let topic = TopicId {
        repository: "Bonk".to_owned(),
        number: u64::MAX,
    };
    for _ in 0..25 {
        store.count("run", 1000);
    }
    store.forget_post(&topic);
    for _ in 0..25 {
        store.count("run", 1000);
    }
    store.close();
    assert_eq!(Store::open(&path, 1000)?.usage().all_time(), 50);
    Ok(())
}

#[test]
fn a_minute_counts_once_and_old_records_leave() -> Checked {
    let path = fresh("tidy")?;
    let store = Store::open(&path, 1000)?;
    for _ in 0..10 {
        store.beat(60_000, true);
    }
    assert_eq!(store.health().availability(60_009), Some(1_000));
    store.note_incident(Incident {
        component: "catalog".to_owned(),
        started: 60_000,
        ended: Some(60_001),
    });
    store.announced("catalog 3600000");
    store.announced("Bonk v1.0.0");
    assert!(store.is_untidy(60_000));
    store.tidy(60_000);
    assert!(!store.is_untidy(60_001) && store.is_untidy(60_000 + 1440));
    store.tidy(60_000 + 60 * 24 * 401);
    assert!(store.health().incidents().is_empty());
    assert!(!store.is_announced("catalog 3600000") && store.is_announced("Bonk v1.0.0"));
    store.close();
    let store = Store::open(&path, 1000)?;
    assert!(store.health().incidents().is_empty());
    assert!(!store.is_announced("catalog 3600000") && store.is_announced("Bonk v1.0.0"));
    assert!(
        store.is_untidy(60_002),
        "a clock that went back is no reason to wait"
    );
    Ok(())
}
