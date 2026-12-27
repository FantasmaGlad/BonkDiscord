// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::topic::{Kind, RawTopic, Topic};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
}

impl Release {
    #[must_use]
    pub fn published(&self) -> u64 {
        let known = self.published_at.as_deref().unwrap_or_default();
        let read = OffsetDateTime::parse(known, &Rfc3339);
        read.map_or(0, |at| {
            u64::try_from(at.unix_timestamp()).unwrap_or_default()
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Topic(Topic),
    Released {
        repository: String,
        release: Release,
    },
    Deployed {
        repository: String,
        workflow: String,
    },
    Ignored,
}

#[derive(Deserialize)]
struct Workflow {
    name: String,
    #[serde(default)]
    conclusion: Option<String>,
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
    #[serde(default)]
    workflow_run: Option<Workflow>,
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
        if !matches!(name, "issues" | "pull_request" | "release" | "workflow_run") {
            return Ok(Self::Ignored);
        }
        let payload: Payload = serde_json::from_slice(body)?;
        let action = payload.action.as_deref().unwrap_or_default();
        let repository = payload.repository.name;
        if payload.repository.private {
            return Ok(Self::Ignored);
        }
        if let Some(run) = payload.workflow_run {
            let done = action == "completed" && run.conclusion.as_deref() == Some("success");
            return Ok(if done {
                Self::Deployed {
                    repository,
                    workflow: run.name,
                }
            } else {
                Self::Ignored
            });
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
