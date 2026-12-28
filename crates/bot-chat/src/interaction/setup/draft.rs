// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bot_store::Subscription;

use crate::ask::Ask;

const KEPT: Duration = Duration::from_secs(3600);
const MAX: usize = 1000;

type Key = (u64, u64);
type Known = HashMap<Key, (Instant, Draft)>;

#[derive(Clone)]
pub(super) struct Draft {
    pub(super) number: u64,
    pub(super) own: Subscription,
}

#[derive(Default)]
pub(crate) struct Drafts(Mutex<Known>);

fn key(ask: &Ask) -> Key {
    (ask.server.unwrap_or_default(), ask.member)
}

fn current(known: &Known, ask: &Ask, number: u64) -> Option<Draft> {
    let (at, draft) = known.get(&key(ask))?;
    (at.elapsed() < KEPT && draft.number == number).then(|| draft.clone())
}

fn insert(known: &mut Known, ask: &Ask, draft: &Draft) {
    if known.len() >= MAX {
        known.retain(|_, (at, _)| at.elapsed() < KEPT);
    }
    if known.len() < MAX || known.contains_key(&key(ask)) {
        known.insert(key(ask), (Instant::now(), draft.clone()));
    }
}

impl Drafts {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn open(&self, ask: &Ask, own: Subscription) -> Draft {
        let draft = Draft {
            number: ask.id,
            own,
        };
        insert(&mut self.lock(), ask, &draft);
        draft
    }

    pub(super) fn read(&self, ask: &Ask, number: u64) -> Option<Draft> {
        current(&self.lock(), ask, number)
    }

    pub(super) fn write(&self, ask: &Ask, draft: &Draft) -> bool {
        let mut known = self.lock();
        let is_current = current(&known, ask, draft.number).is_some();
        if is_current {
            insert(&mut known, ask, draft);
        }
        is_current
    }

    pub(super) fn take(&self, ask: &Ask, number: u64) -> Option<Draft> {
        let mut known = self.lock();
        let draft = current(&known, ask, number)?;
        known.remove(&key(ask));
        Some(draft)
    }

    pub(super) fn put_back(&self, ask: &Ask, draft: &Draft) -> bool {
        let mut known = self.lock();
        let is_free = !known.contains_key(&key(ask));
        if is_free {
            insert(&mut known, ask, draft);
        }
        is_free
    }

    pub(super) fn drop(&self, ask: &Ask) {
        self.lock().remove(&key(ask));
    }
}
