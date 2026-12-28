// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const TRACKED: usize = 10_000;

pub struct Aside {
    kept: Duration,
    until: Mutex<HashMap<u64, Instant>>,
}

impl Aside {
    #[must_use]
    pub fn new(kept: Duration) -> Self {
        Self {
            kept,
            until: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Instant>> {
        self.until.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn holds(&self, id: u64, now: Instant) -> bool {
        self.lock().get(&id).is_some_and(|until| *until > now)
    }

    pub fn put(&self, id: u64, now: Instant) {
        let mut until = self.lock();
        if until.len() >= TRACKED {
            until.retain(|_, until| *until > now);
        }
        if until.len() >= TRACKED {
            let next = until.iter().min_by_key(|(_, until)| **until);
            if let Some(next) = next.map(|(id, _)| *id) {
                until.remove(&next);
            }
        }
        until.insert(id, now + self.kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT: Duration = Duration::from_secs(600);

    #[test]
    fn what_is_put_aside_comes_back_in_time() {
        let aside = Aside::new(KEPT);
        let now = Instant::now();
        aside.put(1, now);
        assert!(aside.holds(1, now) && !aside.holds(2, now));
        assert!(!aside.holds(1, now + KEPT));
    }

    #[test]
    fn a_crowd_takes_a_bounded_memory_and_the_oldest_leaves_first() {
        let aside = Aside::new(KEPT);
        let start = Instant::now();
        let mut now = start;
        for id in 0..=TRACKED as u64 {
            now = start + Duration::from_millis(id);
            aside.put(id, now);
        }
        assert_eq!(aside.lock().len(), TRACKED);
        assert!(!aside.holds(0, now) && aside.holds(1, now) && aside.holds(TRACKED as u64, now));
        aside.put(1, now + KEPT);
        assert_eq!(aside.lock().len(), 1);
    }
}
