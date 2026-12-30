// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;

use bot_simulation::{Ending, Outcome, Refusal, Script, SimulatorError};

use crate::Site;

pub(crate) const EVERY_DISK: &str = "bonk list --all";

#[derive(Debug)]
pub(crate) struct Played {
    pub(crate) transcript: String,
    pub(crate) ending: Ending,
}

#[derive(Debug)]
pub(crate) enum Unplayed {
    Refused(Refusal),
    Silent(SimulatorError),
}

impl fmt::Display for Unplayed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Silent(error) => error.fmt(f),
        }
    }
}

impl From<&Outcome> for Played {
    fn from(outcome: &Outcome) -> Self {
        Self {
            transcript: outcome.transcript().trim_end().to_owned(),
            ending: outcome.ending(),
        }
    }
}

impl Played {
    pub(crate) fn finished(self) -> Option<Self> {
        (self.ending != Ending::Time).then_some(self)
    }
}

async fn attempt(site: &Site, machine: &str, run: &str) -> Result<Played, Unplayed> {
    let script = Script::parse(run).map_err(Unplayed::Refused)?;
    match site.bot.simulator.run(machine, &script).await {
        Ok(outcome) => Ok(Played::from(&*outcome)),
        Err(SimulatorError::TimedOut(outcome)) => Ok(Played::from(&*outcome)),
        Err(error) => Err(Unplayed::Silent(error)),
    }
}

pub(crate) async fn play(site: &Site, machine: &str, run: &str) -> Result<Played, Unplayed> {
    let played = attempt(site, machine, run).await;
    if let Err(error) = &played {
        tracing::error!(%error, machine, run, "an example does not run");
    }
    played
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_example_cut_by_the_time_limit_is_not_finished() {
        let outcome = |timed_out| Outcome {
            steps: Vec::new(),
            timed_out,
        };
        assert!(Played::from(&outcome(true)).finished().is_none());
        assert!(Played::from(&outcome(false)).finished().is_some());
    }
}
