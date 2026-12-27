// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::script::Refusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Network,
    Host,
    Optical,
    Serve,
    Window,
    Machine,
    Log,
}

impl Reason {
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Host => "host",
            Self::Optical => "optical",
            Self::Serve => "serve",
            Self::Window => "window",
            Self::Machine => "machine",
            Self::Log => "log",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CommandRule {
    pub name: &'static str,
    pub refused: Option<Reason>,
}

const fn runs(name: &'static str) -> CommandRule {
    CommandRule {
        name,
        refused: None,
    }
}

const fn refused(name: &'static str, reason: Reason) -> CommandRule {
    CommandRule {
        name,
        refused: Some(reason),
    }
}

pub const COMMANDS: &[CommandRule] = &[
    runs("list"),
    runs("info"),
    runs("disk"),
    runs("write"),
    runs("verify"),
    runs("repair-gpt"),
    runs("backup"),
    runs("format"),
    runs("hash"),
    runs("vault"),
    runs("debug"),
    runs("explain"),
    runs("config"),
    runs("cache"),
    runs("schema"),
    runs("completions"),
    runs("help"),
    refused("catalog", Reason::Network),
    refused("network", Reason::Network),
    refused("capabilities", Reason::Host),
    refused("diagnose", Reason::Host),
    refused("burn", Reason::Optical),
    refused("serve", Reason::Serve),
    refused("gui", Reason::Window),
];

const OPTIONS: &[(&str, Reason)] = &[
    ("--fixture", Reason::Machine),
    ("--image", Reason::Network),
    ("--catalog-url", Reason::Network),
    ("--proxy", Reason::Network),
    ("--log-file", Reason::Log),
];

pub(crate) fn check(words: &[String]) -> Result<(), Refusal> {
    for word in words {
        let name = word.split_once('=').map_or(word.as_str(), |(name, _)| name);
        if let Some((_, reason)) = OPTIONS.iter().find(|(option, _)| *option == name) {
            return Err(Refusal::Option {
                option: name.to_owned(),
                reason: *reason,
            });
        }
        let word = word.to_ascii_lowercase();
        if word.starts_with("http://") || word.starts_with("https://") {
            return Err(Refusal::Address);
        }
    }
    let Some(command) = words.iter().find(|word| !word.starts_with('-')) else {
        return if words.is_empty() {
            Err(Refusal::Unavailable {
                command: String::new(),
                reason: Reason::Window,
            })
        } else {
            Ok(())
        };
    };
    match COMMANDS.iter().find(|rule| rule.name == command) {
        None => Err(Refusal::Command(command.clone())),
        Some(CommandRule {
            refused: Some(reason),
            ..
        }) => Err(Refusal::Unavailable {
            command: command.clone(),
            reason: *reason,
        }),
        Some(_) => Ok(()),
    }
}
