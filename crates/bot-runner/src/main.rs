// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::io::{self, Read, Write};
use std::process::{Command, ExitCode, Stdio};

use bot_runner::{Job, Limits, Step};
use rustix::process::{Resource, Rlimit, setrlimit};

fn main() -> ExitCode {
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bot-runner: {error}");
            ExitCode::FAILURE
        }
    }
}

fn serve() -> io::Result<()> {
    let job: Job = serde_json::from_reader(io::stdin().lock())?;
    confine(job.limits)?;
    let mut out = io::stdout().lock();
    let mut room = job.limits.output_bytes;
    for line in &job.lines {
        let step = run(&job, line, room)?;
        room = room.saturating_sub(step.output.len());
        let failed = step.code != Some(0);
        serde_json::to_writer(&mut out, &step)?;
        out.write_all(b"\n")?;
        out.flush()?;
        if failed {
            break;
        }
    }
    Ok(())
}

fn confine(limits: Limits) -> io::Result<()> {
    let ceilings = [
        (Resource::Cpu, limits.cpu_seconds),
        (Resource::As, limits.memory_bytes),
        (Resource::Fsize, limits.file_bytes),
        (Resource::Core, 0),
    ];
    for (resource, value) in ceilings {
        let limit = Rlimit {
            current: Some(value),
            maximum: Some(value),
        };
        setrlimit(resource, limit)?;
    }
    Ok(())
}

fn run(job: &Job, line: &[String], limit: usize) -> io::Result<Step> {
    let (mut reader, writer) = io::pipe()?;
    let mut child = Command::new(&job.program)
        .args(&job.prefix)
        .args(line)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer)
        .spawn()?;
    let mut bytes = Vec::with_capacity(4096);
    let read = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    reader.by_ref().take(read).read_to_end(&mut bytes)?;
    let truncated = bytes.len() > limit;
    if truncated {
        bytes.truncate(limit);
        child.kill()?;
    }
    drop(reader);
    let status = child.wait()?;
    Ok(Step {
        code: if truncated { None } else { status.code() },
        output: String::from_utf8_lossy(&bytes).into_owned(),
        truncated,
    })
}
