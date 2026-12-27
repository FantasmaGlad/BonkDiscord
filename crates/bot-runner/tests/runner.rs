// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::io::Write;
use std::process::{Command, Stdio};

use bot_runner::{Job, Limits, Step};

const LIMITS: Limits = Limits {
    cpu_seconds: 1,
    memory_bytes: 1 << 30,
    file_bytes: 1 << 20,
    output_bytes: 1000,
};

fn play(lines: &[&str]) -> Result<Vec<Step>, Box<dyn Error>> {
    let job = Job {
        program: "/bin/sh".to_owned(),
        prefix: vec!["-c".to_owned()],
        lines: lines.iter().map(|line| vec![(*line).to_owned()]).collect(),
        limits: LIMITS,
    };
    let mut runner = Command::new(env!("CARGO_BIN_EXE_bot-runner"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = runner.stdin.take().ok_or("no input")?;
    input.write_all(&serde_json::to_vec(&job)?)?;
    drop(input);
    let output = runner.wait_with_output()?;
    assert!(output.status.success());
    let steps = String::from_utf8(output.stdout)?;
    Ok(steps
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?)
}

#[test]
fn a_failure_ends_the_script_and_keeps_its_code() -> Result<(), Box<dyn Error>> {
    let steps = play(&["echo one", "echo two >&2; exit 6", "echo three"])?;
    let codes: Vec<Option<i32>> = steps.iter().map(|step| step.code).collect();
    assert_eq!(codes, [Some(0), Some(6)]);
    assert_eq!(
        (steps[0].output.as_str(), steps[1].output.as_str()),
        ("one\n", "two\n")
    );
    Ok(())
}

#[test]
fn a_program_cut_at_the_output_limit_did_not_succeed() -> Result<(), Box<dyn Error>> {
    let steps = play(&["printf %600s", "while :; do echo more; done", "echo never"])?;
    assert_eq!(steps.len(), 2);
    assert!(!steps[0].truncated && steps[1].truncated);
    assert_eq!(steps[1].code, None);
    assert_eq!(steps[0].output.len() + steps[1].output.len(), 1000);
    Ok(())
}

#[test]
fn a_program_that_never_ends_is_stopped() -> Result<(), Box<dyn Error>> {
    let steps = play(&["while :; do :; done"])?;
    assert_eq!((steps.len(), steps[0].code), (1, None));
    Ok(())
}
