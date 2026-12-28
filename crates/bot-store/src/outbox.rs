// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

use crate::Store;
use crate::server::{ServerWrite, Subscription};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Delivery {
    pub(crate) tries: u64,
    pub(crate) next: u64,
    pub(crate) done: bool,
}

impl Delivery {
    fn settle(&mut self, now: u64) {
        self.next = now;
        self.done = true;
    }
}

pub(crate) type Outbox = BTreeMap<(String, u64), Delivery>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub event: String,
    pub subscription: Subscription,
    pub tries: u64,
}

impl Store {
    pub fn enqueue(&self, event: &str, subscription: u64, now: u64) -> bool {
        let key = (event.to_owned(), subscription);
        let mut state = self.state();
        if state.servers.outbox.contains_key(&key) {
            return false;
        }
        let delivery = Delivery {
            tries: 0,
            next: now,
            done: false,
        };
        state.servers.outbox.insert(key, delivery);
        self.send(ServerWrite::Queue(event.to_owned(), subscription, delivery));
        true
    }

    #[must_use]
    pub fn due(&self, now: u64, limit: usize, is_ready: impl Fn(&str) -> bool) -> Vec<Due> {
        let state = self.state();
        let waiting = state.servers.outbox.iter();
        let waiting = waiting.filter(|((event, _), delivery)| {
            !delivery.done && delivery.next <= now && is_ready(event)
        });
        waiting
            .filter_map(|((event, id), delivery)| {
                let subscription = state.servers.subscriptions.get(id)?.clone();
                subscription.paused.is_none().then(|| Due {
                    event: event.clone(),
                    subscription,
                    tries: delivery.tries,
                })
            })
            .take(limit)
            .collect()
    }

    pub fn settle(&self, event: &str, subscription: u64, now: u64) {
        self.update(event, subscription, |delivery| delivery.settle(now));
    }

    pub(crate) fn settle_all(&self, outbox: &mut Outbox, subscription: u64, now: u64) {
        for ((event, id), delivery) in outbox {
            if *id == subscription && !delivery.done {
                delivery.settle(now);
                self.send(ServerWrite::Queue(event.clone(), *id, *delivery));
            }
        }
    }

    pub fn postpone(&self, event: &str, subscription: u64, next: u64) {
        self.update(event, subscription, |delivery| {
            delivery.next = next;
            delivery.tries += 1;
        });
    }

    fn update(&self, event: &str, subscription: u64, change: impl FnOnce(&mut Delivery)) {
        let mut state = self.state();
        let key = (event.to_owned(), subscription);
        let Some(delivery) = state.servers.outbox.get_mut(&key) else {
            return;
        };
        change(delivery);
        self.send(ServerWrite::Queue(key.0, subscription, *delivery));
    }

    #[must_use]
    pub fn waiting(&self) -> usize {
        let state = self.state();
        let all = state.servers.outbox.values();
        all.filter(|delivery| !delivery.done).count()
    }
}
