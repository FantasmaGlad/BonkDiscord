// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

pub(crate) const WINDOW_MINUTES: u64 = 30 * 24 * 60;
const BOUNDS: [u64; 16] = [
    5, 10, 20, 35, 50, 75, 100, 150, 200, 300, 500, 750, 1000, 1500, 2000, 3000,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incident {
    pub component: String,
    pub started: u64,
    pub ended: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Health {
    pub(crate) first: Option<u64>,
    pub(crate) last: Option<u64>,
    pub(crate) minutes: BTreeMap<u64, u64>,
    pub(crate) latency: BTreeMap<(u64, u64), u64>,
    pub(crate) incidents: Vec<Incident>,
}

pub(crate) fn bound(millis: u64) -> u64 {
    let mut bounds = BOUNDS.into_iter();
    bounds
        .find(|bound| millis <= *bound)
        .unwrap_or(u64::from(u32::MAX))
}

impl Health {
    pub(crate) fn beat(&mut self, minute: u64, up: bool) -> bool {
        self.first.get_or_insert(minute);
        let new = self.last.is_none_or(|last| minute > last);
        self.last = self.last.max(Some(minute));
        if up && new {
            *self.minutes.entry(minute / 60).or_default() += 1;
        }
        let oldest = minute.saturating_sub(WINDOW_MINUTES) / 60;
        self.minutes.retain(|hour, _| *hour >= oldest);
        self.latency.retain(|(hour, _), _| *hour >= oldest);
        new
    }

    pub(crate) fn note(&mut self, incident: &Incident) {
        let same = |known: &&mut Incident| {
            known.component == incident.component && known.started == incident.started
        };
        match self.incidents.iter_mut().find(same) {
            Some(known) => known.ended = incident.ended,
            None => self.incidents.push(incident.clone()),
        }
    }

    #[must_use]
    pub fn last_beat(&self) -> Option<u64> {
        self.last
    }

    #[must_use]
    pub fn incidents(&self) -> &[Incident] {
        &self.incidents
    }

    #[must_use]
    pub fn open(&self, component: &str) -> Option<&Incident> {
        let mut known = self.incidents.iter();
        known.find(|incident| incident.component == component && incident.ended.is_none())
    }

    #[must_use]
    pub fn availability(&self, minute: u64) -> Option<u64> {
        let start = self.first?.max(minute.saturating_sub(WINDOW_MINUTES));
        let expected = minute.saturating_sub(start) + 1;
        let up: u64 = self.minutes.values().sum();
        Some((up * 10_000 / expected).min(10_000))
    }

    #[must_use]
    pub fn latency(&self, hour: u64, percent: u64) -> Option<u64> {
        let day = (hour.saturating_sub(23), 0)..;
        let mut counts: BTreeMap<u64, u64> = BTreeMap::new();
        for ((_, bound), count) in self.latency.range(day) {
            *counts.entry(*bound).or_default() += count;
        }
        let wanted = (counts.values().sum::<u64>() * percent).div_ceil(100);
        let mut passed = 0;
        counts.into_iter().find_map(|(bound, count)| {
            passed += count;
            (passed >= wanted).then_some(bound)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability_counts_the_minutes_nobody_saw() {
        let mut health = Health::default();
        assert_eq!(health.availability(100), None);
        for minute in 100..150 {
            health.beat(minute, true);
        }
        assert_eq!(health.availability(149), Some(10_000));
        health.beat(199, false);
        assert_eq!(health.availability(199), Some(5_000));
        let later = 199 + WINDOW_MINUTES + 60;
        health.beat(later, true);
        assert_eq!(health.availability(later), Some(0), "the window moved on");
        assert_eq!(health.minutes.len(), 1);
    }

    #[test]
    fn a_percentile_is_the_bound_most_answers_stay_under() {
        let mut health = Health::default();
        assert_eq!(health.latency(10, 50), None);
        health.latency.insert((10, bound(18)), 98);
        health.latency.insert((10, bound(900)), 2);
        assert_eq!(health.latency(10, 50), Some(20));
        assert_eq!(health.latency(10, 99), Some(1000));
        assert_eq!(health.latency(50, 99), None);
    }
}
