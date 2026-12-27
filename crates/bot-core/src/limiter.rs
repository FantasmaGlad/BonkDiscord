// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const TRACKED: usize = 10_000;
const CROWD: u64 = u64::MAX;

pub struct Limiter {
    allowance: Duration,
    refill: Duration,
    busy_until: Mutex<HashMap<u64, Instant>>,
}

impl Limiter {
    #[must_use]
    pub fn new(burst: u32, refill: Duration) -> Self {
        Self {
            allowance: refill * burst.saturating_sub(1),
            refill,
            busy_until: Mutex::default(),
        }
    }

    pub fn admit(&self, member: u64, now: Instant) -> Result<(), Duration> {
        let mut busy_until = self
            .busy_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if busy_until.len() >= TRACKED {
            busy_until.retain(|_, until| *until > now);
        }
        let member = if busy_until.len() >= TRACKED && !busy_until.contains_key(&member) {
            CROWD
        } else {
            member
        };
        let until = busy_until.entry(member).or_insert(now);
        let start = (*until).max(now);
        if start > now + self.allowance {
            return Err(start - now - self.allowance);
        }
        *until = start + self.refill;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFILL: Duration = Duration::from_secs(6);

    #[test]
    fn a_burst_passes_then_waits() {
        let limiter = Limiter::new(5, REFILL);
        let now = Instant::now();
        for _ in 0..5 {
            assert_eq!(limiter.admit(1, now), Ok(()));
        }
        assert_eq!(limiter.admit(1, now), Err(REFILL));
        assert_eq!(limiter.admit(2, now), Ok(()));
        assert_eq!(limiter.admit(1, now + REFILL), Ok(()));
        assert!(limiter.admit(1, now + REFILL).is_err());
    }

    #[test]
    fn a_crowd_shares_one_allowance_and_takes_no_memory() {
        let limiter = Limiter::new(1, REFILL);
        let now = Instant::now();
        let admitted = (0..50_000).filter(|m| limiter.admit(*m, now).is_ok());
        assert_eq!(admitted.count(), TRACKED + 1);
        let tracked = limiter
            .busy_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert_eq!(tracked.len(), TRACKED + 1);
    }
}
