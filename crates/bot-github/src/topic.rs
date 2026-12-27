// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Issue,
    PullRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TopicKey {
    pub repository: String,
    pub number: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub key: TopicKey,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub url: String,
    pub author: String,
    pub labels: Vec<String>,
    pub open: bool,
    pub merged: bool,
}

#[derive(Deserialize)]
pub(crate) struct RawTopic {
    number: u64,
    title: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    user: RawUser,
    #[serde(default)]
    labels: Vec<RawLabel>,
    state: String,
    #[serde(default)]
    merged: Option<bool>,
    #[serde(default)]
    pull_request: Option<RawPull>,
}

#[derive(Deserialize)]
struct RawPull {
    #[serde(default)]
    merged_at: Option<String>,
}

#[derive(Deserialize)]
struct RawUser {
    login: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct RawLabel {
    name: String,
}

impl RawTopic {
    pub(crate) fn is_personal(&self) -> bool {
        self.user.kind == "User"
    }

    pub(crate) fn into_topic(self, repository: &str, kind: Option<Kind>) -> Topic {
        let merged_at = self
            .pull_request
            .as_ref()
            .and_then(|p| p.merged_at.as_ref());
        let merged = self.merged.unwrap_or(merged_at.is_some());
        let found = if self.pull_request.is_some() {
            Kind::PullRequest
        } else {
            Kind::Issue
        };
        Topic {
            key: TopicKey {
                repository: repository.to_owned(),
                number: self.number,
            },
            kind: kind.unwrap_or(found),
            title: self.title,
            body: self.body.unwrap_or_default(),
            url: self.html_url,
            author: self.user.login,
            labels: self.labels.into_iter().map(|label| label.name).collect(),
            open: self.state == "open",
            merged,
        }
    }
}
