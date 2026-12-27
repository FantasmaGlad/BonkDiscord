// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

pub(crate) const KEPT_HOURS: u64 = 24 * 90;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    hours: BTreeMap<u64, u64>,
    commands: BTreeMap<String, u64>,
    total: u64,
}

impl Usage {
    pub(crate) fn restore(&mut self, command: String, hour: u64, runs: u64) {
        *self.hours.entry(hour).or_default() += runs;
        *self.commands.entry(command).or_default() += runs;
        self.total += runs;
    }

    pub(crate) fn add(&mut self, command: &str, hour: u64) {
        self.restore(command.to_owned(), hour, 1);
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
    pub fn commands(&self) -> &BTreeMap<String, u64> {
        &self.commands
    }

    #[must_use]
    pub fn total(&self) -> u64 {
        self.total
    }
}
