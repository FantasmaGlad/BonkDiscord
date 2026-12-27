// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

use crate::topic::{Kind, RawTopic, Topic};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Topic(Topic),
    Released {
        repository: String,
        release: Release,
    },
    Ignored,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(default)]
    action: Option<String>,
    repository: Repository,
    #[serde(default)]
    issue: Option<RawTopic>,
    #[serde(default)]
    pull_request: Option<RawTopic>,
    #[serde(default)]
    release: Option<Release>,
}

#[derive(Deserialize)]
struct Repository {
    name: String,
    #[serde(default)]
    private: bool,
}

const FOLLOWED: [&str; 7] = [
    "opened",
    "edited",
    "closed",
    "reopened",
    "labeled",
    "unlabeled",
    "ready_for_review",
];

impl Event {
    pub fn parse(name: &str, body: &[u8]) -> Result<Self, serde_json::Error> {
        if !matches!(name, "issues" | "pull_request" | "release") {
            return Ok(Self::Ignored);
        }
        let payload: Payload = serde_json::from_slice(body)?;
        let action = payload.action.as_deref().unwrap_or_default();
        let repository = payload.repository.name;
        if payload.repository.private {
            return Ok(Self::Ignored);
        }
        let topic = match name {
            "issues" => payload.issue.map(|raw| (raw, Kind::Issue)),
            "pull_request" => payload.pull_request.map(|raw| (raw, Kind::PullRequest)),
            _ => None,
        };
        Ok(match (topic, payload.release) {
            (Some((raw, kind)), _) if FOLLOWED.contains(&action) && raw.is_personal() => {
                Self::Topic(raw.into_topic(&repository, Some(kind)))
            }
            (None, Some(release)) if action == "published" && !release.draft => Self::Released {
                repository,
                release,
            },
            _ => Self::Ignored,
        })
    }
}
