// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::{self, Write as _};
use std::sync::Arc;
use std::time::Instant;

use bot_runner::Step;
use tokio::sync::Semaphore;

use crate::cache::Cache;
use crate::machine::{Machine, Machines};
use crate::sandbox::{Sandbox, SandboxError};
use crate::script::Script;

#[derive(Debug, Clone, Copy)]
pub struct Capacity {
    pub parallel: usize,
    pub waiting: usize,
    pub cached: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Time,
    Output,
    Resource,
    Exit(i32),
}

impl Ending {
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Output => "output",
            Self::Resource => "resource",
            Self::Exit(_) => "exit",
        }
    }

    #[must_use]
    pub fn exit_code(self) -> Option<i32> {
        match self {
            Self::Exit(code) => Some(code),
            Self::Time | Self::Output | Self::Resource => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub steps: Vec<(String, Step)>,
    pub timed_out: bool,
}

impl Outcome {
    #[must_use]
    pub fn works(&self) -> bool {
        !self.timed_out && self.steps.iter().all(|(_, step)| step.code == Some(0))
    }

    #[must_use]
    pub fn transcript(&self) -> String {
        let mut shown = String::new();
        for (command, step) in &self.steps {
            let _ = writeln!(shown, "$ {command}\n{}", step.output.trim_end());
        }
        shown
    }

    #[must_use]
    pub fn ending(&self) -> Ending {
        match self.steps.last() {
            _ if self.timed_out => Ending::Time,
            Some((_, step)) if step.truncated => Ending::Output,
            Some((
                _,
                Step {
                    code: Some(code), ..
                },
            )) => Ending::Exit(*code),
            _ => Ending::Resource,
        }
    }
}

#[derive(Debug)]
pub enum SimulatorError {
    Busy,
    UnknownMachine(String),
    TimedOut(Box<Outcome>),
    Sandbox(SandboxError),
}

impl fmt::Display for SimulatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => write!(f, "too many simulations are waiting"),
            Self::UnknownMachine(id) => write!(f, "unknown machine: {id}"),
            Self::TimedOut(_) => write!(f, "the time limit is reached"),
            Self::Sandbox(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SimulatorError {}

type Key = (String, Script);

pub struct Simulator {
    machines: Machines,
    sandbox: Sandbox,
    slots: Semaphore,
    queue: Semaphore,
    cache: Cache<Key, Arc<Outcome>>,
}

impl Simulator {
    #[must_use]
    pub fn new(machines: Machines, sandbox: Sandbox, capacity: Capacity) -> Self {
        Self {
            machines,
            sandbox,
            slots: Semaphore::new(capacity.parallel),
            queue: Semaphore::new(capacity.parallel + capacity.waiting),
            cache: Cache::new(capacity.cached),
        }
    }

    #[must_use]
    pub fn machines(&self) -> &Machines {
        &self.machines
    }

    #[must_use]
    pub fn sandbox(&self) -> &Sandbox {
        &self.sandbox
    }

    #[must_use]
    pub fn is_cached(&self, machine: &str, script: &Script) -> bool {
        self.cache
            .ready(&(machine.to_owned(), script.clone()))
            .is_some()
    }

    pub async fn run(
        &self,
        machine: &str,
        script: &Script,
    ) -> Result<Arc<Outcome>, SimulatorError> {
        let machine = self.named(machine)?;
        let key = (machine.id.clone(), script.clone());
        let cell = self.cache.cell(&key);
        cell.get_or_try_init(|| self.execute(machine, script))
            .await
            .cloned()
    }

    pub async fn probe(
        &self,
        machine: &str,
        script: &Script,
    ) -> Result<Arc<Outcome>, SimulatorError> {
        self.execute(self.named(machine)?, script).await
    }

    fn named(&self, id: &str) -> Result<&Machine, SimulatorError> {
        let found = self.machines.find(id);
        found.ok_or_else(|| SimulatorError::UnknownMachine(id.to_owned()))
    }

    async fn execute(
        &self,
        machine: &Machine,
        script: &Script,
    ) -> Result<Arc<Outcome>, SimulatorError> {
        let _waiting = self.queue.try_acquire().map_err(|_| SimulatorError::Busy)?;
        let _slot = self
            .slots
            .acquire()
            .await
            .map_err(|_| SimulatorError::Busy)?;
        let started = Instant::now();
        let run = self
            .sandbox
            .run(machine, script.lines())
            .await
            .map_err(SimulatorError::Sandbox)?;
        tracing::debug!(
            command = script.first_command(),
            millis = started.elapsed().as_millis(),
            "simulation done"
        );
        let shown = script.lines().iter().map(|line| Script::shown(line));
        let outcome = Outcome {
            steps: shown.zip(run.steps).collect(),
            timed_out: run.timed_out,
        };
        if outcome.timed_out {
            return Err(SimulatorError::TimedOut(Box::new(outcome)));
        }
        Ok(Arc::new(outcome))
    }
}
