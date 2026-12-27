// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::script::Refusal;

#[derive(Debug, Clone, Copy)]
pub struct CommandRule {
    pub name: &'static str,
    pub refused: Option<&'static str>,
}

const fn runs(name: &'static str) -> CommandRule {
    CommandRule {
        name,
        refused: None,
    }
}

const fn refused(name: &'static str, reason: &'static str) -> CommandRule {
    CommandRule {
        name,
        refused: Some(reason),
    }
}

const NETWORK: &str = "a simulated machine has no network; `/image` reads the catalog";
const HOST: &str = "it describes the computer it runs on, and this one is simulated";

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
    refused("catalog", NETWORK),
    refused("network", NETWORK),
    refused("capabilities", HOST),
    refused("diagnose", HOST),
    refused("burn", "a simulated machine has no optical drive"),
    refused("serve", "it waits for a program on its standard input"),
    refused("gui", "it opens a window"),
];

const OPTIONS: &[(&str, &str)] = &[
    (
        "--fixture",
        "the machine is chosen with the `machine` option",
    ),
    ("--image", NETWORK),
    ("--catalog-url", NETWORK),
    ("--proxy", NETWORK),
    ("--log-file", "the log is shown with `-v`"),
];

pub(crate) fn check(words: &[String]) -> Result<(), Refusal> {
    for word in words {
        let name = word.split_once('=').map_or(word.as_str(), |(name, _)| name);
        if let Some((_, reason)) = OPTIONS.iter().find(|(option, _)| *option == name) {
            return Err(Refusal::Option {
                option: name.to_owned(),
                reason,
            });
        }
        let word = word.to_ascii_lowercase();
        if word.starts_with("http://") || word.starts_with("https://") {
            return Err(Refusal::Option {
                option: "an address".to_owned(),
                reason: NETWORK,
            });
        }
    }
    let Some(command) = words.iter().find(|word| !word.starts_with('-')) else {
        return if words.is_empty() {
            Err(Refusal::Unavailable {
                command: String::new(),
                reason: "it opens a window",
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
            reason,
        }),
        Some(_) => Ok(()),
    }
}
