// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

pub const HOURS: usize = 24;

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
        let oldest = hour.saturating_sub(HOURS as u64);
        self.hours.retain(|at, _| *at > oldest);
    }

    #[must_use]
    pub fn last_day(&self, hour: u64) -> [u64; HOURS] {
        let mut day = [0; HOURS];
        for (slot, value) in day.iter_mut().rev().enumerate() {
            let at = hour.checked_sub(slot as u64);
            *value = at.and_then(|at| self.hours.get(&at)).copied().unwrap_or(0);
        }
        day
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
