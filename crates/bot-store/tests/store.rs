// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::PathBuf;

use bot_store::{Post, Store, TopicId};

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
    assert!(!store.has_announced());
    store.count("run", 1000);
    store.count("run", 1000);
    store.count("explain", 999);
    store.save_post(&topic, post);
    assert!(store.announce_once("Bonk v1.0.0"));
    assert!(!store.announce_once("Bonk v1.0.0"));
    store.close();

    let store = Store::open(&path, 1000)?;
    let day = store.usage().last_day(1000);
    assert_eq!((day[23], day[22], day[0]), (2, 1, 0));
    assert_eq!(store.usage().total(), 3);
    assert_eq!(store.post(&topic), Some(post));
    assert!(!store.announce_once("Bonk v1.0.0"));
    store.forget_post(&topic);
    assert!(store.posts().is_empty());
    Ok(())
}

#[test]
fn old_counts_leave_the_day_then_the_database() -> Checked {
    let path = fresh("old")?;
    let store = Store::open(&path, 100)?;
    store.count("run", 100);
    assert_eq!(store.usage().last_day(123)[0], 1);
    assert_eq!(store.usage().last_day(124), [0; 24]);
    store.close();
    assert_eq!(Store::open(&path, 100 + 24 * 91)?.usage().total(), 0);
    Ok(())
}

#[test]
fn a_database_of_a_later_version_is_refused() -> Checked {
    let path = fresh("later")?;
    rusqlite::Connection::open(&path)?.pragma_update(None, "user_version", 99)?;
    assert!(Store::open(&path, 1).is_err());
    Ok(())
}
