// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const BURST: u32 = 5;
const REFILL: Duration = Duration::from_secs(6);
const TRACKED: usize = 10_000;

#[derive(Default)]
pub(crate) struct Limiter(Mutex<HashMap<u64, Instant>>);

impl Limiter {
    pub(crate) fn admit(&self, member: u64, now: Instant) -> Result<(), Duration> {
        let mut busy_until = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if busy_until.len() >= TRACKED {
            busy_until.retain(|_, until| *until > now);
        }
        let until = busy_until.entry(member).or_insert(now);
        let start = (*until).max(now);
        let allowance = REFILL * (BURST - 1);
        if start > now + allowance {
            return Err(start - now - allowance);
        }
        *until = start + REFILL;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_passes_then_waits() {
        let limiter = Limiter::default();
        let now = Instant::now();
        for _ in 0..BURST {
            assert_eq!(limiter.admit(1, now), Ok(()));
        }
        assert_eq!(limiter.admit(1, now), Err(REFILL));
        assert_eq!(limiter.admit(2, now), Ok(()));
        assert_eq!(limiter.admit(1, now + REFILL), Ok(()));
        assert!(limiter.admit(1, now + REFILL).is_err());
    }
}
