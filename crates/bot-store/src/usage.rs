// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

pub(crate) const KEPT_HOURS: u64 = 24 * 90;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    hours: BTreeMap<u64, u64>,
    totals: BTreeMap<String, u64>,
    since: Option<u64>,
}

impl Usage {
    pub(crate) fn restore(
        hours: BTreeMap<u64, u64>,
        totals: BTreeMap<String, u64>,
        since: Option<u64>,
    ) -> Self {
        Self {
            hours,
            totals,
            since,
        }
    }

    pub(crate) fn add(&mut self, command: &str, hour: u64) {
        *self.hours.entry(hour).or_default() += 1;
        *self.totals.entry(command.to_owned()).or_default() += 1;
        self.since.get_or_insert(hour);
        let oldest = hour.saturating_sub(KEPT_HOURS);
        self.hours.retain(|at, _| *at > oldest);
    }

    #[must_use]
    pub fn series(&self, hour: u64, slots: usize, width: u64) -> Vec<u64> {
        let last = hour / width;
        let mut series = vec![0; slots];
        for (age, value) in (0..).zip(series.iter_mut().rev()) {
            let Some(slot) = last.checked_sub(age) else {
                break;
            };
            let hours = slot * width..(slot + 1) * width;
            *value = self.hours.range(hours).map(|(_, runs)| runs).sum();
        }
        series
    }

    #[must_use]
    pub fn totals(&self) -> &BTreeMap<String, u64> {
        &self.totals
    }

    #[must_use]
    pub fn all_time(&self) -> u64 {
        self.totals.values().sum()
    }

    #[must_use]
    pub fn since(&self) -> Option<u64> {
        self.since
    }
}
