// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt;
use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::event::Release;
use crate::topic::{RawTopic, Topic};

pub const API: &str = "https://api.github.com";
const MAX_BODY: u64 = 8 << 20;

#[derive(Debug)]
pub enum ClientError {
    NotFound,
    Failed(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "not found on GitHub"),
            Self::Failed(detail) => write!(f, "GitHub does not answer: {detail}"),
        }
    }
}

impl std::error::Error for ClientError {}

#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    api: String,
    owner: String,
}

impl Client {
    #[must_use]
    pub fn new(api: &str, owner: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent("bonk-discord")
            .https_only(api == API)
            .build()
            .into();
        Self {
            agent,
            api: api.to_owned(),
            owner: owner.to_owned(),
        }
    }

    pub async fn open_topics(&self, repository: &str) -> Result<Vec<Topic>, ClientError> {
        let path = format!(
            "repos/{}/{repository}/issues?state=open&per_page=100",
            self.owner
        );
        let raw: Vec<RawTopic> = self.get(path).await?;
        Ok(raw
            .into_iter()
            .filter(RawTopic::is_personal)
            .map(|raw| raw.into_topic(repository, None))
            .collect())
    }

    pub async fn topic(&self, repository: &str, number: u64) -> Result<Topic, ClientError> {
        let path = format!("repos/{}/{repository}/issues/{number}", self.owner);
        let raw: RawTopic = self.get(path).await?;
        Ok(raw.into_topic(repository, None))
    }

    pub async fn latest_release(&self, repository: &str) -> Result<Release, ClientError> {
        self.get(format!("repos/{}/{repository}/releases/latest", self.owner))
            .await
    }

    async fn get<T: DeserializeOwned + Send + 'static>(
        &self,
        path: String,
    ) -> Result<T, ClientError> {
        let agent = self.agent.clone();
        let url = format!("{}/{path}", self.api);
        tokio::task::spawn_blocking(move || fetch(&agent, &url))
            .await
            .map_err(|error| ClientError::Failed(error.to_string()))?
    }
}

fn fetch<T: DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Result<T, ClientError> {
    let answer = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call();
    let mut response = match answer {
        Err(ureq::Error::StatusCode(404 | 410)) => return Err(ClientError::NotFound),
        other => other.map_err(|error| ClientError::Failed(error.to_string()))?,
    };
    response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_json()
        .map_err(|error| ClientError::Failed(error.to_string()))
}
