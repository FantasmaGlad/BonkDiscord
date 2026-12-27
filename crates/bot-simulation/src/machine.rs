// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::capture::{self, Facts};

#[derive(Debug, Clone)]
pub struct Machine {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub system: String,
    pub capture: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineFile {
    title: String,
    summary: String,
    facts: Facts,
}

#[derive(Debug, Clone)]
pub struct Machines(Vec<Machine>);

#[derive(Debug)]
pub struct LoadError {
    path: PathBuf,
    detail: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.detail)
    }
}

impl std::error::Error for LoadError {}

fn failed(path: &Path, detail: impl fmt::Display) -> LoadError {
    LoadError {
        path: path.to_owned(),
        detail: detail.to_string(),
    }
}

impl Machines {
    pub fn load(root: &Path) -> Result<Self, LoadError> {
        let mut machines = Vec::new();
        for system in sorted(root)? {
            if !system.is_dir() {
                return Err(failed(&system, "one folder per system is expected"));
            }
            for file in sorted(&system)? {
                machines.push(read(&file, &name_of(&system)?)?);
            }
        }
        if machines.is_empty() {
            return Err(failed(root, "no machine"));
        }
        Ok(Self(machines))
    }

    #[must_use]
    pub fn all(&self) -> &[Machine] {
        &self.0
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Machine> {
        self.0.iter().find(|machine| machine.id == id)
    }
}

fn sorted(dir: &Path) -> Result<Vec<PathBuf>, LoadError> {
    let entries = fs::read_dir(dir).map_err(|error| failed(dir, error))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| failed(dir, error))?;
    paths.sort();
    Ok(paths)
}

fn name_of(path: &Path) -> Result<String, LoadError> {
    path.file_stem()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| failed(path, "unreadable name"))
}

fn read(path: &Path, system: &str) -> Result<Machine, LoadError> {
    let text = fs::read_to_string(path).map_err(|error| failed(path, error))?;
    let file: MachineFile = toml::from_str(&text).map_err(|error| failed(path, error))?;
    let capture = capture::render(system, &file.facts).map_err(|error| failed(path, error))?;
    Ok(Machine {
        id: format!("{system}-{}", name_of(path)?),
        title: file.title,
        summary: file.summary,
        system: system.to_owned(),
        capture,
    })
}
