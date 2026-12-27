// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Serialize;

use crate::program::{Bonk, ReadError};

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub command: String,
    pub summary: String,
    pub help: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Reference {
    pub pages: Vec<Page>,
}

impl Reference {
    pub async fn read(bonk: &Bonk, commands: &[&str]) -> Result<Self, ReadError> {
        let mut pages = Vec::new();
        for command in commands {
            let help = bonk.output(&[command, "--help"]).await?;
            let nested = subcommands(&help);
            pages.push(page(command, help));
            for name in nested {
                let help = bonk.output(&[command, &name, "--help"]).await?;
                pages.push(page(&format!("{command} {name}"), help));
            }
        }
        Ok(Self { pages })
    }

    #[must_use]
    pub fn find(&self, command: &str) -> Option<&Page> {
        self.pages.iter().find(|page| page.command == command)
    }
}

fn page(command: &str, help: String) -> Page {
    Page {
        command: command.to_owned(),
        summary: help.lines().next().unwrap_or_default().to_owned(),
        help,
    }
}

fn subcommands(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| *line != "Commands:")
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_commands_are_read_from_the_help() {
        let help = "Vault\n\nUsage: x\n\nCommands:\n  init  Prepare\n        a disk\n  add   Copy\n  help  Print\n\nOptions:\n  -h\n";
        assert_eq!(subcommands(help), ["init", "add"]);
        assert!(subcommands("List\n\nOptions:\n  -h\n").is_empty());
    }
}
