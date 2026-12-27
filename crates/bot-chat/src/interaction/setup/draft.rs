// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use bot_store::Subscription;

use crate::ask::Ask;

const KEPT: Duration = Duration::from_secs(3600);
const MAX: usize = 1000;

type Key = (u64, u64);

#[derive(Default)]
pub(crate) struct Drafts(Mutex<HashMap<Key, (Instant, Subscription)>>);

fn key(ask: &Ask) -> Key {
    (ask.server.unwrap_or_default(), ask.member)
}

impl Drafts {
    pub(super) fn read(&self, ask: &Ask) -> Option<Subscription> {
        let drafts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (at, draft) = drafts.get(&key(ask))?;
        (at.elapsed() < KEPT).then(|| draft.clone())
    }

    pub(super) fn keep(&self, ask: &Ask, draft: Subscription) {
        let mut drafts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if drafts.len() >= MAX {
            drafts.retain(|_, (at, _)| at.elapsed() < KEPT);
        }
        if drafts.len() < MAX || drafts.contains_key(&key(ask)) {
            drafts.insert(key(ask), (Instant::now(), draft));
        }
    }

    pub(super) fn drop(&self, ask: &Ask) {
        let mut drafts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        drafts.remove(&key(ask));
    }
}
