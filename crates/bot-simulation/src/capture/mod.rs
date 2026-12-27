// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod linux;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) use linux::LinuxFacts;

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Facts {
    Linux(LinuxFacts),
    Raw(Value),
}

#[derive(Serialize)]
struct Capture {
    reads: Vec<Read>,
}

#[derive(Serialize)]
struct Read {
    path: String,
    kind: &'static str,
    ok: bool,
    bytes: usize,
    error: Option<String>,
    micros: u64,
    content: String,
}

impl Read {
    fn new(kind: &'static str, path: impl Into<String>, content: impl Into<String>) -> Self {
        let content = content.into();
        Self {
            path: path.into(),
            kind,
            ok: true,
            bytes: content.len(),
            error: None,
            micros: 1,
            content,
        }
    }
}

pub(crate) fn render(system: &str, facts: &Facts) -> Result<String, String> {
    let reads = match (system, facts) {
        ("linux", Facts::Linux(facts)) => linux::reads(facts),
        ("windows" | "macos" | "freebsd", Facts::Raw(facts)) => {
            let content = serde_json::to_string(facts).map_err(|error| error.to_string())?;
            vec![Read::new("file", format!("{system}:facts"), content)]
        }
        _ => return Err(format!("these facts do not describe a {system} machine")),
    };
    serde_json::to_string(&Capture { reads }).map_err(|error| error.to_string())
}
