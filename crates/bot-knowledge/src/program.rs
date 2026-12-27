// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

const PATIENCE: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct ReadError(String);

impl ReadError {
    pub fn new(detail: impl fmt::Display) -> Self {
        Self(detail.to_string())
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReadError {}

#[derive(Debug, Clone)]
pub struct Bonk {
    path: PathBuf,
    home: PathBuf,
}

impl Bonk {
    #[must_use]
    pub fn new(path: &Path, home: &Path) -> Self {
        Self {
            path: path.to_owned(),
            home: home.to_owned(),
        }
    }

    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    pub async fn version(&self) -> Result<String, ReadError> {
        let text = self.output(&["--version"]).await?;
        text.trim()
            .strip_prefix("bonk ")
            .map(str::to_owned)
            .ok_or_else(|| ReadError::new(format!("unexpected version: {text}")))
    }

    pub async fn output(&self, arguments: &[&str]) -> Result<String, ReadError> {
        let command = Command::new(&self.path)
            .args(arguments)
            .env_clear()
            .env("HOME", &self.home)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        let shown = arguments.join(" ");
        let output = tokio::time::timeout(PATIENCE, command)
            .await
            .map_err(|_| ReadError::new(format!("bonk {shown}: no answer")))?
            .map_err(|error| ReadError::new(format!("{}: {error}", self.path.display())))?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(ReadError::new(format!("bonk {shown}: {}", detail.trim())));
        }
        String::from_utf8(output.stdout).map_err(ReadError::new)
    }
}
