// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::PathBuf;
use std::sync::Barrier;

use bot_store::{Store, Subscription};

type Checked = Result<(), Box<dyn Error>>;

const DAY: u64 = 24 * 60;
const NOW: u64 = 1000 * 3600;

fn fresh(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("servers-{name}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

fn subscription(server: u64, channel: u64) -> Subscription {
    Subscription {
        server,
        channel,
        topic: "catalog".to_owned(),
        filter: "debian,fedora/aarch64".to_owned(),
        ..Subscription::default()
    }
}

fn any(_: &str) -> bool {
    true
}

#[test]
fn a_delivery_waits_through_a_restart_and_never_starts_twice() -> Checked {
    let path = fresh("restart")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    store.set_server_language(7, "fr");
    let id = store.save_subscription(subscription(7, 70), NOW);
    let other = store.save_subscription(subscription(7, 71), NOW);
    assert!(store.enqueue("catalog 5", id, NOW) && store.enqueue("catalog 5", other, NOW));
    store.settle("catalog 5", id, NOW);
    store.postpone("catalog 5", other, NOW + 400);
    store.close();
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.server_language(7).as_deref(), Some("fr"));
    assert!(!store.enqueue("catalog 5", id, NOW) && !store.enqueue("catalog 5", other, NOW));
    assert!(store.due(NOW + 399, 9, any).is_empty());
    let due = store.due(NOW + 400, 9, any);
    assert_eq!(
        (due.len(), due[0].subscription.id, due[0].tries),
        (1, other, 1)
    );
    assert_eq!(due[0].subscription.filter, "debian,fedora/aarch64");
    Ok(())
}

#[test]
fn a_server_that_left_hears_nothing_and_is_erased_after_thirty_days() -> Checked {
    let path = fresh("left")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    for server in [7, 8] {
        store.set_server_language(server, "en");
        store.save_subscription(subscription(server, server * 10), NOW);
    }
    store.note_presence(7, Some(1000));
    assert_eq!(store.listeners("catalog").len(), 1);
    store.tidy(1000 * 60 + 29 * DAY);
    assert_eq!(store.subscriptions(7).len(), 1);
    store.note_presence(7, None);
    assert_eq!(store.listeners("catalog").len(), 2, "back before the end");
    store.note_presence(7, Some(1000));
    store.tidy(1000 * 60 + 31 * DAY);
    assert!(store.subscriptions(7).is_empty() && store.server_language(7).is_none());
    store.close();
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.known_servers(), [8]);
    assert_eq!(store.listeners("catalog").len(), 1);
    Ok(())
}

#[test]
fn a_freed_number_never_reaches_another_server() -> Checked {
    let path = fresh("freed")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    let id = store.save_subscription(subscription(7, 70), NOW);
    let stale = store.subscription(id).ok_or("nothing is saved")?;
    store.remove_subscription(7, id);
    let next = store.save_subscription(subscription(8, 80), NOW);
    assert!(next > id);
    store.remove_subscription(7, next);
    store.enqueue("catalog 5", next, NOW);
    let mut stolen = stale.clone();
    stolen.id = next;
    assert!(
        store.save_subscription(stale, NOW) > next && store.save_subscription(stolen, NOW) > next
    );
    assert_eq!(store.waiting(), 1, "what another server waits for stays");
    let other = store.subscriptions(8);
    assert_eq!((other.len(), other[0].channel), (1, 80));
    store.note_refusal(99, 3, Some("access"));
    assert!(store.subscription(99).is_none());
    let last = store.save_subscription(subscription(8, 81), NOW);
    store.set_server_language(8, "en");
    store.remove_subscription(8, last);
    store.close();
    let store = Store::open(&path, 1000)?;
    assert!(store.save_subscription(subscription(8, 82), NOW) > last);
    Ok(())
}

#[test]
fn a_database_that_kept_no_number_gives_none_again() -> Checked {
    let path = fresh("numbers")?.join("bot.sqlite");
    let base = rusqlite::Connection::open(&path)?;
    base.execute_batch(
        "CREATE TABLE servers (id INTEGER PRIMARY KEY, language TEXT NOT NULL, left INTEGER) STRICT;
         CREATE TABLE subscriptions (id INTEGER PRIMARY KEY, server INTEGER NOT NULL, topic TEXT NOT NULL,
            channel INTEGER NOT NULL, role INTEGER, filter TEXT NOT NULL, since INTEGER NOT NULL,
            refused INTEGER NOT NULL, paused TEXT) STRICT;
         CREATE TABLE outbox (event TEXT NOT NULL, subscription INTEGER NOT NULL, tries INTEGER NOT NULL,
            next INTEGER NOT NULL, done INTEGER NOT NULL, PRIMARY KEY (event, subscription)) STRICT, WITHOUT ROWID;
         INSERT INTO servers VALUES (7, 'fr', NULL), (8, 'en', 10);
         INSERT INTO subscriptions VALUES (3, 7, 'catalog', 70, NULL, 'debian', 5, 0, NULL),
            (9, 8, 'catalog', 80, NULL, '', 5, 0, NULL);
         INSERT INTO outbox VALUES ('catalog 6', 3, 1, 7, 0);
         PRAGMA user_version = 1;",
    )?;
    drop(base);
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.known_servers(), [7], "the other left long ago");
    assert_eq!(
        store.subscription(3).map(|known| known.filter).as_deref(),
        Some("debian")
    );
    assert_eq!(store.due(7, 9, any).len(), 1);
    let id = store.save_subscription(subscription(7, 71), NOW);
    assert_eq!(id, 10);
    store.remove_subscription(7, id);
    store.close();
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.save_subscription(subscription(7, 72), NOW), 11);
    store.close();
    let version: i64 =
        rusqlite::Connection::open(&path)?
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 1);
    Ok(())
}

#[test]
fn the_database_takes_changes_in_the_order_of_the_memory() -> Checked {
    let path = fresh("order")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    store.set_server_language(7, "en");
    let ids: Vec<u64> = (0..5000)
        .map(|_| store.save_subscription(subscription(7, 70), NOW))
        .collect();
    let turn = Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for id in &ids {
                turn.wait();
                store.note_refusal(*id, 1, None);
            }
        });
        for id in &ids {
            turn.wait();
            store.remove_subscription(7, *id);
        }
    });
    store.close();
    let left = Store::open(&path, 1000)?.subscriptions(7).len();
    assert_eq!(left, 0, "removed, then written again");
    Ok(())
}

#[test]
fn an_erased_server_leaves_nothing() -> Checked {
    let path = fresh("erased")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    store.set_server_language(7, "en");
    let id = store.save_subscription(subscription(7, 70), NOW);
    store.enqueue("catalog 5", id, 1);
    store.erase_server(7);
    assert_eq!((store.waiting(), store.due(9, 9, any).len()), (0, 0));
    store.close();
    let base = rusqlite::Connection::open(&path)?;
    for table in ["servers", "subscriptions", "outbox"] {
        let left: u64 =
            base.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        assert_eq!(left, 0, "{table}");
    }
    Ok(())
}

#[test]
fn a_copy_opens_as_the_database_and_seven_are_kept() -> Checked {
    let folder = fresh("copies")?;
    let store = Store::open(&folder.join("bot.sqlite"), 1000)?;
    store.set_server_language(7, "fr");
    store.count("run", 1000);
    let copies = folder.join("copies");
    std::fs::create_dir(&copies)?;
    for day in 1..=9 {
        store.back_up(&copies, &format!("2026-12-0{day}"));
    }
    store.close();
    let mut kept: Vec<_> = std::fs::read_dir(&copies)?.collect::<Result<_, _>>()?;
    kept.sort_by_key(std::fs::DirEntry::file_name);
    assert_eq!(kept.len(), 7);
    assert_eq!(kept[0].file_name(), "bot-2026-12-03.sqlite");
    let copy = Store::open(&kept[6].path(), 1000)?;
    assert_eq!(copy.server_language(7).as_deref(), Some("fr"));
    assert_eq!(copy.usage().all_time(), 1);
    Ok(())
}
