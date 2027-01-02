// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::{Deserialize, Serialize};

use crate::program::{Bonk, ReadError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorCode {
    pub code: String,
    pub exit_code: u8,
    pub title: String,
    pub causes: Vec<String>,
    pub remedy: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    High,
    Medium,
    Low,
}

impl Severity {
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Codes {
    codes: Vec<ErrorCode>,
    #[serde(skip)]
    high: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grades {
    high: Vec<String>,
}

const WRONG_USE: u8 = 2;

impl Codes {
    pub async fn read(bonk: &Bonk) -> Result<Self, ReadError> {
        Self::parse(&bonk.output(&["explain", "--json"]).await?)
    }

    pub fn parse(text: &str) -> Result<Self, ReadError> {
        let codes: Self = serde_json::from_str(text).map_err(ReadError::new)?;
        if codes.codes.is_empty() {
            return Err(ReadError::new("no error code"));
        }
        Ok(codes)
    }

    pub fn graded(mut self, text: &str) -> Result<Self, ReadError> {
        let grades: Grades = toml::from_str(text).map_err(ReadError::new)?;
        if let Some(unknown) = grades.high.iter().find(|code| self.find(code).is_none()) {
            return Err(ReadError::new(format!("bonk has no error code {unknown}")));
        }
        self.high = grades.high;
        Ok(self)
    }

    #[must_use]
    pub fn severity(&self, code: &ErrorCode) -> Severity {
        if self.high.contains(&code.code) {
            Severity::High
        } else if code.exit_code == WRONG_USE {
            Severity::Low
        } else {
            Severity::Medium
        }
    }

    #[must_use]
    pub fn all(&self) -> &[ErrorCode] {
        &self.codes
    }

    #[must_use]
    pub fn find(&self, code: &str) -> Option<&ErrorCode> {
        let code = code.trim();
        self.codes
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code))
    }

    pub fn search<'a>(&'a self, typed: &str) -> impl Iterator<Item = &'a ErrorCode> {
        let typed = typed.trim().to_ascii_lowercase();
        self.codes.iter().filter(move |c| {
            c.code.to_ascii_lowercase().contains(&typed)
                || c.title.to_ascii_lowercase().contains(&typed)
        })
    }

    #[must_use]
    pub fn named_in(&self, text: &str) -> Vec<&ErrorCode> {
        let mut found: Vec<&ErrorCode> = Vec::new();
        for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
            if let Some(code) = self.find(word)
                && !found.contains(&code)
            {
                found.push(code);
            }
        }
        found
    }
}
