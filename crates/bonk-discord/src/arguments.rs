// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::path::PathBuf;

const CONFIG: &str = "/etc/bonk-discord/config.toml";

pub(crate) enum Action {
    Serve,
    Check,
    Addresses,
    Version,
}

pub(crate) struct Arguments {
    pub(crate) action: Action,
    pub(crate) config: PathBuf,
    pub(crate) tree: Option<PathBuf>,
    pub(crate) scratch: Option<PathBuf>,
}

impl Arguments {
    pub(crate) fn parse(mut words: impl Iterator<Item = String>) -> Option<Self> {
        let action = match words.next()?.as_str() {
            "serve" => Action::Serve,
            "check" => Action::Check,
            "addresses" => Action::Addresses,
            "--version" => Action::Version,
            _ => return None,
        };
        let is_check = matches!(action, Action::Check);
        let mut arguments = Self {
            action,
            config: CONFIG.into(),
            tree: None,
            scratch: None,
        };
        while let Some(option) = words.next() {
            let path = PathBuf::from(words.next()?);
            match option.as_str() {
                "--config" => arguments.config = path,
                "--tree" if is_check => arguments.tree = Some(path),
                "--scratch" if is_check => arguments.scratch = Some(path),
                _ => return None,
            }
        }
        Some(arguments)
    }
}
