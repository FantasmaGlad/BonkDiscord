// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_store::Usage;

#[derive(Clone, Copy)]
pub(crate) struct Period {
    pub(crate) id: &'static str,
    pub(crate) hours: u64,
    slots: usize,
}

pub(crate) const PERIODS: [Period; 3] = [
    Period {
        id: "24h",
        hours: 1,
        slots: 24,
    },
    Period {
        id: "7d",
        hours: 6,
        slots: 28,
    },
    Period {
        id: "30d",
        hours: 24,
        slots: 30,
    },
];

impl Period {
    pub(crate) fn series(self, usage: &Usage, hour: u64) -> Vec<u64> {
        usage.series(hour, self.slots, self.hours)
    }
}
