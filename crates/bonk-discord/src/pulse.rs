// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::supervisor::{notify, watchdog};

const LIMITS: [(&str, Duration); 6] = [
    ("catalog", Duration::from_secs(20 * 60)),
    ("followers", Duration::from_secs(20 * 60)),
    ("github", Duration::from_secs(90 * 60)),
    ("simulation", Duration::from_secs(20 * 60)),
    ("delivery", Duration::from_secs(20 * 60)),
    ("heartbeat", Duration::from_secs(10 * 60)),
];

pub(crate) struct Pulse(Mutex<[Instant; LIMITS.len()]>);

impl Pulse {
    pub(crate) fn new(now: Instant) -> Arc<Self> {
        Arc::new(Self(Mutex::new([now; LIMITS.len()])))
    }

    pub(crate) fn beat(&self, name: &str) {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for ((known, _), at) in LIMITS.iter().zip(last.iter_mut()) {
            if *known == name {
                *at = Instant::now();
            }
        }
    }

    fn silent(&self, now: Instant) -> Option<&'static str> {
        let last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut known = LIMITS.iter().zip(last.iter());
        known
            .find(|((_, limit), at)| now.saturating_duration_since(**at) > *limit)
            .map(|((name, _), _)| *name)
    }
}

pub(crate) async fn keep_alive(pulse: Arc<Pulse>, writes: impl Fn() -> bool) -> &'static str {
    let Some(period) = watchdog() else {
        return std::future::pending().await;
    };
    loop {
        match pulse.silent(Instant::now()) {
            Some(name) => tracing::error!(name, "a loop is silent: the service restarts"),
            None if !writes() => tracing::error!("the store does not write: the service restarts"),
            None => notify("WATCHDOG=1"),
        }
        tokio::time::sleep(period).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_loop_is_named() {
        let start = Instant::now();
        let pulse = Pulse::new(start);
        assert_eq!(pulse.silent(start), None);
        let later = start + Duration::from_secs(15 * 60);
        assert_eq!(pulse.silent(later), Some("heartbeat"));
        pulse.beat("heartbeat");
        assert_eq!(pulse.silent(start), None);
    }
}
