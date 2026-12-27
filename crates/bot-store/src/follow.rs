// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::Store;
use crate::tables::{FollowWrite, Write};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follow {
    pub member: u64,
    pub system: String,
    pub arch: Option<String>,
}

impl Store {
    #[must_use]
    pub fn follows(&self) -> Vec<Follow> {
        self.state().follows.clone()
    }

    #[must_use]
    pub fn followed_by(&self, member: u64) -> Vec<Follow> {
        let state = self.state();
        let own = state.follows.iter().filter(|known| known.member == member);
        own.cloned().collect()
    }

    pub fn follow(&self, follow: &Follow) {
        let mut state = self.state();
        if !state.follows.contains(follow) {
            state.follows.push(follow.clone());
            self.write(Write::Follow(FollowWrite::Start(follow.clone())));
        }
    }

    #[must_use]
    pub fn told(&self, member: u64) -> u64 {
        self.state().told.get(&member).copied().unwrap_or_default()
    }

    pub fn mark_told(&self, member: u64, sequence: u64) {
        let mut state = self.state();
        if state.follows.iter().any(|known| known.member == member) {
            state.told.insert(member, sequence);
            self.write(Write::Follow(FollowWrite::Told { member, sequence }));
        }
    }

    #[must_use]
    pub fn language(&self, member: u64) -> Option<String> {
        self.state().speech.get(&member).cloned()
    }

    pub fn speak(&self, member: u64, language: &str) {
        let mut state = self.state();
        if state.follows.iter().any(|known| known.member == member) {
            state.speech.insert(member, language.to_owned());
            let language = language.to_owned();
            self.write(Write::Follow(FollowWrite::Speak { member, language }));
        }
    }

    pub fn unfollow(&self, member: u64, system: Option<&str>) -> usize {
        let mut state = self.state();
        let before = state.follows.len();
        state.follows.retain(|known| {
            known.member != member || system.is_some_and(|system| known.system != system)
        });
        if state.follows.iter().all(|known| known.member != member) {
            state.told.remove(&member);
            state.speech.remove(&member);
        }
        self.write(Write::Follow(FollowWrite::Stop {
            member,
            system: system.map(str::to_owned),
        }));
        before - state.follows.len()
    }
}
