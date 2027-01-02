// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use bot_chat::Settings;
use serde::Deserialize;

use crate::Fault;

const PROGRAMS: &str = "usr/lib/bonk-discord";
const DATA: &str = "usr/share/bonk-discord";

#[derive(Debug, Deserialize)]
pub(crate) struct Config {
    pub(crate) listen: SocketAddr,
    pub(crate) public_key: String,
    #[serde(default)]
    pub(crate) paths: Paths,
    pub(crate) discord: Settings,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub(crate) struct Paths {
    pub(crate) programs: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) state: PathBuf,
    pub(crate) runtime: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        let from = |variable: &str, otherwise: &str| {
            std::env::var_os(variable).map_or_else(|| otherwise.into(), PathBuf::from)
        };
        Self {
            programs: Path::new("/").join(PROGRAMS),
            data: Path::new("/").join(DATA),
            state: from("STATE_DIRECTORY", "/var/lib/bonk-discord"),
            runtime: from("RUNTIME_DIRECTORY", "/run/bonk-discord"),
        }
    }
}

impl Paths {
    pub(crate) fn replace(&mut self, tree: Option<PathBuf>, scratch: Option<PathBuf>) {
        if let Some(tree) = tree {
            self.programs = tree.join(PROGRAMS);
            self.data = tree.join(DATA);
        }
        if let Some(scratch) = scratch {
            self.runtime.clone_from(&scratch);
            self.state = scratch;
        }
    }
}

impl Config {
    pub(crate) fn read(path: &Path) -> Result<Self, Fault> {
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let wrong = |error: toml::de::Error| format!("{}: {error}", path.display());
        let document = toml::Deserializer::parse(&text).map_err(wrong)?;
        let config = serde_ignored::deserialize(document, |key| {
            tracing::warn!(%key, "a key of the configuration is not known, and is not used");
        });
        let config: Self = config.map_err(wrong)?;
        config
            .discord
            .check()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(config)
    }

    pub(crate) fn warn_of_what_is_missing(&self) {
        if !self.discord.has_own_address() {
            tracing::warn!("discord.address is not set: the address of the website is used");
        }
    }

    pub(crate) fn addresses(&self) -> String {
        let (listen, address) = (self.listen, self.discord.address());
        format!("local http://{listen}/ping\npublic {address}/ping\n")
    }
}

pub(crate) fn credential(name: &str) -> Result<String, Fault> {
    let folder = std::env::var_os("CREDENTIALS_DIRECTORY")
        .ok_or("CREDENTIALS_DIRECTORY is not set: systemd gives the credentials")?;
    let path = PathBuf::from(folder).join(name);
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    match text.trim() {
        "" => Err(format!("{}: empty", path.display()).into()),
        value => Ok(value.to_owned()),
    }
}
