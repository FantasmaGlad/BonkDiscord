// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::PathBuf;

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

#[test]
fn a_delivery_waits_through_a_restart_and_never_starts_twice() -> Checked {
    let path = fresh("restart")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    store.set_server_language(7, "fr");
    let id = store.save_subscription(subscription(7, 70));
    let other = store.save_subscription(subscription(7, 71));
    assert!(store.enqueue("catalog 5", id, NOW) && store.enqueue("catalog 5", other, NOW));
    store.settle("catalog 5", id, NOW);
    store.postpone("catalog 5", other, NOW + 400);
    store.close();
    let store = Store::open(&path, 1000)?;
    assert_eq!(store.server_language(7).as_deref(), Some("fr"));
    assert!(!store.enqueue("catalog 5", id, NOW) && !store.enqueue("catalog 5", other, NOW));
    assert!(store.due(NOW + 399, 9).is_empty());
    let due = store.due(NOW + 400, 9);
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
        store.save_subscription(subscription(server, server * 10));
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
    let id = store.save_subscription(subscription(7, 70));
    let stale = store.subscription(id).ok_or("nothing is saved")?;
    store.remove_subscription(7, id);
    assert_eq!(store.save_subscription(subscription(8, 80)), id);
    store.remove_subscription(7, id);
    assert_ne!(store.save_subscription(stale), id);
    let other = store.subscriptions(8);
    assert_eq!((other.len(), other[0].channel), (1, 80));
    store.note_refusal(99, 3, Some("access"));
    assert!(store.subscription(99).is_none());
    Ok(())
}

#[test]
fn an_erased_server_leaves_nothing() -> Checked {
    let path = fresh("erased")?.join("bot.sqlite");
    let store = Store::open(&path, 1000)?;
    store.set_server_language(7, "en");
    let id = store.save_subscription(subscription(7, 70));
    store.enqueue("catalog 5", id, 1);
    store.erase_server(7);
    assert_eq!((store.waiting(), store.due(9, 9).len()), (0, 0));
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
