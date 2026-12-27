// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;
use serde_json::Value;

use crate::codes::{Codes, ErrorCode};
use crate::program::ReadError;

const MAX_DISKS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskLine {
    pub path: String,
    pub model: String,
    pub size_bytes: u64,
    pub bus: String,
    pub verdict: String,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub version: String,
    pub system: String,
    pub disks: Vec<DiskLine>,
    pub hidden: usize,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct Document {
    bonk: Program,
    system: System,
    enumeration: Enumeration,
}

#[derive(Deserialize)]
struct Program {
    version: String,
}

#[derive(Deserialize)]
struct System {
    os: String,
    arch: String,
    #[serde(default)]
    kernel: Option<String>,
}

#[derive(Deserialize)]
struct Enumeration {
    #[serde(default)]
    disks: Vec<Disk>,
    #[serde(default)]
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Disk {
    path: String,
    model: String,
    size_bytes: u64,
    bus: String,
    eligibility: Eligibility,
}

#[derive(Deserialize)]
struct Eligibility {
    verdict: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    reasons: Vec<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    reason: String,
}

impl Report {
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        let document: Document = serde_json::from_str(text)
            .map_err(|_| ReadError::new("this file is not a report of `bonk diagnose`"))?;
        let shown: Vec<&Disk> = document
            .enumeration
            .disks
            .iter()
            .filter(|disk| disk.bus != "virtual")
            .collect();
        let System { os, arch, kernel } = document.system;
        Ok(Self {
            version: document.bonk.version,
            system: [Some(os), Some(arch), kernel]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" "),
            hidden: document.enumeration.disks.len() - shown.len().min(MAX_DISKS),
            disks: shown.into_iter().take(MAX_DISKS).map(line).collect(),
            error: document.enumeration.error.map(|error| match error {
                Value::String(text) => text,
                other => other.to_string(),
            }),
        })
    }

    #[must_use]
    pub fn codes<'a>(&self, codes: &'a Codes) -> Vec<&'a ErrorCode> {
        self.error
            .as_deref()
            .map(|error| codes.named_in(error))
            .unwrap_or_default()
    }
}

fn line(disk: &Disk) -> DiskLine {
    let Eligibility {
        verdict,
        reason,
        reasons,
    } = &disk.eligibility;
    let mut why: Vec<&str> = reason.as_deref().into_iter().collect();
    for found in reasons {
        if !why.contains(&found.reason.as_str()) {
            why.push(&found.reason);
        }
    }
    let why = why.join(", ").replace('_', " ");
    DiskLine {
        path: disk.path.clone(),
        model: disk.model.clone(),
        size_bytes: disk.size_bytes,
        bus: disk.bus.clone(),
        verdict: if why.is_empty() {
            verdict.clone()
        } else {
            format!("{verdict}: {why}")
        },
    }
}
