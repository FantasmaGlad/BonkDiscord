// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use bot_runner::{Job, Limits, Step};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};

use crate::machine::{Machine, Machines};

const LIMITS: Limits = Limits {
    cpu_seconds: 3,
    memory_bytes: 512 << 20,
    file_bytes: 64 << 30,
    output_bytes: 32 << 10,
};
const WALL_CLOCK: Duration = Duration::from_secs(5);
const WORK_BYTES: &str = "67108864";
const SILENT: &str = "silent";
const SILENT_SOURCES: [&str; 2] = ["/proc/self/mountinfo", "/proc/swaps"];
const TEMPORARY_BYTES: &str = "16777216";

const ISOLATION: &[&str] = &[
    "--unshare-all",
    "--unshare-user",
    "--disable-userns",
    "--die-with-parent",
    "--new-session",
    "--clearenv",
    "--cap-drop",
    "ALL",
    "--uid",
    "1000",
    "--gid",
    "1000",
    "--hostname",
    "simulated",
    "--setenv",
    "HOME",
    "/work",
    "--setenv",
    "NO_COLOR",
    "1",
    "--dev",
    "/dev",
    "--size",
    TEMPORARY_BYTES,
    "--tmpfs",
    "/tmp",
    "--size",
    WORK_BYTES,
    "--tmpfs",
    "/work",
    "--dir",
    "/sys/block",
    "--dir",
    "/run/udev/data",
    "--chdir",
    "/work",
];

#[derive(Debug)]
pub enum SandboxError {
    Start(io::Error),
    Failed(String),
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "the sandbox does not start: {error}"),
            Self::Failed(detail) => write!(f, "the sandbox failed: {detail}"),
        }
    }
}

impl std::error::Error for SandboxError {}

impl From<io::Error> for SandboxError {
    fn from(error: io::Error) -> Self {
        Self::Start(error)
    }
}

#[derive(Debug, Clone)]
pub struct Sandbox {
    bonk: PathBuf,
    runner: PathBuf,
    captures: PathBuf,
    samples: Vec<(PathBuf, String)>,
}

pub(crate) struct Run {
    pub(crate) steps: Vec<Step>,
    pub(crate) timed_out: bool,
}

impl Sandbox {
    pub fn prepare(
        bonk: &Path,
        runner: &Path,
        samples: &Path,
        captures: &Path,
        machines: &Machines,
    ) -> io::Result<Self> {
        fs::create_dir_all(captures)?;
        for machine in machines.all() {
            fs::write(capture_path(captures, machine), &machine.capture)?;
        }
        fs::write(captures.join(SILENT), "")?;
        let mut files = Vec::new();
        for entry in fs::read_dir(samples)? {
            let path = fs::canonicalize(entry?.path())?;
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                files.push((path.clone(), name.to_owned()));
            }
        }
        files.sort_by(|a, b| a.1.cmp(&b.1));
        Ok(Self {
            bonk: fs::canonicalize(bonk)?,
            runner: fs::canonicalize(runner)?,
            captures: fs::canonicalize(captures)?,
            samples: files,
        })
    }

    pub fn sample_names(&self) -> impl Iterator<Item = &str> {
        self.samples.iter().map(|(_, name)| name.as_str())
    }

    fn arguments(&self, machine: Option<&Machine>) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = ISOLATION.iter().map(OsString::from).collect();
        let mut bind = |from: &Path, to: String| {
            arguments.extend(["--ro-bind".into(), from.into(), to.into()]);
        };
        bind(&self.bonk, "/app/bonk".to_owned());
        bind(&self.runner, "/app/runner".to_owned());
        for source in SILENT_SOURCES {
            bind(&self.captures.join(SILENT), source.to_owned());
        }
        if let Some(machine) = machine {
            bind(
                &capture_path(&self.captures, machine),
                "/app/machine.json".to_owned(),
            );
        }
        for (path, name) in &self.samples {
            bind(path, format!("/work/{name}"));
        }
        arguments.extend(["--".into(), "/app/runner".into()]);
        arguments
    }

    pub(crate) async fn run(
        &self,
        machine: Option<&Machine>,
        lines: &[Vec<String>],
    ) -> Result<Run, SandboxError> {
        let prefix = if machine.is_some() {
            vec!["--fixture".to_owned(), "/app/machine.json".to_owned()]
        } else {
            Vec::new()
        };
        let job = Job {
            program: "/app/bonk".to_owned(),
            prefix,
            lines: lines.to_vec(),
            limits: LIMITS,
        };
        let job = serde_json::to_vec(&job).map_err(|e| SandboxError::Failed(e.to_string()))?;
        let mut child = Command::new("bwrap")
            .args(self.arguments(machine))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&job).await?;
        }
        let mut steps = Vec::new();
        let finished = tokio::time::timeout(WALL_CLOCK, collect(&mut child, &mut steps)).await;
        match finished {
            Ok(result) => {
                result?;
                conclude(child, steps).await
            }
            Err(_) => {
                child.kill().await?;
                Ok(Run {
                    steps,
                    timed_out: true,
                })
            }
        }
    }
}

fn capture_path(root: &Path, machine: &Machine) -> PathBuf {
    root.join(format!("{}.json", machine.id))
}

async fn collect(child: &mut Child, steps: &mut Vec<Step>) -> Result<(), SandboxError> {
    let Some(stdout) = child.stdout.take() else {
        return Ok(());
    };
    let mut lines = BufReader::new(stdout).lines();
    while let Some(line) = lines.next_line().await? {
        let step = serde_json::from_str(&line).map_err(|e| SandboxError::Failed(e.to_string()))?;
        steps.push(step);
    }
    Ok(())
}

async fn conclude(child: Child, steps: Vec<Step>) -> Result<Run, SandboxError> {
    let output = child.wait_with_output().await?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(SandboxError::Failed(detail.trim().to_owned()));
    }
    Ok(Run {
        steps,
        timed_out: false,
    })
}
