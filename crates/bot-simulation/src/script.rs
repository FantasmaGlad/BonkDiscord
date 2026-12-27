// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;

use crate::policy;

const MAX_LINES: usize = 6;
const MAX_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Script {
    lines: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    TooLong,
    TooManyLines,
    Shell(char),
    OpenQuote,
    Control,
    Command(String),
    Option {
        option: String,
        reason: &'static str,
    },
    Unavailable {
        command: String,
        reason: &'static str,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "No command to run. Example: `bonk list --all`."),
            Self::TooLong => write!(f, "A script holds {MAX_CHARS} characters at most."),
            Self::TooManyLines => write!(f, "A script holds {MAX_LINES} commands at most."),
            Self::Shell(found) => write!(
                f,
                "`{found}` belongs to a shell. Only `bonk` commands run here, one per line."
            ),
            Self::OpenQuote => write!(f, "A quote is not closed."),
            Self::Control => write!(f, "A control character is not accepted."),
            Self::Command(name) => write!(f, "`{name}` is not a `bonk` command that runs here."),
            Self::Option { option, reason } => write!(f, "`{option}` is not accepted: {reason}."),
            Self::Unavailable { command, reason } => {
                write!(f, "`bonk {command}` does not run here: {reason}.")
            }
        }
    }
}

impl std::error::Error for Refusal {}

impl Script {
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        if text.chars().count() > MAX_CHARS {
            return Err(Refusal::TooLong);
        }
        let mut lines = Vec::new();
        for line in unfenced(text).lines() {
            if line.chars().any(|c| c.is_control() && c != '\t') {
                return Err(Refusal::Control);
            }
            let words = without_program(split(line)?);
            let Some(words) = words else { continue };
            policy::check(&words)?;
            lines.push(words);
        }
        match lines.len() {
            0 => Err(Refusal::Empty),
            1..=MAX_LINES => Ok(Self { lines }),
            _ => Err(Refusal::TooManyLines),
        }
    }

    #[must_use]
    pub fn lines(&self) -> &[Vec<String>] {
        &self.lines
    }

    #[must_use]
    pub fn first_command(&self) -> &str {
        self.lines
            .first()
            .and_then(|line| line.iter().find(|word| !word.starts_with('-')))
            .map_or("help", String::as_str)
    }

    #[must_use]
    pub fn shown(line: &[String]) -> String {
        let quoted = line.iter().map(|word| {
            if word.is_empty() || word.contains(char::is_whitespace) {
                format!("'{word}'")
            } else {
                word.clone()
            }
        });
        std::iter::once("bonk".to_owned())
            .chain(quoted)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn unfenced(text: &str) -> &str {
    let Some((_, rest)) = text.split_once("```") else {
        return text.trim().trim_matches('`');
    };
    let body = rest.split_once("```").map_or(rest, |(body, _)| body);
    match body.split_once('\n') {
        Some((language, code))
            if language.chars().all(|c| c.is_ascii_alphanumeric()) && language != "bonk" =>
        {
            code
        }
        _ => body,
    }
}

fn without_program(mut words: Vec<String>) -> Option<Vec<String>> {
    while words
        .first()
        .is_some_and(|word| matches!(word.as_str(), "$" | "#" | ">" | "sudo" | "doas"))
    {
        words.remove(0);
    }
    let first = words.first()?;
    if matches!(first.as_str(), "bonk" | "bonk.exe" | "./bonk") {
        words.remove(0);
    }
    Some(words)
}

fn split(line: &str) -> Result<Vec<String>, Refusal> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '|' | ';' | '&' | '<' | '`') => return Err(Refusal::Shell(c)),
            (None, '$' | '>') if word.is_some() || !words.is_empty() => {
                return Err(Refusal::Shell(c));
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err(Refusal::OpenQuote);
    }
    words.extend(word);
    Ok(words)
}
